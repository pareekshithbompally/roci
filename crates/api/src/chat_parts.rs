//! The one reader of a chat message's stored parts (the AI SDK shape kept whole, docs/adr/0015) into what the app shows.
//! A reply streaming, a reply just saved and a reply reloaded all go through it, so the app sees one shape for all
//! three.

use std::collections::HashSet;

use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use roci_ai::agent::{ContextTokens, TokenUsage, WebSource};
use roci_ai::tools::{AppleResult, ToolMedia, ToolResultMeta};
use roci_core::knowledge::EntityHit;
use roci_core::models::registry::keys::ModelRef;
use roci_core::sessions::chats::{ChatMessagePage as CoreMessagePage, ChatMessageRow, ChatRow};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::ApiError;
use crate::excerpt::{SOURCE_CHARS, make_excerpt};
use crate::tool_activity::{ToolActivity, ToolArgument, list_arguments, make_pretty_output, read_activity};

/// What a tool call stopped before it finished is saved with (`output-error`): the model reads it on the next turn, and
/// the app shows the call as stopped instead of still running.
pub(crate) const STOPPED_TOOL_TEXT: &str = "Stopped before it finished.";

/// A message as the chat shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChatMessageView {
    pub id: String,
    /// `user` or `model`.
    pub role: String,
    /// The words, without thinking or tool calls.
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
        /// From 1; none for a text file.
        page: Option<i32>,
        excerpt: String,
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
                for c in &meta.document_citations {
                    let source = ReplySource::Document {
                        path: c.path.clone(),
                        name: c.name.clone(),
                        page: c.page,
                        excerpt: make_excerpt(&c.excerpt, SOURCE_CHARS),
                    };
                    add(format!("document:{}", c.path), c.score, source);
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
    /// The meetings @-mentioned with a question.
    Mentions {
        meeting_ids: Vec<String>,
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

/// A chat's header: its row and the model it keeps; its messages come a page at a time.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChatThread {
    pub id: String,
    pub title: String,
    pub meeting_id: Option<String>,
    pub last_message_at: i64,
    /// The model the chat keeps (`fixes_model`); None until a reply has gone through.
    pub model: Option<ModelRef>,
}

impl ChatThread {
    /// The header of `chat`, which keeps `model`.
    pub(crate) fn new(chat: ChatRow, model: Option<ModelRef>) -> Self {
        Self {
            id: chat.id.0,
            title: chat.title,
            meeting_id: chat.meeting_id.map(|id| id.0),
            last_message_at: chat.last_message_at,
            model,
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

/// The model a saved reply fixes for its chat, if it does (`fixes_model`).
pub(crate) fn fixes_model_of(row: &ChatMessageRow) -> Option<ModelRef> {
    let message = read_row(row);
    fixes_model(
        &message.role,
        message.error.is_some(),
        message.provider.as_deref(),
        message.model.as_deref(),
    )
}

/// The model a message fixes for its chat, if it does: a chat keeps the model of its first reply that didn't fail.
/// The one rule for which model a chat runs on, read by the chat on screen and by the next reply alike.
pub(crate) fn fixes_model(role: &str, failed: bool, provider: Option<&str>, model: Option<&str>) -> Option<ModelRef> {
    (role == "model" && !failed)
        .then(|| Some(ModelRef::new(provider?, model?)))
        .flatten()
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
        text: words(&shown),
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
        "data-meetings" => {
            let ids: Vec<String> = part
                .pointer("/data/ids")?
                .as_array()?
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect();
            (!ids.is_empty()).then_some(MessagePart::Mentions { meeting_ids: ids })
        }
        _ => read_tool(part).map(|call| MessagePart::Tool { call: Box::new(call) }),
    }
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

    /// A reply's sources: each once, its best passage kept, grouped by kind whatever order the tools cited them in.
    #[test]
    fn a_replys_sources_are_each_cited_once_grouped_by_kind() {
        let tool = |id: &str, meta: Value| {
            json!({ "type": "tool-find", "toolCallId": id, "state": "output-available", "input": {},
                    "output": { "content": "", "isError": false, "meta": meta } })
        };
        let meeting = |score: f64, excerpt: &str| json!({ "meeting_id": "m1", "meeting_title": "Pricing", "meeting_at": 5, "excerpt": excerpt, "score": score });
        let parts = [
            json!({ "type": "source-url", "sourceId": "s", "url": "https://example.com", "title": "Example" }),
            tool(
                "a",
                json!({ "tool_name": "find", "execution_ms": 1,
                "chat_citations": [{ "chat_id": "c1", "chat_title": "Offsite", "excerpt": "Goa", "score": 0.9 }],
                "citations": [meeting(0.7, "weaker")] }),
            ),
            tool(
                "b",
                json!({ "tool_name": "read", "execution_ms": 1,
                "entity_citations": [{ "id": "e1", "name": "Priya", "entity_type": "person", "meetings": 2 }],
                "citations": [meeting(1.0, "the decision")],
                "document_citations": [{ "path": "assets/h.md", "name": "Handbook", "page": null,
                                         "excerpt": "12 minutes", "score": 0.8 }] }),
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
                    path: "assets/h.md".into(),
                    name: "Handbook".into(),
                    page: None,
                    excerpt: "12 minutes".into()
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

    /// Every stored shape the chat reads: steps' boundaries skipped, a tool call in each of its states (legacy ones
    /// included), and an old failed reply whose only text is its failure.
    #[test]
    fn stored_parts_read_as_the_chat_shows_them() {
        let parts = [
            json!({ "type": "step-start" }),
            json!({ "type": "reasoning", "text": "Thinking" }),
            json!({ "type": "tool-find", "toolCallId": "a", "state": "input-available", "input": { "q": "x" } }),
            json!({ "type": "tool-find", "toolCallId": "b", "state": "output-available", "input": {},
                    "output": { "content": "1 meeting", "isError": false,
                                "meta": { "tool_name": "find", "execution_ms": 12 } } }),
            json!({ "type": "tool-read", "toolCallId": "c", "state": "output-available", "input": {},
                    "output": { "content": "no such meeting", "isError": true } }),
            json!({ "type": "tool-read", "toolCallId": "d", "state": "output-error", "errorText": STOPPED_TOOL_TEXT }),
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
