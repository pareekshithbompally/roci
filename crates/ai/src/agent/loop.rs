//! The agent loop: one chat reply as a rig-agent run (docs/adr/0013), one hook applying our rules to every model call.

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::Instant;

use base64::Engine;
use futures::stream::{self, BoxStream, StreamExt};
use jiff::tz::TimeZone;
use parking_lot::Mutex;
use rig_agent::agent::hook::{
    AgentHook, CompletionCallAction, CompletionCallEvent, DispatchAction, DispatchEvent, HookContext,
    InvalidToolCallAction, InvalidToolCallContext, InvalidToolCallReason, ModelTurnAction, ModelTurnFinished,
    OutcomeAction, OutcomeEvent,
};
use rig_agent::agent::{Agent, AgentBuilder, MultiTurnStreamItem};
use rig_agent::completion::PromptError;
use rig_agent::run::RequestPatch;
use rig_agent::streaming::{Item, Part, PartKind, StreamEvent};
use rig_core::DynModel;
use rig_core::completion::{CachePoint, FinishReason, ProviderToolDefinition, Usage};
use rig_core::effect::{Answered, EffectKind};
use rig_core::error::{ErrorKind, ErrorReport, ProviderError};
use rig_core::message::{
    AssistantContent, AssistantMessage, AudioMediaType, DocumentMediaType, ImageMediaType, Message, MimeType,
    SourceLocation, ToolName, ToolResult as RigToolResult, ToolResultContent, UserContent, VideoMediaType,
};
use rig_core::operation::Completion;
use rig_core::tool::ToolOutput;
use roci_core::models::registry::spine::Modality;
use roci_core::search::Indexer;
use roci_core::sessions::chats::ChatMessageRow;
use serde::Deserialize;
use serde_json::{Value, json};

use super::citations::CitationFilter;
use super::context_fit::{compute_message_room, estimate_tokens, fit_messages};
use super::ending::{Ending, EndingFilter};
use super::step_guard::{CallBudget, CallVerdict, DEFAULT_MAX_TOOL_CALLS, append_final_answer, make_final_step};
use super::{AgentEvent, ContextTokens, WebSource};
use crate::prompts::attached::{MAX_APP_TOOLS, REFERENCES_PART, ReferenceKind, read_references};
use crate::prompts::chat_ending::write_follow_ups;
use crate::providers::{CallSettings, TOOL_CONFIG_PARAM, anthropic};
use crate::tools::knowledge::KNOWLEDGE_TOOL;
use crate::tools::tool_search::{DeferredTools, TOOL_SEARCH_TOOL, ToolSearchTool};
use crate::tools::{
    AgentTool, DocumentCitation, ToolCallRecord, ToolContext, ToolRegistry, ToolResult, estimate_tool_tokens,
    to_rig_tool,
};
use crate::{Error, Result};

use crate::prompts::chat::{
    CALL_LIMIT_TEXT, REPEATED_CALL_TEXT, make_attached_context_text, make_attached_file_text,
    make_searchable_file_text, make_unreadable_file_text,
};

/// When a chat message was sent, in this Mac's time zone (the prompt text is `prompts::temporal`'s).
pub fn format_sent_at(ms: i64) -> String {
    crate::prompts::temporal::format_sent_at(ms, &TimeZone::system())
}

// ── History ──

/// What an attached file is named when it has no name.
const UNTITLED_ATTACHMENT: &str = "Attachment";
/// The most of one text file a model is sent (about 25k tokens); the rest is said to be cut.
const MAX_TEXT_ATTACHMENT_CHARS: usize = 100_000;
/// The app's own note on an attached file part (`providerMetadata` under this key, never sent): how it is sent.
pub const ATTACHMENT_SEND_KEY: &str = "roci";
/// The folder kept files live in, relative to app data.
const ASSETS_PREFIX: &str = "assets/";
/// A reply's speed is given only when the model streamed at least this long: a shorter window gives a meaningless rate.
const MIN_TIMED_STREAMING: Duration = Duration::from_millis(500);

/// One stored chat message: its role, the provider a reply came from.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChatMessage {
    pub role: String,
    pub provider: Option<String>,
    pub parts: Vec<Value>,
    pub metadata: Value,
}

impl ChatMessage {
    /// The message as its row keeps it.
    pub fn from_row(row: &ChatMessageRow) -> Self {
        let data: Value = row
            .data
            .as_deref()
            .and_then(|d| serde_json::from_str(d).ok())
            .unwrap_or(Value::Null);
        Self {
            role: row.role.clone(),
            provider: row.provider.clone(),
            parts: data.get("parts").and_then(Value::as_array).cloned().unwrap_or_default(),
            metadata: data.get("metadata").cloned().unwrap_or(Value::Null),
        }
    }

    fn is_user(&self) -> bool {
        self.role == "user"
    }

    /// A reply's parts as its model wrote them: its last words end with its follow-ups, which are kept beside them.
    fn parts_with_follow_ups(&self) -> Cow<'_, [Value]> {
        let saved = self.metadata.get("suggestions").and_then(Value::as_array);
        let follow_ups: Vec<&str> = saved.into_iter().flatten().filter_map(Value::as_str).collect();
        let words = self.parts.iter().rposition(|part| str_field(part, "type") == "text");
        let (false, Some(words)) = (follow_ups.is_empty(), words) else {
            return Cow::Borrowed(&self.parts);
        };
        let mut parts = self.parts.clone();
        let text = format!(
            "{}\n\n{}",
            str_field(&parts[words], "text"),
            write_follow_ups(&follow_ups)
        );
        parts[words]["text"] = json!(text);
        Cow::Owned(parts)
    }

    /// A settled question or model reply; replies still streaming, errors and the app's own notices (no model) stay out.
    fn is_conversation(&self) -> bool {
        let state = self.metadata.get("state").and_then(Value::as_str);
        if matches!(state, Some("loading" | "streaming")) {
            return false;
        }
        let is_error = self.metadata.get("isError").and_then(Value::as_bool).unwrap_or(false);
        let provider = self
            .provider
            .as_deref()
            .or_else(|| self.metadata.get("provider").and_then(Value::as_str))
            .is_some_and(|p| !p.is_empty());
        self.is_user() || (!is_error && provider)
    }
}

/// Where attached files are read from: the app's files, and (for a PDF sent whole) its text.
#[derive(Clone)]
pub struct HistoryFiles {
    pub app_data: PathBuf,
    pub indexer: Option<Indexer>,
}

fn text_part(text: String) -> Value {
    json!({ "type": "text", "text": text })
}

fn str_field<'a>(part: &'a Value, key: &str) -> &'a str {
    part.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// Extensions read as text when a file's media type doesn't say so (a `.md` sent as octet-stream).
pub const TEXT_FILE_EXTENSIONS: [&str; 4] = ["txt", "md", "csv", "json"];

/// What a model needs to read a file: a PDF as a PDF, a text file as text even untyped, media as itself; else none.
fn attachment_input(media_type: &str, filename: &str) -> Option<Modality> {
    match media_type.split('/').next().unwrap_or_default() {
        "image" => return Some(Modality::Image),
        "audio" => return Some(Modality::Audio),
        "video" => return Some(Modality::Video),
        _ => {}
    }
    let lower = filename.to_lowercase();
    if media_type == "application/pdf" || lower.ends_with(".pdf") {
        return Some(Modality::Pdf);
    }
    let text_type = media_type.starts_with("text/") || media_type == "application/json";
    let text_name = TEXT_FILE_EXTENSIONS.iter().any(|e| lower.ends_with(&format!(".{e}")));
    (text_type || text_name).then_some(Modality::Text)
}

fn file_name(part: &Value) -> String {
    Some(str_field(part, "filename"))
        .filter(|n| !n.is_empty())
        .unwrap_or(UNTITLED_ATTACHMENT)
        .to_owned()
}

/// Whether the user chose Send whole for this document; Search (looked up in when needed) is the default.
fn sends_whole(part: &Value) -> bool {
    part.pointer(&format!("/providerMetadata/{ATTACHMENT_SEND_KEY}/send"))
        .and_then(Value::as_str)
        == Some("whole")
}

