//! The one reader of a chat message's stored parts into what the app shows.

use std::collections::HashSet;

use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use roci_ai::agent::citations::split_key;
use roci_ai::agent::{ContextTokens, TokenUsage, WebSource};
use roci_ai::prompts::attached::{REFERENCES_PART, ReferenceKind};
use roci_ai::tools::{AppleResult, DocumentCitation, ToolMedia, ToolResultMeta};
use roci_core::knowledge::EntityHit;
use roci_core::models::registry::keys::ModelRef;
use roci_core::routines::runs::Run;
use roci_core::search::{list_linked_sentences, pick_quote, strip_passage_links};
use roci_core::sessions::chats::{ChatMessagePage as CoreMessagePage, ChatMessageRow, ChatRow, RUN_TASK_KEY};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::ApiError;
use crate::excerpt::{SOURCE_CHARS, make_excerpt};
use crate::references::{SentReference, ShownReference};
use crate::tool_activity::{ToolActivity, ToolArgument, list_arguments, make_pretty_output, read_activity};

/// What a tool call stopped before it finished is saved with: the model reads it on the next turn.
pub(crate) const STOPPED_TOOL_TEXT: &str = "Stopped before it finished.";

/// Most places in one document a reply's sources list.
const MAX_SOURCE_PASSAGES: usize = 3;

/// A message as the chat shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChatMessageView {
    pub id: String,
    /// `user` or `model`.
    pub role: String,
    /// What a routine's run was told, not something the user wrote.
    pub is_run_task: bool,
    /// The voice conversation it was said in; none for one typed or read.
    pub voice: Option<String>,
    /// The words to copy, save or search: without thinking, tool calls or links to passages.
    pub text: String,
    pub parts: Vec<MessagePart>,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub created_at: i64,
    /// The failure a reply ended with, as it was raised; its parts are what it did before it failed.
    pub error: Option<ApiError>,
    /// Follow-up questions offered under the last reply.
    pub suggestions: Vec<String>,
    pub usage: Option<TokenUsage>,
    /// What the reply cost, in USD, as priced when it was written; none when its price is unknown.
    pub cost: Option<f64>,
    /// How fast the model wrote the reply, output tokens a second; none when it streamed too briefly to tell.
    pub tokens_per_second: Option<f64>,
    /// How long the reply ran, from asking the model to its end; none on replies saved before it was recorded.
    pub duration_ms: Option<u64>,
    /// The reply spent its turn's tool calls and answered without the rest: the chat offers to continue.
    pub call_limit_reached: bool,
    /// The reply stopped at the model's output limit: the chat offers to continue.
    pub length_limit_reached: bool,
    /// What the reply drew on, one entry each, grouped by kind.
    pub sources: Vec<ReplySource>,
    /// What the window held after the reply's last model call, when it was measured.
    pub context: Option<ContextTokens>,
}

/// A source a reply drew on (docs/adr/0028): a meeting, document, chat, Apple note, or a person, organization or project its tools cited, or a page searched.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReplySource {
    Meeting {
        id: String,
        title: String,
        /// When it happened (Unix ms).
        at: i64,
        excerpt: String,
    },
    /// A person, organization or project.
    Entity {
        entity: EntityHit,
    },
    Document {
        path: String,
        name: String,
        /// Where it was drawn on, each search's best first; one without a place when it was read whole.
        passages: Vec<SourcePassage>,
    },
    Chat {
        id: String,
        title: String,
        excerpt: String,
    },
    Note {
        id: String,
        title: String,
        excerpt: String,
    },
    Web {
        url: String,
        title: Option<String>,
    },
}

/// A place in a document a reply drew on.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SourcePassage {
    /// From 1; none in a document without pages.
    pub page: Option<i32>,
    /// The words to find there; none when only the page is known.
    pub quote: Option<String>,
    pub excerpt: String,
}

impl ReplySource {
    /// Where it sits in the list: meetings, people and projects, documents, chats, notes, then the web.
    fn rank(&self) -> u8 {
        match self {
            Self::Meeting { .. } => 0,
            Self::Entity { .. } => 1,
            Self::Document { .. } => 2,
            Self::Chat { .. } => 3,
            Self::Note { .. } => 4,
            Self::Web { .. } => 5,
        }
    }
}

