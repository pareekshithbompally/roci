//! The one reader of a chat message's stored parts (the AI SDK shape kept whole, docs/adr/0015) into what the app shows.
//! A reply streaming, a reply just saved and a reply reloaded all go through it, so the app sees one shape for all
//! three.

use roci_ai::agent::{TokenUsage, WebSource};
use roci_ai::tools::ToolResultMeta;
use roci_core::models::registry::keys::ModelRef;
use roci_core::sessions::chats::{ChatMessageRow, ChatSessionResult};
use serde::Serialize;
use serde_json::{Map, Value, json};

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
    /// The failure a reply ended with; its parts are what it did before it failed.
    pub error: Option<String>,
    /// Follow-up questions offered under the last reply.
    pub suggestions: Vec<String>,
    pub usage: Option<TokenUsage>,
    /// How fast the model wrote the reply, output tokens a second; none when it streamed too briefly to tell.
    pub tokens_per_second: Option<f64>,
    /// The reply spent its turn's tool calls and answered without the rest: the chat offers to continue.
    pub call_limit_reached: bool,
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
    /// What the model read (the failure's text for a failed call).
    pub content: String,
    /// What only the app shows: citations, an image, a view, the meetings a find returned.
    pub meta: Option<ToolResultMeta>,
}

/// A chat with its messages as the chat shows them.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChatThread {
    pub id: String,
    pub title: String,
    pub meeting_id: Option<String>,
    pub last_message_at: i64,
    pub messages: Vec<ChatMessageView>,
    /// The model the chat keeps (`fixes_model`); None until a reply has gone through.
    pub model: Option<ModelRef>,
}

impl From<ChatSessionResult> for ChatThread {
    fn from(chat: ChatSessionResult) -> Self {
        Self {
            id: chat.id.0,
            title: chat.title,
            meeting_id: chat.meeting_id.map(|id| id.0),
            last_message_at: chat.last_message_at,
            model: None,
            messages: chat.messages.iter().map(read_row).collect(),
        }
        .with_model()
    }
}

impl ChatThread {
    fn with_model(mut self) -> Self {
        self.model = self
            .messages
            .iter()
            .find_map(|m| fixes_model(&m.role, m.error.is_some(), m.provider.as_deref(), m.model.as_deref()));
        self
    }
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
    let error = match (is_error, text_of("error")) {
        (true, Some(error)) => Some(error),
        // A failure saved before failed replies kept their work: its only text is the failure.
        (true, None) => {
            let error = words(&shown);
            shown.retain(|part| !matches!(part, MessagePart::Text { .. }));
            Some(error)
        }
        (false, _) => None,
    };
    ChatMessageView {
        id: id.to_string(),
        role: role.to_string(),
        text: words(&shown),
        parts: shown,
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
        tokens_per_second: metadata.get("tokensPerSecond").and_then(Value::as_f64),
        call_limit_reached: metadata
            .get("callLimitReached")
            .and_then(Value::as_bool)
            .unwrap_or(false),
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
                content: output
                    .and_then(|o| o.get("content"))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                meta: output
                    .and_then(|o| o.get("meta"))
                    .and_then(|meta| serde_json::from_value(meta.clone()).ok()),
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
    Some(ToolCallPart {
        id,
        name: name.to_string(),
        input_json: part.get("input").map_or_else(|| "{}".into(), Value::to_string),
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
        assert_eq!(old_failure.error.as_deref(), Some("The provider refused the key."));
        assert!(old_failure.parts.is_empty() && old_failure.text.is_empty());
    }
}