/// A `data:` URL's text, or none when it isn't one or isn't UTF-8.
fn data_url_text(url: &str) -> Option<String> {
    let rest = url.strip_prefix("data:")?;
    let (head, payload) = rest.split_once(',')?;
    if head.ends_with(";base64") {
        let bytes = base64::engine::general_purpose::STANDARD.decode(payload).ok()?;
        return String::from_utf8(bytes).ok();
    }
    percent_decode(payload)
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// A document's text as the model is sent it: cut at the most a model reads of one file.
fn attached_text(name: &str, contents: &str) -> Value {
    let total = contents.encode_utf16().count();
    let mut sent = 0;
    let shown: String = contents
        .chars()
        .take_while(|c| {
            sent += c.len_utf16();
            sent <= MAX_TEXT_ATTACHMENT_CHARS
        })
        .collect();
    text_part(make_attached_file_text(name, &shown, Some(total)))
}

/// An attached file kept in `assets/` as the model takes it.
async fn read_file_data(part: Value, can_look_up: bool, files: &HistoryFiles) -> Value {
    let url = str_field(&part, "url").to_owned();
    if !url.starts_with(ASSETS_PREFIX) {
        return part;
    }
    let name = file_name(&part);
    let media_type = str_field(&part, "mediaType").to_owned();
    let input = attachment_input(&media_type, str_field(&part, "filename"));
    let searchable = matches!(input, Some(Modality::Pdf | Modality::Text));
    if can_look_up && searchable && !sends_whole(&part) {
        return text_part(make_searchable_file_text(&name, &url));
    }
    if input == Some(Modality::Pdf)
        && let Some(indexer) = &files.indexer
    {
        match indexer.get_document_pages(url.clone()).await {
            Ok(document) => {
                let contents = document.pages.join("\n\n");
                let contents = contents.trim();
                if !contents.is_empty() {
                    return attached_text(&name, contents);
                }
            }
            Err(error) => {
                tracing::warn!("Attachment not read: {url}: {error}");
                return text_part(make_unreadable_file_text(&name));
            }
        }
    }
    match tokio::fs::read(files.app_data.join(&url)).await {
        Ok(bytes) => {
            let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
            let mut part = part;
            part["url"] = Value::String(format!("data:{media_type};base64,{encoded}"));
            if let Some(meta) = part.get_mut("providerMetadata").and_then(Value::as_object_mut) {
                meta.remove(ATTACHMENT_SEND_KEY);
            }
            part
        }
        Err(error) => {
            tracing::warn!("Attachment not read: {url}: {error}");
            text_part(make_unreadable_file_text(&name))
        }
    }
}

/// An attached file as this model can take it.
fn readable_file(part: Value, input: &[Modality]) -> Value {
    let name = file_name(&part);
    let needs = attachment_input(str_field(&part, "mediaType"), str_field(&part, "filename"));
    if needs == Some(Modality::Text)
        && let Some(contents) = data_url_text(str_field(&part, "url"))
    {
        return attached_text(&name, &contents);
    }
    match needs {
        Some(needs) if needs != Modality::Text && input.contains(&needs) => part,
        _ => text_part(make_unreadable_file_text(&name)),
    }
}

/// A file part (already readable) as the model's content.
fn file_content(part: &Value) -> Option<UserContent> {
    let url = str_field(part, "url");
    let media_type = str_field(part, "mediaType");
    let needs = attachment_input(media_type, str_field(part, "filename"))?;
    let base64 = url
        .strip_prefix("data:")
        .and_then(|rest| rest.split_once(','))
        .filter(|(head, _)| head.ends_with(";base64"))
        .map(|(_, payload)| payload.to_owned());
    Some(match (needs, base64) {
        (Modality::Image, Some(data)) => {
            UserContent::image_base64(data, ImageMediaType::from_mime_type(media_type), None)
        }
        (Modality::Image, None) => UserContent::image_url(url, ImageMediaType::from_mime_type(media_type), None),
        (Modality::Pdf, Some(data)) => UserContent::document_base64(data, Some(DocumentMediaType::PDF)),
        (Modality::Pdf, None) => UserContent::document_url(url, Some(DocumentMediaType::PDF)),
        (Modality::Audio, Some(data)) => UserContent::audio_base64(data, AudioMediaType::from_mime_type(media_type)),
        (Modality::Audio, None) => UserContent::audio_url(url, AudioMediaType::from_mime_type(media_type)),
        (Modality::Video, Some(data)) => UserContent::video_base64(data, VideoMediaType::from_mime_type(media_type)),
        (Modality::Video, None) => UserContent::video_url(url, VideoMediaType::from_mime_type(media_type)),
        _ => return None,
    })
}

/// What the model reads for a question's own data parts: when it was sent, and the meetings, people and projects attached.
fn data_part_text(part: &Value) -> Option<String> {
    let data = part.get("data")?;
    if str_field(part, "type") == "data-sentAt" {
        return data.get("at").and_then(Value::as_i64).map(format_sent_at);
    }
    let context = data.get("context").and_then(Value::as_str)?;
    // Messages from before references keep only what was read.
    if str_field(part, "type") != REFERENCES_PART {
        return Some(make_attached_context_text(context));
    }
    (!context.is_empty()).then(|| context.to_owned())
}

fn convert_question(parts: &[Value]) -> Option<Message> {
    let content: Vec<UserContent> = parts
        .iter()
        .filter_map(|part| match str_field(part, "type") {
            "text" => Some(UserContent::text(str_field(part, "text"))),
            "file" => file_content(part),
            kind if kind.starts_with("data-") => data_part_text(part).map(UserContent::text),
            _ => None,
        })
        .collect();
    (!content.is_empty()).then_some(Message::User { content })
}

/// The tool a stored tool part called: `tool-<name>`, or a dynamic tool's own name.
fn tool_part_name(part: &Value) -> Option<String> {
    let kind = str_field(part, "type");
    if kind == "dynamic-tool" {
        return Some(str_field(part, "toolName").to_owned()).filter(|n| !n.is_empty());
    }
    kind.strip_prefix("tool-").map(str::to_owned)
}

/// A finished call of one of the app's tools as the model reads it back: its text, and whether it failed.
fn tool_output(part: &Value) -> Option<(String, bool)> {
    match str_field(part, "state") {
        "output-available" => {
            let output = part.get("output")?;
            Some(
                match (
                    output.get("content").and_then(Value::as_str),
                    output.get("isError").and_then(Value::as_bool),
                ) {
                    (Some(content), Some(is_error)) => (content.to_owned(), is_error),
                    _ => (output.to_string(), false),
                },
            )
        }
        "output-error" => Some((str_field(part, "errorText").to_owned(), true)),
        // A stopped reply's unfinished calls are left out.
        _ => None,
    }
}

/// A reply as the model sent it, step by step: each step's text and tool calls, then those calls' results; its thinking stays behind.
fn convert_reply(parts: &[Value]) -> Vec<Message> {
    let mut messages = Vec::new();
    let mut content: Vec<AssistantContent> = Vec::new();
    let mut results: Vec<RigToolResult> = Vec::new();
    let mut flush = |content: &mut Vec<AssistantContent>, results: &mut Vec<RigToolResult>| {
        if !content.is_empty() {
            messages.push(Message::Assistant(AssistantMessage::new(std::mem::take(content))));
        }
        if !results.is_empty() {
            messages.push(Message::User {
                content: std::mem::take(results)
                    .into_iter()
                    .map(UserContent::ToolResult)
                    .collect(),
            });
        }
    };
    for part in parts {
        match str_field(part, "type") {
            "step-start" => flush(&mut content, &mut results),
            "text" => {
                let text = str_field(part, "text");
                if !text.is_empty() {
                    content.push(AssistantContent::text(text));
                }
            }
            _ => {
                let Some(name) = tool_part_name(part) else { continue };
                if part.get("providerExecuted").and_then(Value::as_bool) == Some(true) {
                    continue;
                }
                let (Some((output, is_error)), Ok(tool)) = (tool_output(part), ToolName::new(name)) else {
                    continue;
                };
                let id = str_field(part, "toolCallId");
                let input = part.get("input").cloned().unwrap_or_else(|| json!({}));
                let AssistantContent::ToolCall(call) = AssistantContent::tool_call(id, tool, input) else {
                    continue;
                };
                results.push(RigToolResult {
                    is_error,
                    ..call.result(vec![ToolResultContent::text(output)])
                });
                content.push(AssistantContent::ToolCall(call));
            }
        }
    }
    flush(&mut content, &mut results);
    messages
}

/// The deferred tools this chat's earlier `tool_search` calls found: they stay loaded for the rest of the chat.
fn list_revealed_tools(messages: &[ChatMessage]) -> Vec<String> {
    messages
        .iter()
        .filter(|m| m.is_conversation())
        .flat_map(|m| m.parts.iter())
        .filter(|part| tool_part_name(part).as_deref() == Some(TOOL_SEARCH_TOOL))
        .filter_map(|part| part.pointer("/output/meta/revealed_tools").and_then(Value::as_array))
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// The document passages the chat's earlier tool calls gave the model: it still reads their links, and may use them.
fn list_cited_passages(messages: &[ChatMessage]) -> Vec<DocumentCitation> {
    messages
        .iter()
        .flat_map(|m| m.parts.iter())
        .filter_map(|part| part.pointer("/output/meta/document_citations"))
        .filter_map(|cited| Vec::<DocumentCitation>::deserialize(cited).ok())
        .flatten()
        .collect()
}

/// The deferred tools the chat's questions name: the app's own, and a connected app's when it has few enough to load whole.
fn list_named_tools(messages: &[ChatMessage], tools: &ToolRegistry) -> Vec<String> {
    let parts = messages.iter().filter(|m| m.is_user()).flat_map(|m| m.parts.iter());
    parts
        .flat_map(read_references)
        .flat_map(|reference| match reference.kind {
            ReferenceKind::Tool => vec![reference.id],
            ReferenceKind::App => {
                let of_app = tools
                    .list_tools()
                    .iter()
                    .filter(|t| t.source() == Some(reference.id.as_str()));
                let names: Vec<String> = of_app.map(|t| t.name().to_owned()).collect();
                if names.len() > MAX_APP_TOOLS { Vec::new() } else { names }
            }
            _ => Vec::new(),
        })
        .collect()
}

/// The history without calls to tools this run doesn't have, and messages left empty by that.
fn prune_gone_tools(messages: Vec<Message>, tool_names: &BTreeSet<String>) -> Vec<Message> {
    let gone = |name: &str| !tool_names.contains(name);
    messages
        .into_iter()
        .filter_map(|message| match message {
            Message::Assistant(mut turn) => {
                turn.content
                    .retain(|c| !matches!(c, AssistantContent::ToolCall(call) if gone(call.function.name.as_str())));
                (!turn.content.is_empty()).then_some(Message::Assistant(turn))
            }
            Message::User { mut content } => {
                content.retain(|c| !matches!(c, UserContent::ToolResult(r) if gone(r.name.as_str())));
                (!content.is_empty()).then_some(Message::User { content })
            }
            other => Some(other),
        })
        .collect()
}

/// The chat for its model: replies whole with their tool calls, each attached file as the model's `input` can take it.
pub async fn to_model_messages(
    messages: &[ChatMessage],
    tool_names: &BTreeSet<String>,
    input: &[Modality],
    files: &HistoryFiles,
) -> Vec<Message> {
    // A document set to Search is looked up with roci_knowledge; without it every document goes whole.
    let can_look_up = tool_names.contains(KNOWLEDGE_TOOL);
    let mut converted = Vec::new();
    for message in messages.iter().filter(|m| m.is_conversation()) {
        if !message.is_user() {
            converted.extend(convert_reply(&message.parts_with_follow_ups()));
            continue;
        }
        let mut parts = Vec::with_capacity(message.parts.len());
        for part in &message.parts {
            if str_field(part, "type") == "file" {
                let read = read_file_data(part.clone(), can_look_up, files).await;
                parts.push(if str_field(&read, "type") == "file" {
                    readable_file(read, input)
                } else {
                    read
                });
            } else {
                parts.push(part.clone());
            }
        }
        converted.extend(convert_question(&parts));
    }
    prune_gone_tools(converted, tool_names)
}

// ── The run ──

/// One chat reply to run.
pub struct ChatRequest {
    /// The chat's model (a chat keeps the model of its first reply).
    pub model: DynModel<Completion>,
    /// The chat's system prompt, built for exactly the tools sent.
    pub system_prompt: String,
    /// The chat so far, ending with the user's new message.
    pub messages: Vec<ChatMessage>,
    /// The tools the model may call; empty for a model that takes none. Deferred ones are hidden until found.
    pub tools: ToolRegistry,
    pub tool_context: ToolContext,
    /// Settings › MCP › Max tool calls per turn.
    pub max_tool_calls: usize,
    /// The model's context window, when known.
    pub context_tokens: Option<u64>,
    /// What the model reads, for attached files.
    pub input: Vec<Modality>,
    pub files: HistoryFiles,
    /// Provider-run tools (web search), sent beside ours.
    pub provider_tools: Vec<ProviderToolDefinition>,
    /// Provider settings for the call (reasoning effort and the like).
    pub additional_params: Option<Value>,
    /// What every model call of the run carries beyond its own: Rig has no model-level hook.
    pub settings: CallSettings,
}

impl ChatRequest {
    /// A request with no tools and the default call limit.
    pub fn new(
        model: DynModel<Completion>,
        system_prompt: String,
        messages: Vec<ChatMessage>,
        context: ToolContext,
    ) -> Self {
        Self {
            model,
            system_prompt,
            messages,
            tools: ToolRegistry::new(),
            tool_context: context,
            max_tool_calls: DEFAULT_MAX_TOOL_CALLS,
            context_tokens: None,
            input: vec![Modality::Text],
            files: HistoryFiles {
                app_data: PathBuf::new(),
                indexer: None,
            },
            provider_tools: Vec::new(),
            additional_params: None,
            settings: CallSettings::default(),
        }
    }
}

/// What the hook and the stream share during one run.
#[derive(Default)]
struct RunState {
    /// Model calls (by turn) that must answer now: their request gets the final note.
    final_turns: HashSet<usize>,
    /// How the last model call ended.
    finish_reason: Option<FinishReason>,
    /// The last model call only paused: the run goes on with it (`RunStream`).
    is_paused: bool,
    /// Each finished call's whole result, by call id, until the stream hands it on.
    results: HashMap<String, ToolResult>,
    /// The turn's tool calls against Settings › MCP › Max tool calls per turn; None when the run has no tools.
    budget: Option<CallBudget>,
    /// Where context_fit cut the earlier turns, once it has: later calls of the reply make the same cut while it fits.
    kept_from: Option<usize>,
}

/// Our rules as one hook: context_fit and step_guard before each model call, the deferred tools narrowed.
pub struct ChatRules {
    room: Option<usize>,
    /// The tools sent every turn, when some are deferred (then `tool_search` is among them).
    always_on: Option<Vec<String>>,
    deferred: DeferredTools,
    /// Applied to every model call's request.
    settings: CallSettings,
    state: Arc<Mutex<RunState>>,
}

impl ChatRules {
    /// The patch for one model call, given its history and prompt.
    fn build_patch(&self, history: &[Arc<Message>], prompt: &Message, turn: usize) -> Option<RequestPatch> {
        let mut messages = history.to_vec();
        messages.push(Arc::new(prompt.clone()));
        let held = self.state.lock().kept_from;
        let fitted = fit_messages(&messages, self.room, held).map(|fit| {
            self.state.lock().kept_from = Some(fit.kept_from);
            let mut messages = fit.messages;
            messages.pop();
            messages
        });
        let mut patch = RequestPatch::new();
        let spent = self.state.lock().budget.as_ref().is_some_and(CallBudget::is_spent);
        if spent {
            patch = self.make_tools_off(make_final_step(fitted.unwrap_or_else(|| history.to_vec())));
            self.state.lock().final_turns.insert(turn);
        } else if let Some(fitted) = fitted {
            patch = patch.history(fitted);
        }
        if let Some(always_on) = &self.always_on {
            let mut active = always_on.clone();
            active.extend(self.deferred.list_revealed());
            patch = patch.active_tools(active);
        }
        (!patch.is_empty()).then_some(patch)
    }

    /// The guard's tools-off patch; a request with its own `toolConfig` can't also set a tool choice: it goes inside.
    fn make_tools_off(&self, mut guard: RequestPatch) -> RequestPatch {
        let Some(Value::Object(config)) = self.settings.params.get(TOOL_CONFIG_PARAM) else {
            return guard;
        };
        let mut config = config.clone();
        config.insert("functionCallingConfig".into(), json!({ "mode": "NONE" }));
        guard.tool_choice = None;
        guard.additional_params = Some(json!({ TOOL_CONFIG_PARAM: config }));
        guard
    }
}

impl AgentHook for ChatRules {
    async fn on_completion_call(&self, _ctx: &HookContext, event: CompletionCallEvent<'_>) -> CompletionCallAction {
        let mut patch = self.build_patch(event.history, event.prompt, event.turn);
        // The provider's body fields go in the turn's patch: Rig lets the tools change only here.
        if !self.settings.params.is_empty() {
            let own = patch.get_or_insert_default();
            let mut params = self.settings.params.clone();
            if let Some(Value::Object(set)) = own.additional_params.take() {
                params.extend(set);
            }
            own.additional_params = Some(Value::Object(params));
        }
        patch.map_or(CompletionCallAction::Continue, CompletionCallAction::Patch)
    }

    async fn on_dispatch(&self, _ctx: &HookContext, event: DispatchEvent<'_>) -> DispatchAction {
        match event.kind {
            EffectKind::Completion { request, stream } => {
                let original = request.as_ref();
                let mut request = self.settings.apply_options(original.clone());
                // The same for every chat, so a new one reuses them; providers that cache without markers ignore it.
                request.cache_points = vec![CachePoint::System];
                // Only the final call gets a note here: nothing follows it in the reply.
                if self.state.lock().final_turns.contains(&event.turn) {
                    request = append_final_answer(&request);
                }
                DispatchAction::Patch(EffectKind::Completion {
                    request: Arc::new(request),
                    stream: *stream,
                })
            }
            EffectKind::ToolCall { name, args } => {
                let mut state = self.state.lock();
                let Some(budget) = state.budget.as_mut() else {
                    return DispatchAction::Proceed;
                };
                let input: Value = serde_json::from_str(args).unwrap_or(Value::Null);
                // A refused call never runs: the model reads the refusal as the call's result.
                match budget.check_call(name, &input) {
                    CallVerdict::Run => DispatchAction::Proceed,
                    CallVerdict::Repeated => {
                        DispatchAction::Deny(ErrorReport::new(ErrorKind::Request, REPEATED_CALL_TEXT))
                    }
                    CallVerdict::OverLimit => {
                        DispatchAction::Deny(ErrorReport::new(ErrorKind::Request, CALL_LIMIT_TEXT))
                    }
                }
            }
            _ => DispatchAction::Proceed,
        }
    }

    async fn on_outcome(&self, _ctx: &HookContext, event: OutcomeEvent<'_>) -> OutcomeAction {
        let Some(name) = event.tool_name() else {
            return OutcomeAction::Proceed;
        };
        let call_id = event.call_id.map(ToString::to_string).unwrap_or_default();
        let published = event
            .tool_context()
            .and_then(|context| context.result::<ToolCallRecord>().ok().flatten())
            .map(|record| record.0);
        // A call the budget refused never ran: skipped, not failed.
        let skipped = event.tool_result().is_some_and(|r| r.is_skipped());
        let mut result = published.unwrap_or_else(|| ToolResult {
            content: event
                .tool_result()
                .and_then(|r| r.output().as_text().map(str::to_owned))
                .unwrap_or_default(),
            is_error: !skipped && event.tool_result().is_none_or(|r| !r.is_success()),
            ..ToolResult::default()
        });
        result.meta.skipped = skipped;
        result.call_id = call_id.clone();
        if result.meta.tool_name.is_empty() {
            result.meta.tool_name = name.to_owned();
        }
        let mut state = self.state.lock();
        let note = if skipped {
            None
        } else {
            state.budget.as_ref().and_then(CallBudget::read_note)
        };
        state.results.insert(call_id, result);
        drop(state);
        // The budget note joins the result the model reads.
        let (Some(note), Some(answer)) = (note, event.tool_result()) else {
            return OutcomeAction::Proceed;
        };
        let Some(text) = answer.output().as_text() else {
            return OutcomeAction::Proceed;
        };
        let noted = answer
            .clone()
            .with_output(ToolOutput::text(format!("{text}\n\n{note}")));
        OutcomeAction::Replace(Ok(Answered::ToolResult { result: noted }))
    }

    async fn on_model_turn_finished(&self, _ctx: &HookContext, event: ModelTurnFinished<'_>) -> ModelTurnAction {
        let mut state = self.state.lock();
        state.finish_reason = event.finish_reason.cloned();
        state.is_paused = anthropic::is_paused(event.raw);
        ModelTurnAction::Continue
    }

    async fn on_invalid_tool_call(
        &self,
        _ctx: &HookContext,
        event: &InvalidToolCallContext,
    ) -> Option<InvalidToolCallAction> {
        match event.reason {
            InvalidToolCallReason::UnknownTool | InvalidToolCallReason::DisallowedByToolChoice => {
                Some(InvalidToolCallAction::Skip {
                    reason: format!(
                        "Model tried to call unavailable tool '{}'. Available tools: {}.",
                        event.tool_name,
                        event.allowed_tools.join(", ")
                    ),
                })
            }
            _ => None,
        }
    }
}

/// A run's failure as the crate's error.
fn map_prompt_error(error: PromptError) -> Error {
    match error {
        PromptError::Provider(error) => crate::providers::to_ai_error(error),
        // A failure inside the stream arrives as its report.
        PromptError::Report(report) => crate::providers::to_ai_error(ProviderError::Relayed(Box::new(report))),
        PromptError::Cancelled { .. } => Error::Cancelled,
        other => crate::providers::unexplained(&other.to_string()),
    }
}

/// The reply produced no text: why, as the user is told.
fn build_empty_reply_error(finish_reason: Option<&FinishReason>) -> Error {
    tracing::warn!("Produced no text. finishReason: {finish_reason:?}");
    let reason = match finish_reason {
        Some(FinishReason::ContentFilter) => "content-filter".to_owned(),
        Some(FinishReason::Stop) => "stop".to_owned(),
        Some(FinishReason::Length) => "length".to_owned(),
        Some(FinishReason::ToolCalls) => "tool-calls".to_owned(),
        Some(FinishReason::Other(other)) => other.clone(),
        Some(other) => format!("{other:?}"),
        None => "unknown".to_owned(),
    };
    Error::EmptyReply { reason }
}

/// The window after the reply is its last call's prompt and reply; the usage sums every tool step, so it can't say this.
fn compute_context(usage: &rig_core::completion::Usage) -> Option<ContextTokens> {
    let prompt = usage.input_tokens.filter(|t| *t > 0)?;
    Some(ContextTokens {
        prompt,
        cached: usage.cached_input_tokens.unwrap_or(0),
        reply: usage.output_tokens.unwrap_or(0),
    })
}

/// Turns the run's stream into events.
struct EventMapper {
    citations: CitationFilter,
    ending: EndingFilter,
    answer: String,
    usage: Usage,
    context: Option<ContextTokens>,
    failed: bool,
    state: Arc<Mutex<RunState>>,
    clock: StreamClock,
    /// Model turns begun so far: a part's index restarts with each turn, so a tool call's key is `turn.part`.
    turns: u32,
    /// The model streamed its thinking (then its time and tokens count; thinking kept to itself is left out of both).
    streamed_reasoning: bool,
    /// Whitespace not yet followed by words: it shows with the words, and goes if a step comes first.
    held_space: String,
}

/// The time the model spent streaming: each model turn from its first streamed item to its last, summed.
#[derive(Default)]
struct StreamClock {
    turn: Option<(Instant, Instant)>,
    total: Duration,
}

impl StreamClock {
    /// The model streamed something; true when it begins a new turn.
    fn tick(&mut self) -> bool {
        let now = Instant::now();
        match &mut self.turn {
            Some((_, last)) => {
                *last = now;
                false
            }
            None => {
                self.turn = Some((now, now));
                true
            }
        }
    }

    /// The model's turn is over (a tool runs next, or the reply ends).
    fn close_turn(&mut self) {
        if let Some((first, last)) = self.turn.take() {
            self.total += last - first;
        }
    }

    /// `tokens` over the streaming time; None when the model streamed too briefly for a rate to mean anything.
    fn tokens_per_second(&mut self, tokens: Option<u64>) -> Option<f64> {
        self.close_turn();
        let tokens = tokens.filter(|n| *n > 0)?;
        (self.total >= MIN_TIMED_STREAMING).then(|| tokens as f64 / self.total.as_secs_f64())
    }
}

impl EventMapper {
    /// Words of the answer; whitespace alone waits for them, so a stray newline before a step never becomes a part.
    fn push_text(&mut self, text: String, events: &mut Vec<AgentEvent>) {
        if text.is_empty() {
            return;
        }
        if text.chars().all(char::is_whitespace) {
            self.held_space.push_str(&text);
            return;
        }
        let text = std::mem::take(&mut self.held_space) + &text;
        self.answer.push_str(&text);
        events.push(AgentEvent::TextDelta(text));
    }

    fn map_item(&mut self, item: std::result::Result<MultiTurnStreamItem, PromptError>) -> Vec<AgentEvent> {
        let mut events = Vec::new();
        if self.failed {
            return events;
        }
        if matches!(item, Ok(MultiTurnStreamItem::StreamAssistantItem(_))) && self.clock.tick() {
            self.turns += 1;
        }
        let received = item.is_ok();
        match item {
            Ok(MultiTurnStreamItem::StreamAssistantItem(Item::Event(event))) => match event {
                StreamEvent::Start {
                    part,
                    kind: PartKind::ToolCall,
                    name: Some(name),
                } => {
                    self.held_space.clear();
                    self.ending.reset();
                    events.push(AgentEvent::ToolCallPreparing {
                        key: self.call_key(part),
                        tool_name: name.as_str().to_owned(),
                    });
                }
                StreamEvent::End {
                    part,
                    content: AssistantContent::ToolCall(_),
                } => events.push(AgentEvent::ToolCallPrepared {
                    key: self.call_key(part),
                }),
                StreamEvent::Text { text, .. } => {
                    let text = self.citations.filter_delta(&text);
                    let text = self.ending.filter_delta(&text);
                    self.push_text(text, &mut events);
                }
                StreamEvent::Reasoning { text, .. } if !text.is_empty() => {
                    self.held_space.clear();
                    self.streamed_reasoning = true;
                    events.push(AgentEvent::ReasoningDelta(text));
                }
                StreamEvent::End {
                    content: AssistantContent::Text(text),
                    ..
                } => {
                    let held = self.citations.finish_text();
                    let held = self.ending.filter_delta(&held);
                    self.push_text(held, &mut events);
                    let held = self.ending.finish_text();
                    self.push_text(held, &mut events);
                    let sources: Vec<WebSource> = text
                        .citations()
                        .iter()
                        .flat_map(|c| c.sources.iter())
                        .filter_map(|s| match &s.location {
                            SourceLocation::Url { url } => Some(WebSource {
                                url: url.clone(),
                                title: s.title.clone(),
                            }),
                            _ => None,
                        })
                        .collect();
                    if !sources.is_empty() {
                        events.push(AgentEvent::SourcesFound(sources));
                    }
                }
                _ => {}
            },
            Ok(MultiTurnStreamItem::ToolExecutionStarted { tool_call }) => {
                self.clock.close_turn();
                events.push(AgentEvent::ToolCallStarted {
                    call_id: tool_call.id.to_string(),
                    tool_name: tool_call.function.name.as_str().to_owned(),
                    input: tool_call.function.arguments_value(),
                });
            }
            Ok(MultiTurnStreamItem::ToolResult { tool_result }) => {
                let call_id = tool_result.call.to_string();
                let result = self
                    .state
                    .lock()
                    .results
                    .remove(&call_id)
                    .unwrap_or_else(|| ToolResult {
                        call_id: call_id.clone(),
                        content: tool_result
                            .content
                            .iter()
                            .filter_map(|c| c.as_text())
                            .collect::<Vec<_>>()
                            .join(""),
                        is_error: tool_result.is_error,
                        ..ToolResult::default()
                    });
                self.citations.allow_passages(&result.meta.document_citations);
                events.push(AgentEvent::ToolCallFinished {
                    call_id,
                    result: Box::new(result),
                });
            }
            Ok(MultiTurnStreamItem::CompletionCall(call)) => {
                self.usage += call.usage;
                events.push(AgentEvent::CallFinished {
                    usage: self.usage.into(),
                });
            }
            Ok(MultiTurnStreamItem::FinalResponse(response)) => {
                self.context = response
                    .completion_calls
                    .last()
                    .and_then(|call| compute_context(&call.usage));
            }
            Ok(_) => {}
            Err(error) => {
                self.failed = true;
                events.push(AgentEvent::Failed(map_prompt_error(error)));
            }
        }
        if received && events.is_empty() {
            events.push(AgentEvent::Working);
        }
        events
    }

    /// A tool call's key within the reply: its model turn and its part in that turn.
    fn call_key(&self, part: Part) -> String {
        format!("{}.{}", self.turns, part.index())
    }

    /// The output tokens the streaming time covers: thinking the model kept to itself was neither streamed nor timed.
    fn timed_tokens(&self) -> Option<u64> {
        let output = self.usage.output_tokens?;
        let hidden = if self.streamed_reasoning {
            0
        } else {
            self.usage.reasoning_tokens.unwrap_or(0)
        };
        Some(output.saturating_sub(hidden))
    }

    fn finish_run(&mut self) -> Option<AgentEvent> {
        if self.failed {
            return None;
        }
        let held = self.citations.finish_text();
        let held = self.ending.filter_delta(&held);
        self.answer.push_str(&held);
        let held = self.ending.finish_text();
        self.answer.push_str(held.trim_end());
        if self.answer.is_empty() {
            let reason = self.state.lock().finish_reason.clone();
            return Some(AgentEvent::Failed(build_empty_reply_error(reason.as_ref())));
        }
        // One look at the run's state: its lock is held once.
        let (call_limit_reached, length_limit_reached) = {
            let state = self.state.lock();
            (
                !state.final_turns.is_empty(),
                state.finish_reason == Some(FinishReason::Length),
            )
        };
        Some(AgentEvent::Finished {
            text: std::mem::take(&mut self.answer),
            // Cut off at the output limit, the ending is cut off too.
            ending: if length_limit_reached {
                Ending::default()
            } else {
                self.ending.read()
            },
            context: self.context,
            tokens_per_second: self.clock.tokens_per_second(self.timed_tokens()),
            call_limit_reached,
            length_limit_reached,
        })
    }
}

/// What a run's tools add to each request: those always sent, and `tool_search` when some wait to be found.
pub fn estimate_sent_tool_tokens(tools: &ToolRegistry) -> usize {
    let deferred = DeferredTools::from_registry(tools);
    let search = (!deferred.is_empty()).then(|| estimate_tool_tokens(&ToolSearchTool::new(deferred)));
    let always: usize = tools
        .list_tools()
        .iter()
        .filter(|t| !t.deferred())
        .map(|t| estimate_tool_tokens(t.as_ref()))
        .sum();
    always + search.unwrap_or(0)
}

/// What the deferred tools already found add to each request.
fn estimate_found_tool_tokens(tools: &ToolRegistry, deferred: &DeferredTools) -> usize {
    let found = deferred.list_revealed();
    let sent = tools
        .list_tools()
        .iter()
        .filter(|t| found.iter().any(|name| name == t.name()));
    sent.map(|t| estimate_tool_tokens(t.as_ref())).sum()
}

/// The most times one reply goes on after a pause.
const MAX_RESUMES: usize = 5;

type RunItem = std::result::Result<MultiTurnStreamItem, PromptError>;

/// A reply's run: when its last model call only paused, another run takes it up from there.
struct RunStream {
    agent: Agent,
    /// What the current run started from, its prompt left out.
    history: Vec<Message>,
    max_turns: usize,
    items: BoxStream<'static, RunItem>,
    resumes_left: usize,
    state: Arc<Mutex<RunState>>,
}

impl RunStream {
    fn start(
        agent: Agent,
        prompt: Message,
        history: Vec<Message>,
        max_turns: usize,
        state: Arc<Mutex<RunState>>,
    ) -> Self {
        let items = run_agent(&agent, prompt, &history, max_turns);
        Self {
            agent,
            history,
            max_turns,
            items,
            resumes_left: MAX_RESUMES,
            state,
        }
    }

    /// Goes on from `messages`, what the paused run added: the paused reply is the prompt, unchanged.
    fn resume(&mut self, messages: &[Message]) {
        if self.resumes_left == 0 {
            tracing::warn!("The reply paused more than {MAX_RESUMES} times; it ends here");
            return;
        }
        let Some((paused, before)) = messages.split_last() else {
            return;
        };
        self.resumes_left -= 1;
        self.history.extend(before.iter().cloned());
        self.items = run_agent(&self.agent, paused.clone(), &self.history, self.max_turns);
    }

    fn into_items(self) -> BoxStream<'static, RunItem> {
        stream::unfold(self, |mut run| async move {
            let item = run.items.next().await?;
            if let Ok(MultiTurnStreamItem::FinalResponse(response)) = &item
                && run.state.lock().is_paused
            {
                run.resume(&response.messages);
            }
            Some((item, run))
        })
        .boxed()
    }
}

fn run_agent(agent: &Agent, prompt: Message, history: &[Message], max_turns: usize) -> BoxStream<'static, RunItem> {
    let run = agent.prompt(prompt).history(history.iter().cloned());
    run.max_turns(max_turns).stream().boxed()
}