/// A reply's sources from its parts: each once with its best-scored passage, grouped by kind in order first drawn on.
fn list_sources(parts: &[MessagePart]) -> Vec<ReplySource> {
    let mut found: Vec<(String, f64, ReplySource)> = Vec::new();
    let mut add = |key: String, score: f64, source: ReplySource| match found.iter_mut().find(|(held, ..)| *held == key)
    {
        Some(held) if score > held.1 => {
            held.1 = score;
            held.2 = source;
        }
        Some(_) => {}
        None => found.push((key, score, source)),
    };
    for part in parts {
        match part {
            MessagePart::Source { source } => add(
                format!("web:{}", source.url),
                0.0,
                ReplySource::Web {
                    url: source.url.clone(),
                    title: source.title.clone(),
                },
            ),
            MessagePart::Tool { call } => {
                let Some(meta) = call.output.as_ref().and_then(|o| o.meta.as_ref()) else {
                    continue;
                };
                for c in &meta.citations {
                    let source = ReplySource::Meeting {
                        id: c.meeting_id.clone(),
                        title: c.meeting_title.clone(),
                        at: c.meeting_at,
                        excerpt: make_excerpt(&c.excerpt, SOURCE_CHARS),
                    };
                    add(format!("meeting:{}", c.meeting_id), c.score, source);
                }
                for entity in &meta.entity_citations {
                    let source = ReplySource::Entity { entity: entity.clone() };
                    add(format!("entity:{}", entity.id.as_str()), 0.0, source);
                }
                for c in &meta.chat_citations {
                    let source = ReplySource::Chat {
                        id: c.chat_id.clone(),
                        title: c.chat_title.clone(),
                        excerpt: make_excerpt(&c.excerpt, SOURCE_CHARS),
                    };
                    add(format!("chat:{}", c.chat_id), c.score, source);
                }
                if let Some(AppleResult::NotesFound { notes }) = &meta.apple {
                    for note in notes {
                        let source = ReplySource::Note {
                            id: note.id.clone(),
                            title: note.title.clone(),
                            excerpt: make_excerpt(&note.excerpt, SOURCE_CHARS),
                        };
                        add(format!("note:{}", note.id), 0.0, source);
                    }
                }
            }
            _ => {}
        }
    }
    for (path, source) in list_documents(parts) {
        add(format!("document:{path}"), 0.0, source);
    }
    for (url, title) in list_tool_pages(parts) {
        let source = ReplySource::Web {
            url: url.clone(),
            title: Some(title),
        };
        add(format!("web:{url}"), 0.0, source);
    }
    found.sort_by_key(|(_, _, source)| source.rank());
    found.into_iter().map(|(_, _, source)| source).collect()
}

/// A citation, how high its search ranked it, and that search's words.
type DrawnOn<'a> = (usize, &'a DocumentCitation, String);

/// The documents a reply's searches and reads drew on, by path in order first drawn on, each with its places.
fn list_documents(parts: &[MessagePart]) -> Vec<(String, ReplySource)> {
    let mut documents: Vec<(&str, Vec<DrawnOn>)> = Vec::new();
    for part in parts {
        let MessagePart::Tool { call } = part else { continue };
        let Some(meta) = call.output.as_ref().and_then(|o| o.meta.as_ref()) else {
            continue;
        };
        for (rank, citation) in meta.document_citations.iter().enumerate() {
            let drawn = (rank, citation, read_query(call));
            match documents.iter_mut().find(|(path, _)| *path == citation.path) {
                Some((_, held)) => held.push(drawn),
                None => documents.push((&citation.path, vec![drawn])),
            }
        }
    }
    documents
        .into_iter()
        .map(|(path, drawn)| {
            let source = ReplySource::Document {
                path: path.to_owned(),
                name: drawn[0].1.name.clone(),
                passages: pick_passages(drawn),
            };
            (path.to_owned(), source)
        })
        .collect()
}

/// One document's places to list: each search's best first, each once, at most [`MAX_SOURCE_PASSAGES`].
fn pick_passages(mut drawn: Vec<DrawnOn>) -> Vec<SourcePassage> {
    // A read of the whole document says nothing about where, once a search has.
    if drawn.iter().any(|(_, c, _)| has_place(c)) {
        drawn.retain(|(_, c, _)| has_place(c));
    }
    drawn.sort_by_key(|(rank, ..)| *rank);
    let mut passages: Vec<SourcePassage> = Vec::new();
    for (_, citation, query) in drawn {
        if passages.len() == MAX_SOURCE_PASSAGES {
            break;
        }
        let passage = make_passage(citation, &query);
        if !passages.contains(&passage) {
            passages.push(passage);
        }
    }
    passages
}

/// The place the passage link `key` opens, from `messages`' stored parts: its quote is what the linked words draw on.
pub fn find_passage(messages: &[Vec<Value>], key: &str) -> Option<ReplySource> {
    let (own, page) = split_key(key);
    let cited = messages
        .iter()
        .flatten()
        .filter_map(|part| part.pointer("/output/meta"));
    let mut citation = cited
        .filter_map(ToolResultMeta::read_stored)
        .flat_map(|meta| meta.document_citations)
        .find(|citation| citation.make_key() == own)?;
    citation.page = page.or(citation.page);
    let texts = messages.iter().flatten().filter(|part| part["type"] == "text");
    let about: Vec<String> = texts
        .filter_map(|part| part["text"].as_str())
        .flat_map(|text| list_linked_sentences(text, key))
        .collect();
    Some(ReplySource::Document {
        passages: vec![make_passage(&citation, &about.join(" "))],
        path: citation.path,
        name: citation.name,
    })
}

/// Whether a citation says where in its document it is from.
fn has_place(citation: &DocumentCitation) -> bool {
    citation.page.is_some() || citation.passage.is_some()
}

/// The words a find looked for; empty for any other call.
fn read_query(call: &ToolCallPart) -> String {
    serde_json::from_str::<Value>(&call.input_json)
        .ok()
        .and_then(|input| input["query"].as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// A citation as a place to open: the words of its passage that answer `query`, which are its excerpt too.
fn make_passage(citation: &DocumentCitation, query: &str) -> SourcePassage {
    let quote = citation.passage.as_deref().map(|passage| pick_quote(passage, query));
    let shown = quote.as_deref().unwrap_or(&citation.excerpt);
    SourcePassage {
        page: citation.page,
        excerpt: make_excerpt(shown, SOURCE_CHARS),
        quote,
    }
}

/// The web pages a reply links to that one of its tools returned (an MCP server's search), as (address, link words).
fn list_tool_pages(parts: &[MessagePart]) -> Vec<(String, String)> {
    let returned = |url: &str| {
        parts.iter().any(|part| match part {
            MessagePart::Tool { call } => call.output.as_ref().is_some_and(|o| o.content.contains(url)),
            _ => false,
        })
    };
    let links = parts.iter().flat_map(|part| match part {
        MessagePart::Text { text } => list_links(text),
        _ => Vec::new(),
    });
    links
        .filter(|(url, _)| url.starts_with("http") && returned(url))
        .collect()
}

/// A Markdown text's links, as (address, words).
fn list_links(markdown: &str) -> Vec<(String, String)> {
    let mut links = Vec::new();
    let mut open: Option<(String, String)> = None;
    for event in Parser::new(markdown) {
        match event {
            Event::Start(Tag::Link { dest_url, .. }) => open = Some((dest_url.into_string(), String::new())),
            Event::End(TagEnd::Link) => links.extend(open.take()),
            Event::Text(words) | Event::Code(words) => {
                if let Some((_, title)) = &mut open {
                    title.push_str(&words);
                }
            }
            _ => {}
        }
    }
    links
}

/// One piece of a message, in order.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MessagePart {
    Text {
        text: String,
    },
    Reasoning {
        text: String,
    },
    Tool {
        call: Box<ToolCallPart>,
    },
    Source {
        source: WebSource,
    },
    /// A file sent with a question (its app path).
    File {
        path: String,
        filename: String,
        media_type: String,
    },
    /// What a question names, in its text or beside it.
    References {
        references: Vec<ShownReference>,
    },
}

/// A tool call as the chat shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ToolCallPart {
    pub id: String,
    pub name: String,
    /// Its arguments as JSON text.
    pub input_json: String,
    /// What it did and on what, for its title.
    pub activity: ToolActivity,
    /// Its arguments as its row lists them.
    pub arguments: Vec<ToolArgument>,
    pub state: ToolState,
    /// What it returned: absent while it runs and when it was stopped.
    pub output: Option<ToolOutput>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolState {
    Running,
    Done,
    Failed,
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ToolOutput {
    /// What the model read (the failure's text for a failed call), JSON indented.
    pub content: String,
    /// What only the app shows: citations, an image, a view, the meetings a find returned.
    pub meta: Option<ToolResultMeta>,
}

/// A chat's header: its row and its model; its messages come a page at a time.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChatThread {
    pub id: String,
    pub title: String,
    pub meeting_id: Option<String>,
    pub last_message_at: i64,
    /// The model its next reply runs on (`Backend::get_chat`); None until a reply has gone through.
    pub model: Option<ModelRef>,
    /// The routine's run this chat is the result of.
    pub run: Option<Run>,
}

impl ChatThread {
    /// The header of `chat`, whose model is `model`.
    pub(crate) fn new(chat: ChatRow, model: Option<ModelRef>, run: Option<Run>) -> Self {
        Self {
            id: chat.id.0,
            title: chat.title,
            meeting_id: chat.meeting_id.map(|id| id.0),
            last_message_at: chat.last_message_at,
            model,
            run,
        }
    }
}

/// A stretch of a chat's messages as the chat shows them, oldest first, and where older ones resume.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChatMessagePage {
    pub messages: Vec<ChatMessageView>,
    /// The first message's `seq`, the next older page's `before_seq`; None when the page is empty.
    pub oldest_seq: Option<i64>,
    pub has_older: bool,
}