/// The run, set up: the history converted, the tools bridged, our hook on.
async fn start_run(request: ChatRequest) -> Result<BoxStream<'static, AgentEvent>> {
    let ChatRequest {
        model,
        system_prompt,
        messages,
        tools,
        tool_context,
        max_tool_calls,
        context_tokens,
        input,
        files,
        provider_tools,
        additional_params,
        settings,
    } = request;

    let deferred = DeferredTools::from_registry(&tools);
    deferred.reveal_tools(&list_revealed_tools(&messages));
    let mut citations = CitationFilter::default();
    citations.allow_passages(&list_cited_passages(&messages));
    deferred.reveal_tools(&list_named_tools(&messages, &tools));
    let mut sent: Vec<Arc<dyn AgentTool>> = tools.list_tools().to_vec();
    // Deferred tools load only once the model finds them with tool_search (sent only when something is deferred).
    if !deferred.is_empty() {
        sent.push(Arc::new(ToolSearchTool::new(deferred.clone())));
    }
    let tool_names: BTreeSet<String> = sent.iter().map(|t| t.name().to_owned()).collect();
    let room = compute_message_room(
        context_tokens,
        estimate_tokens(&system_prompt)
            + estimate_sent_tool_tokens(&tools)
            + estimate_found_tool_tokens(&tools, &deferred),
    );

    let mut history = to_model_messages(&messages, &tool_names, &input, &files).await;
    let prompt = history
        .pop()
        .ok_or_else(|| Error::InvalidInput("A reply needs the user's message".into()))?;
    let has_tools = !sent.is_empty();
    let always_on = (!deferred.is_empty()).then(|| {
        sent.iter()
            .filter(|t| !t.deferred())
            .map(|t| t.name().to_owned())
            .collect::<Vec<_>>()
    });

    // A provider config that sets its own toolConfig takes no separate tool choice (Rig refuses both).
    let own_tool_config = settings.params.contains_key(TOOL_CONFIG_PARAM);
    let state = Arc::new(Mutex::new(RunState {
        budget: has_tools.then(|| CallBudget::new(max_tool_calls)),
        ..RunState::default()
    }));
    let rules = ChatRules {
        room,
        always_on,
        deferred,
        settings,
        state: Arc::clone(&state),
    };

    let mut builder = AgentBuilder::new(model).preamble(system_prompt).add_hook(rules);
    if has_tools {
        let rig_tools = sent
            .into_iter()
            .map(|tool| to_rig_tool(tool, tool_context.clone()))
            .collect::<Result<Vec<_>>>()?;
        builder = builder.dynamic_tools(rig_tools);
        if !own_tool_config {
            builder = builder.tool_choice(rig_core::message::ToolChoice::Auto);
        }
    }
    if !provider_tools.is_empty() {
        builder = builder.provider_tools(provider_tools);
    }
    if let Some(params) = additional_params {
        builder = builder.additional_params(params);
    }
    let agent = builder.build();
    // Every model call before the answer makes at least one call, so the turns allow one refusal per call.
    let max_turns = if has_tools { max_tool_calls * 2 + 1 } else { 1 };
    let run = RunStream::start(agent, prompt, history, max_turns, Arc::clone(&state));

    let mapper = Arc::new(Mutex::new(EventMapper {
        citations,
        ending: EndingFilter::default(),
        answer: String::new(),
        usage: Usage::default(),
        context: None,
        failed: false,
        state,
        clock: StreamClock::default(),
        turns: 0,
        streamed_reasoning: false,
        held_space: String::new(),
    }));
    let tail = Arc::clone(&mapper);
    let events = run
        .into_items()
        .flat_map(move |item| stream::iter(mapper.lock().map_item(item)))
        .chain(stream::once(async move { tail.lock().finish_run() }).filter_map(futures::future::ready));
    Ok(events.boxed())
}

/// Runs one chat reply: the model decides which tools to call and when to answer. Dropping the stream stops the run.
pub fn stream_chat(request: ChatRequest) -> BoxStream<'static, AgentEvent> {
    stream::once(start_run(request))
        .flat_map(|started| match started {
            Ok(events) => events,
            Err(error) => stream::once(async move { AgentEvent::Failed(error) }).boxed(),
        })
        .boxed()
}

/// The text of a stored message: its text parts joined (what the chat shows of it).
pub fn read_message_text(message: &ChatMessage) -> String {
    message
        .parts
        .iter()
        .filter(|p| str_field(p, "type") == "text")
        .map(|p| str_field(p, "text"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prompts::chat::make_budget_note;
    use crate::tools::testing::{AppTool, chat_context, open_test_data};
    use crate::tools::tool_search::TOOL_SEARCH_TOOL;
    use crate::tools::{AgentTool, ToolResultMeta, build_builtin_registry, ok};
    use futures::future::BoxFuture;
    use rig_agent::test_utils::{MockCompletionModel, MockStreamEvent};
    use rig_core::completion::CompletionRequest;
    use rig_core::message::ToolChoice;

    fn question(text: &str) -> ChatMessage {
        ChatMessage {
            role: "user".into(),
            parts: vec![json!({"type": "text", "text": text})],
            ..ChatMessage::default()
        }
    }

    /// A tool named `lookup` that answers with what it was asked.
    struct Lookup;

    impl AgentTool for Lookup {
        fn name(&self) -> &str {
            "lookup"
        }
        fn description(&self) -> String {
            "Look a word up".into()
        }
        fn parameters(&self) -> Value {
            json!({"type": "object", "properties": {"q": {"type": "string"}}, "required": ["q"]})
        }
        fn execute<'a>(&'a self, args: Value, _context: &'a ToolContext) -> BoxFuture<'a, Result<ToolResult>> {
            Box::pin(async move {
                Ok(ok(
                    format!("found {}", args["q"].as_str().unwrap_or_default()),
                    ToolResultMeta {
                        result_count: Some(1),
                        ..ToolResultMeta::default()
                    },
                ))
            })
        }
    }

    fn request(model: &MockCompletionModel, tools: ToolRegistry) -> ChatRequest {
        let mut request = ChatRequest::new(
            model.clone().into(),
            "Be brief.".into(),
            vec![question("What is a fox?")],
            chat_context().0,
        );
        request.tools = tools;
        request
    }

    fn with_lookup() -> ToolRegistry {
        let mut tools = ToolRegistry::new();
        tools.register_tool(Arc::new(Lookup)).unwrap();
        tools
    }

    #[tokio::test]
    async fn streams_text_and_runs_a_tool_call_end_to_end() {
        let model = MockCompletionModel::from_stream_turns([
            vec![
                // A stray newline before the call (Ollama's nemotron sends one) is no part of the answer.
                MockStreamEvent::text("\n"),
                MockStreamEvent::tool_call("p1", "lookup", json!({"q": "fox"})).with_call_id("call_1"),
                MockStreamEvent::final_response_with_total_tokens(4),
            ],
            vec![
                MockStreamEvent::text("A fox "),
                MockStreamEvent::text("is a canid."),
                MockStreamEvent::final_response_with_total_tokens(6),
            ],
        ]);
        let events: Vec<AgentEvent> = stream_chat(request(&model, with_lookup())).collect().await;

        // The call shows as soon as the model names its tool, before it runs.
        let (preparing, key) = events
            .iter()
            .enumerate()
            .find_map(|(i, e)| match e {
                AgentEvent::ToolCallPreparing { key, tool_name } if tool_name == "lookup" => Some((i, key.clone())),
                _ => None,
            })
            .unzip();
        let prepared = events
            .iter()
            .position(|e| matches!(e, AgentEvent::ToolCallPrepared { key: done } if Some(done) == key.as_ref()));
        let started = events
            .iter()
            .position(|e| matches!(e, AgentEvent::ToolCallStarted { tool_name, .. } if tool_name == "lookup"));
        let finished = events.iter().position(|e| matches!(e, AgentEvent::ToolCallFinished { result, .. } if result.content == "found fox" && result.meta.result_count == Some(1)));
        let first_text = events.iter().position(|e| matches!(e, AgentEvent::TextDelta(_)));
        assert!(
            preparing.unwrap() < prepared.unwrap()
                && prepared.unwrap() < started.unwrap()
                && started.unwrap() < finished.unwrap()
                && finished.unwrap() < first_text.unwrap(),
            "{events:?}"
        );
        let deltas: Vec<&str> = events
            .iter()
            .filter_map(|e| match e {
                AgentEvent::TextDelta(t) => Some(t.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(deltas, vec!["A fox ", "is a canid."]);
        assert!(matches!(events.last(), Some(AgentEvent::Finished { text, .. }) if text == "A fox is a canid."));

        let requests = model.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].tools.len(), 1);
        let second = serde_json::to_string(&requests[1].chat_history).unwrap();
        assert!(second.contains("found fox"), "{second}");
    }

    #[tokio::test]
    async fn turns_tools_off_and_says_answer_now_at_the_call_limit() {
        let call = |n: u32| {
            vec![
                MockStreamEvent::tool_call("p", "lookup", json!({"q": n.to_string()})).with_call_id(format!("c{n}")),
                MockStreamEvent::final_response_with_total_tokens(1),
            ]
        };
        let model = MockCompletionModel::from_stream_turns([
            call(1),
            call(2),
            vec![
                MockStreamEvent::text("Done."),
                MockStreamEvent::final_response_with_total_tokens(1),
            ],
        ]);
        let mut request = request(&model, with_lookup());
        request.max_tool_calls = 2;
        let events: Vec<AgentEvent> = stream_chat(request).collect().await;
        assert!(
            matches!(events.last(), Some(AgentEvent::Finished { text, .. }) if text == "Done."),
            "{events:?}"
        );
        let requests = model.requests();
        assert_eq!(requests.len(), 3);
        assert_eq!(requests[1].tool_choice, Some(ToolChoice::Auto));
        assert_eq!(requests[2].tool_choice, Some(ToolChoice::None));
        // The note comes last, after the tool results it follows (consecutive user messages are sent as one).
        let Some(Message::User { content }) = requests[2].chat_history.last().map(|m| m.as_ref()) else {
            panic!("the last message is the user's");
        };
        assert!(matches!(content.first(), Some(UserContent::ToolResult(_))));
        assert_eq!(
            content.last().and_then(UserContent::as_text),
            Some(super::super::step_guard::FINAL_ANSWER_PROMPT)
        );
    }

    /// Whether the request's history carries `text` (a tool result's, here).
    fn carries_text(request: &CompletionRequest, text: &str) -> bool {
        serde_json::to_string(&request.chat_history).is_ok_and(|history| history.contains(text))
    }

    #[test]
    fn a_named_app_starts_with_its_tools_found() {
        let mut asked = question("Check Linear");
        asked.parts.push(json!({
            "type": REFERENCES_PART,
            "data": { "context": "", "references": [
                { "reference": { "kind": "app", "id": "linear", "label": "Linear" }, "range": null, "send_whole": false },
            ]},
        }));
        let mut tools = ToolRegistry::new();
        tools.register_tool(Arc::new(AppTool)).unwrap();
        assert_eq!(list_named_tools(std::slice::from_ref(&asked), &tools), [AppTool::NAME]);
        assert!(list_named_tools(&[question("Check Linear")], &tools).is_empty());
    }

    #[tokio::test]
    async fn a_repeated_call_is_refused_and_tools_stay_on() {
        let same = |id: &str| {
            vec![
                MockStreamEvent::tool_call("p", "lookup", json!({"q": "fox"})).with_call_id(id),
                MockStreamEvent::final_response_with_total_tokens(1),
            ]
        };
        let model = MockCompletionModel::from_stream_turns([
            same("c1"),
            same("c2"),
            vec![
                MockStreamEvent::text("Done."),
                MockStreamEvent::final_response_with_total_tokens(1),
            ],
        ]);
        let events: Vec<AgentEvent> = stream_chat(request(&model, with_lookup())).collect().await;
        assert!(matches!(events.last(), Some(AgentEvent::Finished { .. })), "{events:?}");
        let requests = model.requests();
        assert_eq!(requests[2].tool_choice, Some(ToolChoice::Auto));
        assert!(carries_text(&requests[2], REPEATED_CALL_TEXT));
        assert!(carries_text(&requests[1], &make_budget_note(1, DEFAULT_MAX_TOOL_CALLS)));
    }

    /// A thinking model's blocks are bound to what came before them, so a reply's history is only ever added to.
    #[tokio::test]
    async fn each_request_extends_the_one_before_it() {
        let step = |q: &str, id: &str| {
            vec![
                MockStreamEvent::tool_call("p", "lookup", json!({"q": q})).with_call_id(id),
                MockStreamEvent::final_response_with_total_tokens(1),
            ]
        };
        let model = MockCompletionModel::from_stream_turns([
            step("fox", "c1"),
            step("den", "c2"),
            vec![
                MockStreamEvent::text("Done."),
                MockStreamEvent::final_response_with_total_tokens(1),
            ],
        ]);
        let events: Vec<AgentEvent> = stream_chat(request(&model, with_lookup())).collect().await;
        assert!(matches!(events.last(), Some(AgentEvent::Finished { .. })), "{events:?}");
        let requests = model.requests();
        for pair in requests.windows(2) {
            let (before, after) = (&pair[0].chat_history, &pair[1].chat_history);
            assert!(
                after.len() > before.len() && after[..before.len()] == before[..],
                "{before:?}\n{after:?}"
            );
        }
        assert!(
            requests.iter().all(|r| r.cache_points == [CachePoint::System]),
            "a new chat reuses the tools and system prompt"
        );
        let note = make_budget_note(1, DEFAULT_MAX_TOOL_CALLS);
        let in_result = requests[1].chat_history.iter().any(|m| {
            matches!(m.as_ref(), Message::User { content } if content.iter().any(|c|
                matches!(c, UserContent::ToolResult(r) if serde_json::to_string(&r.content).is_ok_and(|t| t.contains(&note)))))
        });
        assert!(in_result, "the budget note rides in the tool result");
        // The app's own copy of a result stays as the tool gave it.
        assert!(
            events
                .iter()
                .any(|e| matches!(e, AgentEvent::ToolCallFinished { result, .. } if result.content == "found fox"))
        );
    }

    #[tokio::test]
    async fn calls_made_at_once_past_the_limit_are_refused_then_tools_go_off() {
        let wide: Vec<MockStreamEvent> = (1..=3)
            .map(|i| MockStreamEvent::tool_call("p", "lookup", json!({"q": i})).with_call_id(format!("c{i}")))
            .chain([MockStreamEvent::final_response_with_total_tokens(1)])
            .collect();
        let model = MockCompletionModel::from_stream_turns([
            wide,
            vec![
                MockStreamEvent::text("Done."),
                MockStreamEvent::final_response_with_total_tokens(1),
            ],
        ]);
        let mut limited = request(&model, with_lookup());
        limited.max_tool_calls = 2;
        let events: Vec<AgentEvent> = stream_chat(limited).collect().await;
        assert!(matches!(events.last(), Some(AgentEvent::Finished { .. })), "{events:?}");
        let ran = events
            .iter()
            .filter(|e| matches!(e, AgentEvent::ToolCallFinished { result, .. } if result.content.starts_with("found")))
            .count();
        assert_eq!(ran, 2);
        let refused = events.iter().find_map(|e| match e {
            AgentEvent::ToolCallFinished { result, .. } if result.content == CALL_LIMIT_TEXT => Some(result),
            _ => None,
        });
        assert!(
            refused.is_some_and(|r| r.meta.skipped && !r.is_error),
            "a refused call is skipped, not failed"
        );
        let requests = model.requests();
        assert!(carries_text(&requests[1], CALL_LIMIT_TEXT));
        assert_eq!(requests[1].tool_choice, Some(ToolChoice::None));
    }

    #[tokio::test]
    async fn deferred_tools_are_hidden_until_tool_search_reveals_them() {
        let data = open_test_data();
        let mut tools = build_builtin_registry(&data).unwrap();
        tools.register_tool(Arc::new(AppTool)).unwrap();
        let model = MockCompletionModel::from_stream_turns([
            vec![
                MockStreamEvent::tool_call("p", TOOL_SEARCH_TOOL, json!({"query": "linear issue"})).with_call_id("s1"),
                MockStreamEvent::final_response_with_total_tokens(1),
            ],
            vec![
                MockStreamEvent::text("Here."),
                MockStreamEvent::final_response_with_total_tokens(1),
            ],
        ]);
        let events: Vec<AgentEvent> = stream_chat(request(&model, tools)).collect().await;
        assert!(matches!(events.last(), Some(AgentEvent::Finished { .. })), "{events:?}");
        let names = |i: usize| {
            let mut names: Vec<String> = model.requests()[i].tools.iter().map(|t| t.name.to_string()).collect();
            names.sort();
            names
        };
        // The built-ins are always sent; the app's tool only once tool_search found it.
        assert_eq!(names(0), vec!["roci_knowledge", "roci_todo", "tool_search"]);
        assert_eq!(
            names(1),
            vec![AppTool::NAME, "roci_knowledge", "roci_todo", "tool_search"]
        );
    }

    #[tokio::test]
    async fn tools_found_earlier_in_the_chat_stay_loaded() {
        let data = open_test_data();
        let mut tools = build_builtin_registry(&data).unwrap();
        tools.register_tool(Arc::new(AppTool)).unwrap();
        let earlier = ChatMessage {
            role: "model".into(),
            provider: Some("test".into()),
            parts: vec![json!({
                "type": format!("tool-{TOOL_SEARCH_TOOL}"), "toolCallId": "s1", "state": "output-available",
                "input": {"query": "chart"},
                "output": {"content": "found", "isError": false, "meta": {"tool_name": TOOL_SEARCH_TOOL, "execution_ms": 0, "revealed_tools": [AppTool::NAME]}},
            })],
            ..ChatMessage::default()
        };
        let model = MockCompletionModel::from_stream_turns([vec![
            MockStreamEvent::text("Here."),
            MockStreamEvent::final_response_with_total_tokens(1),
        ]]);
        let mut chat = request(&model, tools);
        chat.messages = vec![question("Chart it"), earlier, question("Now as a table")];
        let events: Vec<AgentEvent> = stream_chat(chat).collect().await;
        assert!(matches!(events.last(), Some(AgentEvent::Finished { .. })), "{events:?}");
        let names: BTreeSet<String> = model.requests()[0].tools.iter().map(|t| t.name.to_string()).collect();
        assert!(names.contains(AppTool::NAME), "{names:?}");
    }

    #[tokio::test]
    async fn an_empty_reply_fails() {
        let model =
            MockCompletionModel::from_stream_turns([vec![MockStreamEvent::final_response_with_total_tokens(1)]]);
        let events: Vec<AgentEvent> = stream_chat(request(&model, ToolRegistry::new())).collect().await;
        assert!(
            matches!(events.last(), Some(AgentEvent::Failed(Error::EmptyReply { .. }))),
            "{events:?}"
        );
    }

    /// A failure inside the stream reaches us as Rig's report, not as a provider error.
    #[tokio::test]
    async fn a_prompt_too_long_for_the_model_says_so_mid_stream() {
        let model = MockCompletionModel::from_stream_turns([vec![MockStreamEvent::error(
            "the conversation exceeds the available context size",
        )]]);
        let events: Vec<AgentEvent> = stream_chat(request(&model, ToolRegistry::new())).collect().await;
        assert!(
            matches!(events.last(), Some(AgentEvent::Failed(Error::ContextTooLong(_)))),
            "{events:?}"
        );
    }

    #[tokio::test]
    async fn cleans_web_citation_markers() {
        let model = MockCompletionModel::from_stream_turns([vec![
            MockStreamEvent::text("Paris is \u{e200}cite\u{e202}tu"),
            MockStreamEvent::text("rn0\u{e201}the capital."),
            MockStreamEvent::final_response_with_total_tokens(1),
        ]]);
        let events: Vec<AgentEvent> = stream_chat(request(&model, ToolRegistry::new())).collect().await;
        assert!(
            matches!(events.last(), Some(AgentEvent::Finished { text, .. }) if text == "Paris is the capital."),
            "{events:?}"
        );
    }

    #[tokio::test]
    async fn a_history_that_does_not_fit_is_trimmed_and_a_long_question_still_goes() {
        let model = MockCompletionModel::from_stream_turns([vec![
            MockStreamEvent::text("ok"),
            MockStreamEvent::final_response_with_total_tokens(1),
        ]]);
        let mut req = request(&model, ToolRegistry::new());
        let reply = ChatMessage {
            role: "model".into(),
            provider: Some("openai".into()),
            parts: vec![json!({"type": "text", "text": "x".repeat(3_000)})],
            ..ChatMessage::default()
        };
        req.messages = vec![question("first"), reply, question("latest")];
        req.context_tokens = Some(1_000);
        let events: Vec<AgentEvent> = stream_chat(req).collect().await;
        assert!(matches!(events.last(), Some(AgentEvent::Finished { .. })), "{events:?}");
        let sent = serde_json::to_string(&model.requests()[0].chat_history).unwrap();
        assert!(!sent.contains("first") && sent.contains("latest"), "{sent}");

        let model = MockCompletionModel::from_stream_turns([vec![
            MockStreamEvent::text("ok"),
            MockStreamEvent::final_response_with_total_tokens(1),
        ]]);
        let mut req = request(&model, ToolRegistry::new());
        let long = "y".repeat(3_000);
        req.messages = vec![question("first"), question(&long)];
        req.context_tokens = Some(1_000);
        let events: Vec<AgentEvent> = stream_chat(req).collect().await;
        assert!(matches!(events.last(), Some(AgentEvent::Finished { .. })), "{events:?}");
        let sent = serde_json::to_string(&model.requests()[0].chat_history).unwrap();
        assert!(!sent.contains("first") && sent.contains(&long), "{sent}");
    }

    #[tokio::test]
    async fn history_replays_replies_with_their_tool_calls_and_prunes_tools_that_are_gone() {
        let reply = ChatMessage {
            role: "model".into(),
            provider: Some("openai".into()),
            parts: vec![
                json!({"type": "step-start"}),
                json!({"type": "reasoning", "text": "Look at the list first"}),
                json!({"type": "tool-roci_knowledge", "toolCallId": "a", "state": "output-available", "input": {"in": "todos"}, "output": {"content": "none", "isError": false}}),
                json!({"type": "tool-gone", "toolCallId": "b", "state": "output-available", "input": {}, "output": {"content": "x", "isError": false}}),
                json!({"type": "tool-roci_knowledge", "toolCallId": "c", "state": "input-available", "input": {}}),
                json!({"type": "step-start"}),
                json!({"type": "text", "text": "Nothing open."}),
            ],
            metadata: json!({"suggestions": ["Add one", "Why?"]}),
        };
        let streaming = ChatMessage {
            role: "model".into(),
            provider: Some("openai".into()),
            parts: vec![json!({"type": "text", "text": "half"})],
            metadata: json!({"state": "streaming"}),
        };
        let names: BTreeSet<String> = [KNOWLEDGE_TOOL.to_owned()].into();
        let files = HistoryFiles {
            app_data: PathBuf::new(),
            indexer: None,
        };
        let out = to_model_messages(
            &[question("todos?"), reply, streaming],
            &names,
            &[Modality::Text],
            &files,
        )
        .await;
        assert_eq!(out.len(), 4, "{out:?}");
        let text = serde_json::to_string(&out).unwrap();
        assert!(
            text.contains("\"none\"")
                && !text.contains("gone")
                && !text.contains("half")
                && !text.contains("Look at the list first"),
            "{text}"
        );
        assert!(
            matches!(&out[3], Message::Assistant(turn) if turn.text() == "Nothing open.\n\n<next_steps>\n- Add one\n- Why?\n</next_steps>")
        );
    }

    #[tokio::test]
    async fn attached_files_go_as_the_model_can_take_them() {
        let text_file = json!({"type": "file", "mediaType": "text/markdown", "filename": "notes.md", "url": "data:text/markdown;base64,SGVsbG8="});
        let image =
            json!({"type": "file", "mediaType": "image/png", "filename": "a.png", "url": "data:image/png;base64,AAAA"});
        let message = ChatMessage {
            role: "user".into(),
            parts: vec![
                json!({"type": "data-sentAt", "data": {"at": 0}}),
                text_file,
                image,
                json!({"type": "text", "text": "see"}),
            ],
            ..ChatMessage::default()
        };
        let files = HistoryFiles {
            app_data: PathBuf::new(),
            indexer: None,
        };
        let out = to_model_messages(
            std::slice::from_ref(&message),
            &BTreeSet::new(),
            &[Modality::Text],
            &files,
        )
        .await;
        let Message::User { content } = &out[0] else {
            panic!("a question")
        };
        assert!(content[0].as_text().unwrap().starts_with("[Sent "));
        assert_eq!(
            content[1].as_text(),
            Some("## File the user attached: notes.md\n\nHello")
        );
        assert_eq!(
            content[2].as_text(),
            Some("(The user attached \"a.png\", which you can't read. If it matters to the answer, say so.)")
        );
        let out = to_model_messages(&[message], &BTreeSet::new(), &[Modality::Text, Modality::Image], &files).await;
        let Message::User { content } = &out[0] else {
            panic!("a question")
        };
        assert!(matches!(content[2], UserContent::Image(_)));
    }
}