impl From<CoreMessagePage> for ChatMessagePage {
    fn from(page: CoreMessagePage) -> Self {
        Self {
            oldest_seq: page.messages.first().map(|m| i64::from(m.seq)),
            messages: page.messages.iter().map(read_row).collect(),
            has_older: page.has_older,
        }
    }
}

impl ChatMessagePage {
    /// Every file its tools made, by app path.
    pub(crate) fn list_media_paths(&self) -> Vec<String> {
        self.media().map(|media| media.path.clone()).collect()
    }

    /// Marks the files its tools made that are gone (not in `present`) as removed.
    pub(crate) fn mark_removed_media(&mut self, present: &HashSet<String>) {
        for media in self.media_mut() {
            media.removed = !present.contains(&media.path);
        }
    }

    /// Everything its questions name.
    pub(crate) fn references_mut(&mut self) -> impl Iterator<Item = &mut ShownReference> {
        self.messages
            .iter_mut()
            .flat_map(|m| &mut m.parts)
            .flat_map(|part| match part {
                MessagePart::References { references } => references.as_mut_slice(),
                _ => &mut [],
            })
    }

    fn media(&self) -> impl Iterator<Item = &ToolMedia> {
        self.messages.iter().flat_map(|m| &m.parts).flat_map(|part| match part {
            MessagePart::Tool { call } => call
                .output
                .iter()
                .flat_map(|o| o.meta.iter())
                .flat_map(|m| &m.media)
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        })
    }

    fn media_mut(&mut self) -> impl Iterator<Item = &mut ToolMedia> {
        self.messages
            .iter_mut()
            .flat_map(|m| &mut m.parts)
            .flat_map(|part| match part {
                MessagePart::Tool { call } => call
                    .output
                    .iter_mut()
                    .flat_map(|o| o.meta.iter_mut())
                    .flat_map(|m| &mut m.media)
                    .collect::<Vec<_>>(),
                _ => Vec::new(),
            })
    }
}

/// The model that wrote a saved reply, if it didn't fail.
pub(crate) fn read_answering_model(row: &ChatMessageRow) -> Option<ModelRef> {
    let reply = read_row(row);
    if reply.error.is_some() {
        return None;
    }
    Some(ModelRef::new(reply.provider.as_deref()?, reply.model.as_deref()?))
}

/// A stored row as the chat shows it.
pub fn read_row(row: &ChatMessageRow) -> ChatMessageView {
    let (parts, metadata) = split_data(row.data.as_deref());
    read_message(&row.id, &row.role, row.created_at, &parts, &metadata)
}

/// A row's `data`: its parts and its metadata (an empty object when it has none).
pub(crate) fn split_data(data: Option<&str>) -> (Vec<Value>, Value) {
    let data: Value = data.and_then(|d| serde_json::from_str(d).ok()).unwrap_or(Value::Null);
    let parts = data["parts"].as_array().cloned().unwrap_or_default();
    let metadata = match &data["metadata"] {
        Value::Object(map) => Value::Object(map.clone()),
        _ => json!({}),
    };
    (parts, metadata)
}

/// A stored message's parts and metadata as the chat shows them.
pub fn read_message(id: &str, role: &str, created_at: i64, parts: &[Value], metadata: &Value) -> ChatMessageView {
    let text_of = |key: &str| metadata.get(key).and_then(Value::as_str).map(str::to_string);
    let mut shown = read_parts(parts);
    let is_error = metadata.get("isError").and_then(Value::as_bool) == Some(true);
    let message = match (is_error, text_of("error")) {
        (true, Some(error)) => Some(error),
        // A failure saved before failed replies kept their work: its only text is the failure.
        (true, None) => {
            let error = words(&shown);
            shown.retain(|part| !matches!(part, MessagePart::Text { .. }));
            Some(error)
        }
        (false, _) => None,
    };
    // A failure saved before codes were kept reads as the provider's.
    let error = message.map(|message| ApiError {
        code: text_of("errorCode").unwrap_or_else(|| "provider".into()),
        message,
        recovery: metadata
            .get("recovery")
            .and_then(|r| serde_json::from_value(r.clone()).ok()),
    });
    ChatMessageView {
        id: id.to_string(),
        role: role.to_string(),
        is_run_task: metadata.get(RUN_TASK_KEY).and_then(Value::as_bool).unwrap_or(false),
        voice: text_of("voice"),
        text: strip_passage_links(&words(&shown)),
        provider: text_of("provider"),
        model: text_of("model"),
        created_at,
        error,
        suggestions: metadata
            .get("suggestions")
            .and_then(Value::as_array)
            .map(|list| list.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default(),
        usage: metadata.get("usage").and_then(Value::as_object).map(read_usage),
        cost: metadata.get("cost").and_then(Value::as_f64),
        tokens_per_second: metadata.get("tokensPerSecond").and_then(Value::as_f64),
        duration_ms: metadata.get("durationMs").and_then(Value::as_u64),
        context: metadata
            .get("context")
            .and_then(|c| serde_json::from_value(c.clone()).ok()),
        call_limit_reached: metadata
            .get("callLimitReached")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        length_limit_reached: metadata
            .get("lengthLimitReached")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        sources: list_sources(&shown),
        parts: shown,
    }
}

/// The parts the chat shows, in order: steps' boundaries and parts it doesn't know are left out.
pub fn read_parts(parts: &[Value]) -> Vec<MessagePart> {
    parts.iter().filter_map(read_part).collect()
}

/// A stored tool-call part (`tool-<name>`) as the chat shows it.
pub fn read_tool(part: &Value) -> Option<ToolCallPart> {
    let name = part.get("type")?.as_str()?.strip_prefix("tool-")?;
    let id = part.get("toolCallId")?.as_str()?.to_string();
    let output = part.get("output");
    let error_text = part.get("errorText").and_then(Value::as_str);
    let (state, output) = match part.get("state").and_then(Value::as_str) {
        Some("output-available") => {
            let failed = output.and_then(|o| o.get("isError")).and_then(Value::as_bool) == Some(true);
            let shown = ToolOutput {
                content: make_pretty_output(
                    output
                        .and_then(|o| o.get("content"))
                        .and_then(Value::as_str)
                        .unwrap_or_default(),
                ),
                meta: output.and_then(|o| o.get("meta")).and_then(ToolResultMeta::read_stored),
            };
            (if failed { ToolState::Failed } else { ToolState::Done }, Some(shown))
        }
        Some("output-error") if error_text == Some(STOPPED_TOOL_TEXT) => (ToolState::Stopped, None),
        Some("output-error" | "output-denied") => (
            ToolState::Failed,
            Some(ToolOutput {
                content: error_text.unwrap_or_default().to_string(),
                meta: None,
            }),
        ),
        _ => (ToolState::Running, None),
    };
    let input = part.get("input").cloned().unwrap_or_else(|| json!({}));
    let server = part.get("server").and_then(Value::as_str);
    Some(ToolCallPart {
        id,
        name: name.to_string(),
        input_json: input.to_string(),
        activity: read_activity(name, &input, output.as_ref().and_then(|o| o.meta.as_ref()), server),
        arguments: list_arguments(&input),
        state,
        output,
    })
}

fn read_part(part: &Value) -> Option<MessagePart> {
    let text = || part.get("text").and_then(Value::as_str).map(str::to_string);
    match part.get("type")?.as_str()? {
        "text" => Some(MessagePart::Text { text: text()? }),
        "reasoning" => Some(MessagePart::Reasoning { text: text()? }),
        "source-url" => Some(MessagePart::Source {
            source: WebSource {
                url: part.get("url")?.as_str()?.to_string(),
                title: part.get("title").and_then(Value::as_str).map(str::to_string),
            },
        }),
        "file" => Some(MessagePart::File {
            path: part.get("url")?.as_str()?.to_string(),
            filename: part
                .get("filename")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            media_type: part
                .get("mediaType")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        }),
        REFERENCES_PART => {
            let kept = part.pointer("/data/references")?.as_array()?.iter();
            let references = kept.filter_map(|one| SentReference::deserialize(one).ok()).collect();
            keep_references(references)
        }
        "data-meetings" => keep_references(read_old_mentions(part)),
        _ => read_tool(part).map(|call| MessagePart::Tool { call: Box::new(call) }),
    }
}

fn keep_references(sent: Vec<SentReference>) -> Option<MessagePart> {
    let references: Vec<_> = sent.into_iter().map(ShownReference::from).collect();
    (!references.is_empty()).then_some(MessagePart::References { references })
}

/// What a message from before references was sent with: ids alone, without names or places.
fn read_old_mentions(part: &Value) -> Vec<SentReference> {
    let read = |field: &str, kind: ReferenceKind| {
        let ids = part.pointer(field).and_then(Value::as_array).into_iter().flatten();
        ids.filter_map(Value::as_str)
            .map(|id| SentReference::beside_text(kind, id))
            .collect::<Vec<_>>()
    };
    let mut references = read("/data/ids", ReferenceKind::Meeting);
    references.extend(read("/data/entity_ids", ReferenceKind::Entity));
    references
}

fn words(parts: &[MessagePart]) -> String {
    parts
        .iter()
        .filter_map(|part| match part {
            MessagePart::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// Token usage as the chat's metadata keeps it (camelCase).
fn read_usage(usage: &Map<String, Value>) -> TokenUsage {
    let count = |key: &str| usage.get(key).and_then(Value::as_u64);
    TokenUsage {
        input_tokens: count("inputTokens"),
        output_tokens: count("outputTokens"),
        total_tokens: count("totalTokens"),
        cache_read_tokens: count("cacheReadTokens"),
        cache_write_tokens: count("cacheWriteTokens"),
        reasoning_tokens: count("reasoningTokens"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reply's sources: each once, with every place in a document, grouped by kind whatever order the tools cited them in.
    #[test]
    fn a_replys_sources_are_each_cited_once_grouped_by_kind() {
        let tool = |id: &str, meta: Value| {
            json!({ "type": "tool-roci_knowledge", "toolCallId": id, "state": "output-available", "input": { "query": "swap" },
                    "output": { "content": "", "isError": false, "meta": meta } })
        };
        let meeting = |score: f64, excerpt: &str| json!({ "meeting_id": "m1", "meeting_title": "Pricing", "meeting_at": 5, "excerpt": excerpt, "score": score });
        let parts = [
            json!({ "type": "source-url", "sourceId": "s", "url": "https://example.com", "title": "Example" }),
            tool(
                "a",
                json!({ "tool_name": "roci_knowledge", "execution_ms": 1,
                "chat_citations": [{ "chat_id": "c1", "chat_title": "Offsite", "excerpt": "Goa", "score": 0.9 }],
                "citations": [meeting(0.7, "weaker")] }),
            ),
            tool(
                "b",
                json!({ "tool_name": "roci_knowledge", "execution_ms": 1,
                "entity_citations": [{ "id": "e1", "name": "Priya", "entity_type": "person", "meetings": 2 }],
                "citations": [meeting(1.0, "the decision")],
                "document_citations": [
                    { "path": "assets/h.pdf", "name": "Handbook", "page": 12, "excerpt": "Handbook",
                      "passage": "Store it dry. A swap takes 12 minutes.", "score": 0.8 },
                    // Saved before passages were kept: its page still opens.
                    { "path": "assets/h.pdf", "name": "Handbook", "page": 40, "excerpt": "Two people", "score": 0.7 },
                    { "path": "assets/h.pdf", "name": "Handbook", "page": null, "excerpt": "Read whole", "score": 1.0 }
                ] }),
            ),
        ];
        let message = read_message("r", "model", 0, &parts, &json!({}));
        assert_eq!(
            message.sources,
            vec![
                ReplySource::Meeting {
                    id: "m1".into(),
                    title: "Pricing".into(),
                    at: 5,
                    excerpt: "the decision".into()
                },
                ReplySource::Entity {
                    entity: EntityHit {
                        id: "e1".into(),
                        name: "Priya".into(),
                        entity_type: "person".into(),
                        meetings: 2
                    }
                },
                ReplySource::Document {
                    path: "assets/h.pdf".into(),
                    name: "Handbook".into(),
                    passages: vec![
                        SourcePassage {
                            page: Some(12),
                            quote: Some("A swap takes 12 minutes.".into()),
                            excerpt: "A swap takes 12 minutes.".into()
                        },
                        SourcePassage {
                            page: Some(40),
                            quote: None,
                            excerpt: "Two people".into()
                        },
                    ]
                },
                ReplySource::Chat {
                    id: "c1".into(),
                    title: "Offsite".into(),
                    excerpt: "Goa".into()
                },
                ReplySource::Web {
                    url: "https://example.com".into(),
                    title: Some("Example".into())
                },
            ]
        );
    }

    /// A reply's link opens the words of its passage that the linked sentence drew on, or a page of a document read whole.
    #[test]
    fn a_link_opens_the_words_its_sentence_drew_on() {
        let passage = "Store it dry. A swap takes 12 minutes. Two people sign it off.";
        let found: DocumentCitation = serde_json::from_value(json!({
            "path": "assets/h.pdf", "name": "Handbook", "page": 12, "excerpt": "", "passage": passage, "score": 0.8
        }))
        .unwrap();
        let whole = DocumentCitation {
            page: None,
            passage: None,
            ..found.clone()
        };
        let meta = json!({ "tool_name": "roci_knowledge", "execution_ms": 1, "document_citations": [found, whole] });
        let reply = vec![
            json!({ "type": "tool-roci_knowledge", "toolCallId": "a", "state": "output-available", "input": {},
                    "output": { "content": "", "isError": false, "meta": meta } }),
            json!({ "type": "text", "text": format!("Swaps are quick. Two people must sign. {}", found.make_link()) }),
        ];
        let open = |key: &str| match find_passage(std::slice::from_ref(&reply), key) {
            Some(ReplySource::Document { mut passages, .. }) => passages.pop().map(|p| (p.page, p.quote)),
            _ => None,
        };
        assert_eq!(
            open(&found.make_key()),
            Some((Some(12), Some("Two people sign it off.".into())))
        );
        assert_eq!(open(&format!("{}.7", whole.make_key())), Some((Some(7), None)));
        assert_eq!(open("made0up"), None);
        let message = read_message("r", "model", 0, &reply, &json!({}));
        assert_eq!(message.text, "Swaps are quick. Two people must sign.");
    }

    /// A page an MCP server's search returned is a source once the reply links to it, and once only.
    #[test]
    fn a_page_a_tool_returned_is_a_source_when_the_reply_links_to_it() {
        let parts = [
            json!({ "type": "tool-web_search_exa", "toolCallId": "a", "state": "output-available", "input": {},
                    "output": { "content": "URL: https://a.com/x?p=1&q=2\nURL: https://unused.com", "isError": false } }),
            json!({ "type": "text", "text": "Said ([Guardian](https://a.com/x?p=1&q=2)), [again](https://a.com/x?p=1&q=2), [made up](https://b.com)." }),
        ];
        let message = read_message("r", "model", 0, &parts, &json!({}));
        let source = ReplySource::Web {
            url: "https://a.com/x?p=1&q=2".into(),
            title: Some("Guardian".into()),
        };
        assert_eq!(message.sources, vec![source]);
    }

    /// Every stored shape the chat reads: steps' boundaries skipped, a tool call in each of its states.
    #[test]
    fn stored_parts_read_as_the_chat_shows_them() {
        let parts = [
            json!({ "type": "step-start" }),
            json!({ "type": "reasoning", "text": "Thinking" }),
            json!({ "type": "tool-roci_knowledge", "toolCallId": "a", "state": "input-available", "input": { "q": "x" } }),
            json!({ "type": "tool-roci_knowledge", "toolCallId": "b", "state": "output-available", "input": {},
                    "output": { "content": "1 meeting", "isError": false,
                                "meta": { "tool_name": "roci_knowledge", "execution_ms": 12 } } }),
            json!({ "type": "tool-roci_knowledge", "toolCallId": "c", "state": "output-available", "input": {},
                    "output": { "content": "no such meeting", "isError": true } }),
            json!({ "type": "tool-roci_knowledge", "toolCallId": "d", "state": "output-error", "errorText": STOPPED_TOOL_TEXT }),
            json!({ "type": "tool-mcp", "toolCallId": "e", "state": "output-denied", "errorText": "denied" }),
            json!({ "type": "step-start" }),
            json!({ "type": "text", "text": "Found it." }),
            json!({ "type": "data-sentAt", "data": { "at": 1 } }),
        ];
        let read = read_parts(&parts);
        let states: Vec<(String, ToolState)> = read
            .iter()
            .filter_map(|part| match part {
                MessagePart::Tool { call } => Some((call.id.clone(), call.state)),
                _ => None,
            })
            .collect();
        assert_eq!(
            states,
            [
                ("a".into(), ToolState::Running),
                ("b".into(), ToolState::Done),
                ("c".into(), ToolState::Failed),
                ("d".into(), ToolState::Stopped),
                ("e".into(), ToolState::Failed),
            ]
        );
        assert_eq!(read.len(), 7, "{read:?}");
        assert_eq!(
            read.first(),
            Some(&MessagePart::Reasoning {
                text: "Thinking".into()
            })
        );
        assert_eq!(
            read.last(),
            Some(&MessagePart::Text {
                text: "Found it.".into()
            })
        );
        let MessagePart::Tool { call } = &read[2] else {
            panic!("{read:?}")
        };
        assert_eq!(
            call.output
                .as_ref()
                .and_then(|o| o.meta.as_ref())
                .map(|m| m.execution_ms),
            Some(12)
        );

        let old_failure = read_message(
            "r",
            "model",
            0,
            &[json!({ "type": "text", "text": "The provider refused the key." })],
            &json!({ "isError": true }),
        );
        assert_eq!(
            old_failure.error.as_ref().map(|e| e.message.as_str()),
            Some("The provider refused the key.")
        );
        assert!(old_failure.parts.is_empty() && old_failure.text.is_empty());
    }
}
