//! Chat: one reply streamed as `ChatEvent`s, run by ai's agent loop, and saved the way the old chat saved it (the
//! question before the reply, the reply once it settles — finished, failed or stopped — then its title and follow-ups).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use futures::StreamExt;
use jiff::tz::TimeZone;
use roci_ai::agent::extras::ask_chat_extras;
use roci_ai::agent::r#loop::{
    ATTACHMENT_SEND_KEY, ChatMessage, ChatRequest, HistoryFiles, read_message_text, stream_chat,
};
use roci_ai::agent::{AgentEvent, ContextTokens, TokenUsage, WebSource};
use roci_ai::prompts::chat_extras::ChatExtrasWant;
use roci_ai::prompts::meetings::load_mentioned_meetings;
use roci_ai::prompts::personalization::{MemoryLine, PromptPersonalization, PromptTemplates};
use roci_ai::prompts::{
    ChatModalities, ChatPromptOptions, ChatToolset, format_chat_time_context, make_chat_system_prompt,
};
use roci_ai::providers::{
    CallSettings, CloudImageGenerator, ImageGenerator as _, ImageRequest, ModelLoad, ModelOptions, ProviderModel,
    ProviderType, ReasoningEffort, TOOL_CONFIG_PARAM, create_model, get_provider_type, get_web_search_tool_config,
    get_web_search_tools, make_chat_settings, resolve_chat_model,
};
use roci_ai::structured::find_context_tokens;
use roci_ai::tools::generate_audio::{AudioGenerator, GENERATE_AUDIO_TOOL, GenerateAudioTool, RenderedSpeech};
use roci_ai::tools::generate_image::{DrawnImage, GenerateImageTool, ImageGenerator};
use roci_ai::tools::show::ShowTool;
use roci_ai::tools::suggest_memory::{SuggestMemoryTool, list_memory_lines};
use roci_ai::tools::{
    Approval, LiveTranscript, ToolContext, ToolData, ToolRegistry, ToolResult, ToolResultMeta, build_builtin_registry,
};
use roci_core::meetings::MeetingId;
use roci_core::memories::get_memory_graph;
use roci_core::models::registry::SettingValues;
use roci_core::models::registry::images::has_image_model;
use roci_core::models::registry::keys::ModelRef;
use roci_core::models::registry::profile::{ModelProfile, read_profile};
use roci_core::models::registry::sources::get_provider_title;
use roci_core::models::registry::sources::{ON_DEVICE_PROVIDER, ResolvedModel};
use roci_core::models::registry::spine::Modality;
use roci_core::models::usage::{UsageCall, log_usage};
use roci_core::sessions::chats::{self, ChatMessageInput, ChatsUpsertInput};
use roci_core::sessions::items::count_items;
use roci_core::sessions::{self, SessionId};
use roci_core::settings::SettingKey;
use roci_core::settings::default_models::read_default_models;
use roci_core::settings::values::get_value;
use roci_core::transcription::meeting_live::MeetingLive;
use roci_core::transcription::pipeline::CancelToken;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use tokio::sync::mpsc;

use crate::approvals::{ApprovalRequest, ReplyApproval};
use crate::chat_attachments::MAX_ATTACHMENTS;
use crate::chat_parts::{
    ChatMessageView, STOPPED_TOOL_TEXT, ToolCallPart, fixes_model, read_message, read_tool, split_data,
};
use crate::chat_tools::read_tool_choices;
use crate::chat_wait::{LoadWatch, ReplyWait, Waited};
use crate::excerpt::{NOTICE_CHARS, make_excerpt};
use crate::mcp::ReplyApprover;
use crate::tool_activity::{ToolActivity, read_preparing};
use crate::{ApiError, ApiResult, Backend};

/// Events a reply can have waiting before the app reads them.
const CHANNEL_CAPACITY: usize = 256;
/// What a stopped reply says when nothing had shown yet.
const STOPPED_REPLY: &str = "[Stopped]";
/// The reply when no chat model is chosen.
const NO_MODEL_REPLY: &str = "Please select a model from the picker in the toolbar before sending a message.";
/// A new chat's title before its real one comes: the question's start.
const DRAFT_TITLE_MAX_CHARS: usize = 30;
/// Where chat usage rows are filed (the reply and its title and follow-ups).
const CHAT_USAGE: &str = "chat";

/// A question to send.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ChatInput {
    /// The chat it goes into; None starts a new one.
    pub session_id: Option<String>,
    pub text: String,
    /// A new chat's meeting (a chat opened from a meeting).
    pub meeting_id: Option<String>,
    /// Meetings the user @-mentioned: their summary, notes and to-dos (and a live one's transcript so far) go with the
    /// question.
    #[serde(default)]
    pub mentioned_meeting_ids: Vec<String>,
    /// A new chat's thinking level (a chat keeps the one it started with).
    #[serde(default)]
    pub reasoning_effort: ReasoningEffort,
    /// Runs the reply on the GGUF chat model at this path, in this process, instead of the chosen model (the CLI).
    pub model_file: Option<String>,
    /// Files sent with the question: documents kept in Knowledge, images the chat's own.
    #[serde(default)]
    pub attachments: Vec<ChatAttachment>,
}

/// A file sent with a question.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ChatAttachment {
    /// A file on disk (copied in, the original left alone), or a Knowledge file's app path (used as is).
    pub path: String,
    pub media_type: String,
    /// The name the chat shows.
    pub filename: String,
    /// A document goes to the model whole instead of being looked up as needed (Search, the default).
    #[serde(default)]
    pub send_whole: bool,
    /// Kept in Knowledge; else the chat's own, deleted with it.
    #[serde(default)]
    pub keep: bool,
    /// Its pages (or the image) are also searched as pictures.
    #[serde(default)]
    pub pictures: bool,
}

/// One event of a reply, in order (`ai::agent::AgentEvent`, one for one).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChatEvent {
    TextDelta {
        text: String,
    },
    ReasoningDelta {
        text: String,
    },
    /// A tool call started, or its result came: the call as the chat shows it (the same part the saved reply has).
    ToolCall {
        call: ToolCallPart,
    },
    SourcesFound {
        sources: Vec<WebSource>,
    },
    /// Where the local model's load is, before the reply can start. Live only: never saved.
    ModelLoad {
        load: ModelLoad,
    },
    /// The model began a tool call, its arguments still coming: live only, until `ToolCallPrepared` with the same `key`.
    ToolCallPreparing {
        key: String,
        tool_name: String,
        /// What it is about to do, from its tool alone.
        activity: ToolActivity,
    },
    /// The tool call `key` is fully written.
    ToolCallPrepared {
        key: String,
    },
    /// A chat tool proposed a write: its card, answered with `Backend::answer_approval` (also after the reply ends).
    Proposed {
        request: ApprovalRequest,
    },
    /// An MCP tool asks to run: answer with `Backend::answer_mcp_approval`; unanswered, it is denied after the limit.
    ApprovalNeeded {
        request: roci_ai::mcp::McpApprovalRequest,
    },
    /// The approval `call_id` is no longer waiting (its time ran out, or the reply stopped): take it away.
    ApprovalWithdrawn {
        call_id: String,
    },
    /// The reply finished and is saved: `message` is the reply as the chat will reload it. The stream stays open for
    /// its follow-ups (`Suggestions`), then ends.
    Finished {
        message: ChatMessageView,
    },
    /// The finished reply's follow-up questions, saved with it; the last event of a finished reply that has them.
    Suggestions {
        message_id: String,
        suggestions: Vec<String>,
    },
    /// The reply was stopped and what it wrote is saved; nothing follows.
    Stopped {
        message: ChatMessageView,
    },
    /// The reply failed; nothing follows. `message` is the saved reply (its work and its failure), when it was saved.
    Failed {
        error: ApiError,
        message: Option<ChatMessageView>,
    },
}

/// A reply being streamed. Read it with `next_event`; `cancel` stops it, keeping what it wrote so far.
pub struct ChatStream {
    session_id: String,
    question_id: String,
    reply_id: String,
    receiver: mpsc::Receiver<ChatEvent>,
    cancel: CancelToken,
}

impl ChatStream {
    /// The chat the reply is in (a new chat's id, for one just started).
    pub fn session_id(&self) -> String {
        self.session_id.clone()
    }

    /// The question's id in the chat, as it is saved.
    pub fn question_id(&self) -> String {
        self.question_id.clone()
    }

    /// The reply's id, from its first event to its saved message.
    pub fn reply_id(&self) -> String {
        self.reply_id.clone()
    }

    /// The next event; None once the reply has ended.
    pub async fn next_event(&mut self) -> Option<ChatEvent> {
        self.receiver.recv().await
    }

    /// Stops the reply; what it wrote so far is saved.
    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    /// What `cancel` uses, for a caller that reads the stream on one task and stops it from another (crates/ffi).
    pub fn get_cancel_token(&self) -> CancelToken {
        self.cancel.clone()
    }
}

/// One stored message as the chat keeps it: AI SDK parts and metadata, whole in its row's `data` (docs/adr/0015).
#[derive(Debug, Clone)]
struct Message {
    id: String,
    /// `user` or `model`, as rows store it.
    role: String,
    parts: Vec<Value>,
    metadata: Value,
    created_at: i64,
}

impl Message {
    fn from_row(row: &chats::ChatMessageRow) -> Self {
        let (parts, metadata) = split_data(row.data.as_deref());
        Self {
            id: row.id.clone(),
            role: row.role.clone(),
            parts,
            metadata,
            created_at: row.created_at,
        }
    }

    fn read_meta(&self, key: &str) -> Option<&str> {
        self.metadata.get(key).and_then(Value::as_str)
    }

    fn to_model_message(&self) -> ChatMessage {
        ChatMessage {
            role: self.role.clone(),
            provider: self.read_meta("provider").map(str::to_string),
            parts: self.parts.clone(),
            metadata: self.metadata.clone(),
        }
    }

    fn read_text(&self) -> String {
        read_message_text(&self.to_model_message())
    }

    /// The message as the chat shows it.
    fn to_view(&self) -> ChatMessageView {
        read_message(&self.id, &self.role, self.created_at, &self.parts, &self.metadata)
    }

    fn to_input(&self) -> ChatMessageInput {
        ChatMessageInput {
            id: self.id.clone(),
            role: self.role.clone(),
            text: self.read_text(),
            provider: self.read_meta("provider").map(str::to_string),
            model: self.read_meta("model").map(str::to_string),
            data: Some(json!({ "parts": self.parts, "metadata": self.metadata }).to_string()),
            created_at: self.created_at,
        }
    }
}

/// A chat as this reply works on it.
#[derive(Debug, Clone)]
struct Chat {
    id: String,
    title: String,
    meeting_id: Option<String>,
    messages: Vec<Message>,
}

impl Chat {
    /// The model the chat keeps (`fixes_model`).
    fn find_locked_model(&self) -> Option<ModelRef> {
        self.messages.iter().find_map(|m| {
            let failed = m.metadata.get("isError").and_then(Value::as_bool) == Some(true);
            fixes_model(&m.role, failed, m.read_meta("provider"), m.read_meta("model"))
        })
    }

    /// Every kept file the messages show (attached files, what tools made): the chat owns exactly these.
    fn list_asset_paths(&self) -> Vec<String> {
        let is_asset = |path: &str| path.starts_with("assets/");
        self.messages
            .iter()
            .flat_map(|m| m.parts.iter())
            .flat_map(|part| {
                if part["type"] == "file" {
                    return part["url"]
                        .as_str()
                        .filter(|u| is_asset(u))
                        .map(str::to_string)
                        .into_iter()
                        .collect();
                }
                ToolResultMeta::read_stored(&part["output"]["meta"])
                    .map(|meta| meta.media.into_iter().map(|media| media.path).collect::<Vec<_>>())
                    .unwrap_or_default()
            })
            .collect()
    }

    fn to_input(&self) -> ChatsUpsertInput {
        ChatsUpsertInput {
            id: SessionId(self.id.clone()),
            title: self.title.clone(),
            meeting_id: self.meeting_id.clone().map(MeetingId),
            last_message_at: self.messages.last().map_or_else(roci_core::now_ms, |m| m.created_at),
            messages: self.messages.iter().map(Message::to_input).collect(),
            created_at: None,
            asset_paths: self.list_asset_paths(),
        }
    }
}

/// A new chat's title: the question's start.
fn make_draft_title(text: &str) -> String {
    text.trim().chars().take(DRAFT_TITLE_MAX_CHARS).collect()
}

/// Settings › Personalization as prompts state it (`memories`: the saved memories, for a chat while Memory is on). The
/// setting keeps the old app's camelCase names (docs/adr/0015).
pub(crate) fn read_personalization(
    settings: &SettingValues,
    memories: Option<Vec<MemoryLine>>,
) -> PromptPersonalization {
    let saved = get_value(settings, SettingKey::Personalization)
        .cloned()
        .unwrap_or(Value::Null);
    let text = |value: &Value| value.as_str().map(str::to_string);
    let templates = saved
        .get("templates")
        .filter(|t| t.is_object())
        .map(|t| PromptTemplates {
            chat_style: text(&t["chatStyle"]),
            chat_titles: text(&t["chatTitles"]),
            summary_rules: text(&t["summaryRules"]),
        });
    PromptPersonalization {
        terms: saved["vocabulary"]
            .as_array()
            .map(|entries| entries.iter().filter_map(|e| text(&e["term"])).collect())
            .unwrap_or_default(),
        profile: serde_json::from_value(saved["profile"].clone()).ok(),
        responses: serde_json::from_value(saved["responses"].clone()).ok(),
        custom_instructions: text(&saved["customInstructions"]),
        templates,
        memories,
    }
}

/// Memory is on unless the user turned it off.
impl Backend {
    /// Settings › Personalization › View System Prompt: what the chat model is sent with every message, with the tools
    /// the user selected (and the connected servers'), the way a chat builds it.
    pub async fn get_system_prompt_preview(&self) -> ApiResult<String> {
        let settings = roci_core::settings::read_settings(self.store()).await?;
        let memory_on = is_memory_on(&settings);
        let memories = if memory_on {
            let graph = self.store().read_blocking(get_memory_graph).await?;
            Some(
                list_memory_lines(&graph)
                    .into_iter()
                    .map(|(id, text)| MemoryLine { id, text })
                    .collect(),
            )
        } else {
            None
        };
        let personalization = read_personalization(&settings, memories);
        let choices = read_tool_choices(&settings);
        let toolset = ChatToolset {
            meetings: choices.meetings,
            web_search: false,
            image: choices.image && has_image_model(&settings),
            audio: choices.audio,
            views: choices.views,
            apps: self.inner.mcp.client.list_connected_servers().await,
            memory: memory_on,
        };
        let meeting_count = self.store().read_blocking(count_items).await?.meetings;
        Ok(make_chat_system_prompt(&ChatPromptOptions {
            tools: &toolset,
            modalities: &ChatModalities {
                input: vec![Modality::Text],
                output: vec![Modality::Text],
            },
            meeting_count: usize::try_from(meeting_count).unwrap_or(0),
            time_context: &format_chat_time_context(&TimeZone::system()),
            personalization: Some(&personalization),
            app_name: &self.inner.app_name,
        }))
    }
}

pub(crate) fn is_memory_on(settings: &SettingValues) -> bool {
    roci_core::settings::personalization::read_personalization(settings)
        .memory
        .enabled
}

/// The meeting being recorded now, for the tools and @-mentions: its transcript so far.
struct LiveTail(MeetingLive);

impl LiveTranscript for LiveTail {
    fn running_transcript(&self, meeting_id: &str) -> Option<String> {
        self.0.get_running_transcript(meeting_id, None)
    }
}

/// generate_image's generator: the chosen image model, through the providers.
struct ImageBridge(CloudImageGenerator);

impl ImageGenerator for ImageBridge {
    fn generate_image<'a>(
        &'a self,
        prompt: &'a str,
        aspect_ratio: &'a str,
        session_id: Option<&'a SessionId>,
    ) -> futures::future::BoxFuture<'a, roci_ai::Result<DrawnImage>> {
        Box::pin(async move {
            let request = ImageRequest {
                prompt: prompt.to_string(),
                aspect_ratio: serde_json::from_value(json!(aspect_ratio)).unwrap_or_default(),
                session_id: session_id.map(ToString::to_string),
            };
            let image = self.0.generate_image(request).await?;
            Ok(DrawnImage {
                model: image.model,
                media: image.media,
            })
        })
    }
}

/// generate_audio's generator: the Read Aloud engine and voice, rendered without playing.
struct AudioBridge(Backend);

impl AudioGenerator for AudioBridge {
    fn generate_audio<'a>(&'a self, text: &'a str) -> futures::future::BoxFuture<'a, roci_ai::Result<RenderedSpeech>> {
        Box::pin(async move {
            self.0
                .render_read_aloud(text)
                .await
                .map_err(|error| roci_ai::Error::Tool {
                    tool: GENERATE_AUDIO_TOOL.into(),
                    message: error.message,
                })
        })
    }
}

/// The model a reply runs on, and what the request needs to know about it.
struct ChatModel {
    model: ProviderModel,
    provider: String,
    /// The provider's name as the user knows it, for a failure that names it.
    provider_title: String,
    model_id: String,
    /// The local load the reply can follow.
    load: LoadWatch,
    input: Vec<Modality>,
    output: Vec<Modality>,
    takes_tools: bool,
    context_tokens: Option<u64>,
    web_search: bool,
}

/// The question, saved in its chat, and what the reply needs from that step.
struct PostedQuestion {
    chat: Chat,
    settings: SettingValues,
    providers: Vec<roci_core::models::registry::ModelProvider>,
    is_new: bool,
    question_id: String,
    reply_id: String,
}

/// What the reply's task works with.
struct Reply {
    backend: Backend,
    chat: Chat,
    request: ChatRequest,
    /// The chat's model, bare: its title and follow-ups call.
    model: ProviderModel,
    provider: String,
    provider_title: String,
    model_id: String,
    load: LoadWatch,
    reply_id: String,
    want: ChatExtrasWant,
    personalization: PromptPersonalization,
    sender: mpsc::Sender<ChatEvent>,
    cancel: CancelToken,
}

impl Backend {
    /// Sends a question and streams its reply. The question is saved first (a new chat with it); the reply is saved once
    /// it settles, then its title (a new chat) and follow-ups are asked for and saved.
    pub async fn stream_chat(&self, input: ChatInput) -> ApiResult<ChatStream> {
        let question = self.post_question(&input).await?;
        let chosen = self
            .choose_chat_model(&input, &question.chat, &question.settings, &question.providers)
            .await;
        self.start_reply(question, chosen).await
    }

    /// Answers the chat's last question again, in place: the reply after it (failed or stopped) goes, the question stays.
    pub async fn retry_reply(&self, session_id: String, reasoning_effort: ReasoningEffort) -> ApiResult<ChatStream> {
        let question = self.repost_question(session_id, reasoning_effort).await?;
        let input = ChatInput {
            reasoning_effort,
            ..ChatInput::default()
        };
        let chosen = self
            .choose_chat_model(&input, &question.chat, &question.settings, &question.providers)
            .await;
        self.start_reply(question, chosen).await
    }

    /// The chat cut back to its last question, saved, for `retry_reply`.
    async fn repost_question(
        &self,
        session_id: String,
        reasoning_effort: ReasoningEffort,
    ) -> ApiResult<PostedQuestion> {
        let (settings, providers) = self.read_settings_and_providers().await?;
        let input = ChatInput {
            session_id: Some(session_id),
            reasoning_effort,
            ..ChatInput::default()
        };
        let mut chat = self.load_chat(&input, "").await?;
        let Some(asked) = chat.messages.iter().rposition(|message| message.role == "user") else {
            return Err(ApiError::new(
                "invalid_input",
                "the chat has no question to answer again",
            ));
        };
        chat.messages.truncate(asked + 1);
        let question_id = chat.messages[asked].id.clone();
        sessions::save_chat(self.store(), chat.to_input()).await?;
        Ok(PostedQuestion {
            chat,
            settings,
            providers,
            is_new: false,
            question_id,
            reply_id: roci_core::now_ms().to_string(),
        })
    }

    /// `stream_chat` on a model the caller gives (a test's mock).
    #[cfg(test)]
    async fn stream_chat_on(&self, input: ChatInput, chosen: ChatModel) -> ApiResult<ChatStream> {
        let question = self.post_question(&input).await?;
        self.start_reply(question, Ok(chosen)).await
    }

    /// The question in its chat (a new one for none), earlier follow-ups gone, saved.
    async fn post_question(&self, input: &ChatInput) -> ApiResult<PostedQuestion> {
        let text = input.text.trim().to_string();
        if text.is_empty() {
            return Err(ApiError::new("invalid_input", "a question needs text"));
        }
        if input.attachments.len() > MAX_ATTACHMENTS {
            return Err(ApiError::new(
                "invalid_input",
                format!("A message takes at most {MAX_ATTACHMENTS} files"),
            ));
        }
        let (settings, providers) = self.read_settings_and_providers().await?;
        let mut chat = self.load_chat(input, &text).await?;
        for message in &mut chat.messages {
            if let Some(metadata) = message.metadata.as_object_mut() {
                metadata.remove("suggestions");
            }
        }
        let now = roci_core::now_ms();
        let mut question = Message {
            id: now.to_string(),
            role: "user".into(),
            parts: vec![
                json!({ "type": "data-sentAt", "data": { "at": now } }),
                json!({ "type": "text", "text": text }),
            ],
            metadata: json!({ "createdAt": now }),
            created_at: now,
        };
        question.parts.extend(self.save_attachments(&input.attachments).await?);
        let mentioned = self.load_mentions(&chat, input).await;
        if !mentioned.is_empty() || !input.mentioned_meeting_ids.is_empty() {
            // `ids` names the meetings for the chips the chat shows; messages saved before it have only `context`.
            question.parts.push(json!({
                "type": "data-meetings",
                "data": { "context": mentioned, "ids": input.mentioned_meeting_ids },
            }));
        }
        let question_id = question.id.clone();
        chat.messages.push(question);
        sessions::save_chat(self.store(), chat.to_input()).await?;
        Ok(PostedQuestion {
            chat,
            settings,
            providers,
            is_new: input.session_id.is_none(),
            question_id,
            reply_id: (now + 1).to_string(),
        })
    }

    /// Starts the reply on `chosen`; with no usable model the reply is the notice the user is shown, saved like any
    /// reply (as the old chat did).
    async fn start_reply(&self, posted: PostedQuestion, chosen: ApiResult<ChatModel>) -> ApiResult<ChatStream> {
        let PostedQuestion {
            mut chat,
            settings,
            is_new,
            question_id,
            reply_id,
            ..
        } = posted;
        let (sender, receiver) = mpsc::channel(CHANNEL_CAPACITY);
        let cancel = CancelToken::new();
        let stream = ChatStream {
            session_id: chat.id.clone(),
            question_id,
            reply_id: reply_id.clone(),
            receiver,
            cancel: cancel.clone(),
        };
        let chosen = match chosen {
            Ok(chosen) => chosen,
            Err(problem) => {
                let now = roci_core::now_ms();
                let mut metadata = json!({ "createdAt": now, "state": "complete" });
                record_failure(&mut metadata, &problem);
                let notice = Message {
                    id: reply_id,
                    role: "model".into(),
                    parts: Vec::new(),
                    metadata,
                    created_at: now,
                };
                let message = Some(notice.to_view());
                chat.messages.push(notice);
                sessions::save_chat(self.store(), chat.to_input()).await?;
                let _ = sender
                    .send(ChatEvent::Failed {
                        error: problem,
                        message,
                    })
                    .await;
                return Ok(stream);
            }
        };

        let memory_on = is_memory_on(&settings);
        let memories = if memory_on {
            let graph = self.store().write_blocking(|conn| get_memory_graph(conn)).await?;
            Some(
                list_memory_lines(&graph)
                    .into_iter()
                    .map(|(id, text)| MemoryLine { id, text })
                    .collect(),
            )
        } else {
            None
        };
        let personalization = read_personalization(&settings, memories);
        let (tools, toolset, mcp_settings) = self
            .build_chat_tools(
                chosen.takes_tools,
                chosen.web_search,
                &settings,
                memory_on,
                sender.clone(),
            )
            .await?;
        let meeting_count = self.store().write_blocking(|conn| count_items(conn)).await?.meetings;
        let system_prompt = make_chat_system_prompt(&ChatPromptOptions {
            tools: &toolset,
            modalities: &ChatModalities {
                input: chosen.input.clone(),
                output: chosen.output.clone(),
            },
            meeting_count: usize::try_from(meeting_count).unwrap_or(0),
            time_context: &format_chat_time_context(&TimeZone::system()),
            personalization: Some(&personalization),
            app_name: &self.inner.app_name,
        });
        let approval: Arc<dyn Approval> = Arc::new(ReplyApproval {
            approvals: self.inner.approvals.clone(),
            sender: sender.clone(),
        });
        let context = ToolContext {
            approval,
            session_id: Some(SessionId(chat.id.clone())),
        };
        let messages = chat.messages.iter().map(Message::to_model_message).collect();
        let mut request = ChatRequest::new(chosen.model.model.clone(), system_prompt, messages, context);
        request.tools = tools;
        request.max_tool_calls = mcp_settings.max_tool_calls();
        request.context_tokens = chosen.context_tokens;
        request.input = chosen.input.clone();
        request.files = HistoryFiles {
            app_data: self.store().paths().app_data.clone(),
            indexer: Some(self.inner.indexer.clone()),
        };
        request.web_search = chosen.web_search;
        request.settings = chosen.model.settings.clone();

        let defaults = read_default_models(&settings);
        let reply = Reply {
            backend: self.clone(),
            want: ChatExtrasWant {
                title: is_new && defaults.chat_titles,
                suggestions: defaults.follow_ups,
            },
            chat,
            request,
            model: chosen.model.bare(),
            provider: chosen.provider,
            provider_title: chosen.provider_title,
            model_id: chosen.model_id,
            load: chosen.load,
            reply_id,
            personalization,
            sender,
            cancel: cancel.clone(),
        };
        let task = tokio::spawn(run_reply(reply));
        let mut replies = self.inner.replies.lock();
        replies.retain(|(_, task)| !task.is_finished());
        replies.push((cancel, task));
        drop(replies);
        Ok(stream)
    }

    /// The chat the question goes into: the saved one, or a new one named after the question.
    async fn load_chat(&self, input: &ChatInput, text: &str) -> ApiResult<Chat> {
        let Some(id) = input.session_id.clone() else {
            return Ok(Chat {
                id: roci_core::now_ms().to_string(),
                title: make_draft_title(text),
                meeting_id: input.meeting_id.clone(),
                messages: Vec::new(),
            });
        };
        let saved = self
            .store()
            .write_blocking(move |conn| chats::get_chat(conn, &SessionId(id)))
            .await?;
        Ok(Chat {
            id: saved.id.0,
            title: saved.title,
            meeting_id: saved.meeting_id.map(|m| m.0),
            messages: saved.messages.iter().map(Message::from_row).collect(),
        })
    }

    /// Each attachment as its message part: a file from disk is copied in, kept in Knowledge or the chat's own as it
    /// says; a file already in the app (Knowledge's, for Ask) is used as is.
    async fn save_attachments(&self, attachments: &[ChatAttachment]) -> ApiResult<Vec<Value>> {
        let mut parts = Vec::with_capacity(attachments.len());
        for attachment in attachments {
            let path = if self.has_asset(attachment.path.clone()).await? {
                attachment.path.clone()
            } else {
                let (source, name, media_type) = (
                    attachment.path.clone(),
                    attachment.filename.clone(),
                    attachment.media_type.clone(),
                );
                self.copy_file(source, name, media_type, attachment.keep, attachment.pictures)
                    .await?
            };
            let mut part = json!({
                "type": "file",
                "mediaType": attachment.media_type,
                "filename": attachment.filename,
                "url": path,
            });
            if attachment.send_whole {
                part["providerMetadata"] = json!({ ATTACHMENT_SEND_KEY: { "send": "whole" } });
            }
            parts.push(part);
        }
        Ok(parts)
    }

    /// The @-mentioned meetings (and the chat's own meeting while it is being recorded) as prompt text; empty when
    /// there are none.
    async fn load_mentions(&self, chat: &Chat, input: &ChatInput) -> String {
        let live = &self.inner.meeting_live;
        let mut ids: Vec<String> = input.mentioned_meeting_ids.clone();
        if let Some(own) = &chat.meeting_id
            && live.is_recording(own)
            && !ids.contains(own)
        {
            ids.push(own.clone());
        }
        if ids.is_empty() {
            return String::new();
        }
        let ids = ids.into_iter().map(MeetingId).collect();
        let live = live.clone();
        load_mentioned_meetings(self.store(), ids, move |id, chars| {
            live.get_running_transcript(id, Some(chars))
        })
        .await
        .text
    }

    /// The model the reply runs on: a GGUF file in this process when asked (the CLI), else the chat's own (a chat keeps
    /// the model of its first reply) or the chat model setting. The error is the reply the user is shown instead.
    async fn choose_chat_model(
        &self,
        input: &ChatInput,
        chat: &Chat,
        settings: &SettingValues,
        providers: &[roci_core::models::registry::ModelProvider],
    ) -> ApiResult<ChatModel> {
        let effort = input.reasoning_effort;
        if let Some(path) = &input.model_file {
            let path = PathBuf::from(path);
            let model_id = path.file_stem().map_or_else(
                || path.display().to_string(),
                |stem| stem.to_string_lossy().into_owned(),
            );
            let model =
                roci_ai::providers::llama_local::create_model_from_file(self.inner.models.engine().clone(), path);
            return Ok(ChatModel {
                model: ProviderModel {
                    model: model.into(),
                    settings: CallSettings::default(),
                    schema_in_prompt: false,
                },
                provider: ON_DEVICE_PROVIDER.into(),
                provider_title: get_provider_title(ON_DEVICE_PROVIDER, providers),
                model_id,
                load: LoadWatch::None,
                input: vec![Modality::Text],
                output: vec![Modality::Text],
                takes_tools: true,
                context_tokens: None,
                web_search: false,
            });
        }
        let locked = chat.find_locked_model();
        let Some((resolved, profile)) = self.resolve_reply_model(locked.as_ref(), settings, providers).await? else {
            let message = match locked {
                Some(locked) => format!(
                    "This chat runs on {}, which isn't available now. Start a new chat to use another model.",
                    locked.model
                ),
                None => NO_MODEL_REPLY.into(),
            };
            return Err(ApiError::new("setup_required", message));
        };
        let catalog = self.inner.models_dev.get_catalog();
        let web_tools = if read_tool_choices(settings).web_search {
            get_web_search_tools(&resolved)
        } else {
            None
        };
        // The Mac's own llama-server reports loading the model and reading the prompt, and takes the thinking budget.
        let served = get_provider_type(&resolved.provider) == ProviderType::OnDevice
            && self.store().paths().llama_server.is_some();
        let options = ModelOptions {
            web_search: web_tools.is_some(),
            llama_server: served.then_some(effort),
        };
        let runtimes = self.build_runtimes(&resolved).await?;
        let load = LoadWatch::of(&runtimes, &resolved.model_id);
        let mut model = create_model(&resolved, &options, &runtimes)?;
        let mut settings = model
            .settings
            .clone()
            .merge(&make_chat_settings(&resolved, effort, &catalog));
        if let Some(tools) = web_tools.clone() {
            settings = settings.with_raw_tools(tools);
            if let Some(config) = get_web_search_tool_config(&resolved) {
                settings.params.insert(TOOL_CONFIG_PARAM.into(), config);
            }
        }
        model.settings = settings;
        Ok(ChatModel {
            context_tokens: find_context_tokens(&resolved, &catalog, self.inner.apple_on_device.as_deref(), None),
            model,
            provider: resolved.provider.clone(),
            provider_title: get_provider_title(&resolved.provider, providers),
            model_id: resolved.model_id.clone(),
            load,
            input: profile.input,
            output: profile.output,
            takes_tools: profile.tools,
            web_search: web_tools.is_some(),
        })
    }

    /// The model a chat's next reply runs on, with what it can do: its locked model, else the chat model setting.
    pub(crate) async fn resolve_reply_model(
        &self,
        locked: Option<&ModelRef>,
        settings: &SettingValues,
        providers: &[roci_core::models::registry::ModelProvider],
    ) -> ApiResult<Option<(ResolvedModel, ModelProfile)>> {
        let local = self.inner.models.list_models().await?;
        let Some(resolved) = resolve_chat_model(settings, providers, locked, &local) else {
            return Ok(None);
        };
        self.inner.models_dev.ensure_loaded().await;
        let profile = read_profile(
            &self.inner.models_dev.get_catalog(),
            &resolved.provider,
            &resolved.model,
        );
        Ok(Some((resolved, profile)))
    }

    /// generate_image on the chosen image model.
    pub(crate) fn image_tool(&self) -> GenerateImageTool {
        GenerateImageTool::new(Arc::new(ImageBridge(CloudImageGenerator {
            store: self.store().clone(),
            models_dev: self.inner.models_dev.clone(),
        })))
    }

    /// generate_audio for a chat: the Read Aloud engine and voice chosen in Settings, saved as the chat's file.
    pub(crate) fn audio_tool(&self) -> GenerateAudioTool {
        GenerateAudioTool::new(Arc::new(AudioBridge(self.clone())), self.store().clone())
    }

    /// What the built-in tools read and write through.
    pub(crate) fn tool_data(&self, memory_on: bool) -> ToolData {
        ToolData {
            store: self.store().clone(),
            indexer: self.inner.indexer.clone(),
            live: Some(Arc::new(LiveTail(self.inner.meeting_live.clone()))),
            memory_on,
            app_name: self.inner.app_name.clone(),
        }
    }

    /// The tools the reply may call, as the Tools menu and Memory say, and what the prompt says about them.
    pub(crate) async fn build_chat_tools(
        &self,
        takes_tools: bool,
        web_search: bool,
        settings: &SettingValues,
        memory_on: bool,
        sender: mpsc::Sender<ChatEvent>,
    ) -> ApiResult<(ToolRegistry, ChatToolset, roci_ai::mcp::McpSettings)> {
        let mut toolset = ChatToolset {
            web_search,
            ..ChatToolset::default()
        };
        let mut tools = ToolRegistry::new();
        let mcp_settings = self.inner.mcp.client.load_mcp_settings().await;
        if !takes_tools {
            return Ok((tools, toolset, mcp_settings));
        }
        let choices = read_tool_choices(settings);
        let data = self.tool_data(memory_on);
        if choices.meetings {
            tools = build_builtin_registry(&data)?;
            toolset.meetings = true;
        }
        if choices.image && has_image_model(settings) {
            tools.register_tool(Arc::new(self.image_tool()))?;
            toolset.image = true;
        }
        if choices.audio {
            tools.register_tool(Arc::new(self.audio_tool()))?;
            toolset.audio = true;
        }
        if choices.views {
            tools.register_tool(Arc::new(ShowTool))?;
            toolset.views = true;
        }
        if memory_on {
            tools.register_tool(Arc::new(SuggestMemoryTool::new(data)))?;
            toolset.memory = true;
        }
        // Connected MCP servers' tools join as deferred tools, each call asking the user first (docs/adr/0014).
        let before = tools.list_tool_names().len();
        let approver = Arc::new(ReplyApprover {
            approvals: self.inner.mcp.approvals.clone(),
            sender,
            limit: mcp_settings.approval_timeout(),
        });
        roci_ai::mcp::register_mcp_tools(
            &mut tools,
            &self.inner.mcp.client,
            &mcp_settings,
            &choices.disabled_mcp_tools,
            approver,
            self.store(),
        )
        .await;
        if tools.list_tool_names().len() > before {
            toolset.apps = self.inner.mcp.client.list_connected_servers().await;
        }
        Ok((tools, toolset, mcp_settings))
    }
}

/// Builds the reply's parts as the AI SDK kept them: steps, thinking, text, tool calls with their results, sources.
struct PartsBuilder {
    parts: Vec<Value>,
    /// A tool result ended the step: what comes next starts a new one.
    step_ended: bool,
    /// The MCP server of each of the reply's MCP tools, by tool name, saved on its calls.
    servers: HashMap<String, String>,
}

impl PartsBuilder {
    fn new(tools: &ToolRegistry) -> Self {
        let servers = tools
            .list_tools()
            .iter()
            .filter_map(|tool| Some((tool.name().to_string(), tool.source()?.to_string())))
            .collect();
        Self {
            parts: vec![json!({ "type": "step-start" })],
            step_ended: false,
            servers,
        }
    }

    fn begin(&mut self) {
        if std::mem::take(&mut self.step_ended) {
            self.parts.push(json!({ "type": "step-start" }));
        }
    }

    fn append(&mut self, kind: &str, delta: &str) {
        self.begin();
        if let Some(last) = self.parts.last_mut()
            && last["type"] == kind
            && let Some(text) = last["text"].as_str()
        {
            last["text"] = Value::String(format!("{text}{delta}"));
            return;
        }
        self.parts.push(json!({ "type": kind, "text": delta }));
    }

    /// Adds a call that started; returns it as the chat shows it.
    fn start_tool(&mut self, call_id: &str, tool_name: &str, input: &Value) -> Option<ToolCallPart> {
        self.begin();
        self.parts.push(json!({
            "type": format!("tool-{tool_name}"),
            "toolCallId": call_id,
            "state": "input-available",
            "input": input,
        }));
        let part = self.parts.last_mut()?;
        if let Some(server) = self.servers.get(tool_name) {
            part["server"] = json!(server);
        }
        read_tool(part)
    }

    /// Adds a call's result; returns the call as the chat shows it.
    fn finish_tool(&mut self, call_id: &str, result: &ToolResult) -> Option<ToolCallPart> {
        let output = json!({ "content": result.content, "isError": result.is_error, "meta": result.meta });
        let index = match self.parts.iter().position(|p| p["toolCallId"] == call_id) {
            Some(index) => {
                self.parts[index]["state"] = json!("output-available");
                self.parts[index]["output"] = output;
                index
            }
            None => {
                self.parts.push(json!({
                    "type": format!("tool-{}", result.meta.tool_name),
                    "toolCallId": call_id,
                    "state": "output-available",
                    "input": {},
                    "output": output,
                }));
                self.parts.len() - 1
            }
        };
        self.step_ended = true;
        read_tool(&self.parts[index])
    }

    /// Marks calls that never returned as stopped, so the saved reply never shows one still running.
    fn stop_unfinished_tools(&mut self) {
        for part in &mut self.parts {
            if part["toolCallId"].is_string() && part["state"] == "input-available" {
                part["state"] = json!("output-error");
                part["errorText"] = json!(STOPPED_TOOL_TEXT);
            }
        }
    }

    fn add_sources(&mut self, sources: &[WebSource]) {
        for (n, source) in sources.iter().enumerate() {
            self.parts.push(json!({
                "type": "source-url",
                "sourceId": format!("source-{n}"),
                "url": source.url,
                "title": source.title,
            }));
        }
    }

    /// Whether anything shows: words, thinking or a tool call.
    fn shows_anything(&self) -> bool {
        self.parts.iter().any(|p| p["type"] != "step-start")
    }
}

/// Token usage as the old chat's metadata kept it (camelCase, docs/adr/0015).
fn usage_metadata(usage: &TokenUsage) -> Value {
    let mut map = Map::new();
    let mut put = |key: &str, value: Option<u64>| {
        if let Some(value) = value {
            map.insert(key.into(), json!(value));
        }
    };
    put("inputTokens", usage.input_tokens);
    put("outputTokens", usage.output_tokens);
    put("totalTokens", usage.total_tokens);
    put("cacheReadTokens", usage.cache_read_tokens);
    put("cacheWriteTokens", usage.cache_write_tokens);
    put("reasoningTokens", usage.reasoning_tokens);
    Value::Object(map)
}

/// What a failed reply keeps of its failure: its words, the code the app words it by, and what the user can do.
fn record_failure(metadata: &mut Value, error: &ApiError) {
    metadata["isError"] = json!(true);
    metadata["error"] = json!(error.message);
    metadata["errorCode"] = json!(error.code);
    if let Some(recovery) = &error.recovery {
        metadata["recovery"] = json!(recovery);
    }
}

fn context_metadata(context: &ContextTokens) -> Value {
    json!({ "prompt": context.prompt, "cached": context.cached, "reply": context.reply })
}

/// Runs one reply to its end — finished, failed or stopped — saving it once, then its title and follow-ups.
async fn run_reply(reply: Reply) {
    let Reply {
        backend,
        mut chat,
        request,
        model,
        provider,
        provider_title,
        model_id,
        load,
        reply_id,
        want,
        personalization,
        sender,
        cancel,
    } = reply;
    let question = chat.messages.last().map(Message::read_text).unwrap_or_default();
    let sent_title = chat.title.clone();
    let created_at = roci_core::now_ms();
    let mut parts = PartsBuilder::new(&request.tools);
    let mut events = stream_chat(request);
    let mut metadata = json!({ "createdAt": created_at, "provider": provider, "model": model_id });
    let mut wait = ReplyWait::start(&load, &backend.inner.events);
    let ending = loop {
        let event = tokio::select! {
            event = events.next() => event,
            waited = wait.next() => match waited {
                Waited::Load(load) => {
                    let _ = sender.send(ChatEvent::ModelLoad { load }).await;
                    continue;
                }
                Waited::Silent { seconds } => break Ending::Failed(roci_ai::Error::Silent {
                    provider: provider_title.clone(),
                    seconds,
                }),
            },
            () = cancel.cancelled() => break Ending::Stopped,
        };
        let Some(event) = event else {
            break Ending::Failed(roci_ai::Error::Provider("The reply ended without finishing.".into()));
        };
        wait.hear(&event);
        let sent = match event {
            AgentEvent::Working => continue,
            AgentEvent::ToolCallPreparing { key, tool_name } => ChatEvent::ToolCallPreparing {
                key,
                activity: read_preparing(&tool_name, parts.servers.get(&tool_name).map(String::as_str)),
                tool_name,
            },
            AgentEvent::ToolCallPrepared { key } => ChatEvent::ToolCallPrepared { key },
            AgentEvent::TextDelta(text) => {
                parts.append("text", &text);
                ChatEvent::TextDelta { text }
            }
            AgentEvent::ReasoningDelta(text) => {
                parts.append("reasoning", &text);
                ChatEvent::ReasoningDelta { text }
            }
            AgentEvent::ToolCallStarted {
                call_id,
                tool_name,
                input,
            } => match parts.start_tool(&call_id, &tool_name, &input) {
                Some(call) => ChatEvent::ToolCall { call },
                None => continue,
            },
            AgentEvent::ToolCallFinished { call_id, result } => match parts.finish_tool(&call_id, &result) {
                Some(call) => ChatEvent::ToolCall { call },
                None => continue,
            },
            AgentEvent::SourcesFound(sources) => {
                parts.add_sources(&sources);
                ChatEvent::SourcesFound { sources }
            }
            AgentEvent::Finished {
                text,
                usage,
                context,
                tokens_per_second,
                call_limit_reached,
                length_limit_reached,
            } => {
                break Ending::Finished {
                    text,
                    usage,
                    context,
                    tokens_per_second,
                    call_limit_reached,
                    length_limit_reached,
                };
            }
            AgentEvent::Failed(error) => break Ending::Failed(error),
        };
        // The app stopped reading: the reply goes on and is saved.
        let _ = sender.send(sent).await;
    };
    // The model is done: its stream and its waits (a load follower's connection) go before the save and the extras.
    drop(events);
    drop(wait);

    let store = backend.store().clone();
    let mut failure = None;
    let outcome = match ending {
        Ending::Finished {
            text,
            usage,
            context,
            tokens_per_second,
            call_limit_reached,
            length_limit_reached,
        } => {
            metadata["state"] = json!("complete");
            metadata["usage"] = usage_metadata(&usage);
            if let Some(speed) = tokens_per_second {
                metadata["tokensPerSecond"] = json!(speed);
            }
            if call_limit_reached {
                metadata["callLimitReached"] = json!(true);
            }
            if length_limit_reached {
                metadata["lengthLimitReached"] = json!(true);
            }
            if let Some(context) = &context {
                metadata["context"] = context_metadata(context);
            }
            log_chat_usage(&backend, &chat.id, &provider, &model_id, &usage).await;
            Some((text, usage))
        }
        Ending::Stopped => {
            metadata["state"] = json!("complete");
            parts.stop_unfinished_tools();
            if !parts.shows_anything() {
                parts.parts.push(json!({ "type": "text", "text": STOPPED_REPLY }));
            }
            None
        }
        Ending::Failed(error) => {
            tracing::error!("chat reply failed: {error}");
            parts.stop_unfinished_tools();
            metadata["state"] = json!("complete");
            let error = crate::error::describe_reply_failure(&error);
            record_failure(&mut metadata, &error);
            failure = Some(error);
            None
        }
    };
    // How long the reply ran, from asking the model to its end, whatever the ending.
    metadata["durationMs"] = json!(roci_core::now_ms().saturating_sub(created_at));
    let saved = Message {
        id: reply_id.clone(),
        role: "model".into(),
        parts: parts.parts,
        metadata,
        created_at,
    };
    let message = saved.to_view();
    chat.messages.push(saved);
    // Every ending is sent once the reply is saved, with the reply as the chat will reload it.
    if let Err(error) = sessions::save_chat(&store, chat.to_input()).await {
        tracing::error!("chat reply not saved: {error}");
        let error = failure.unwrap_or_else(|| error.into());
        let _ = sender.send(ChatEvent::Failed { error, message: None }).await;
        return;
    }
    if let Some(error) = failure {
        let _ = sender
            .send(ChatEvent::Failed {
                error,
                message: Some(message),
            })
            .await;
        return;
    }
    let Some((answer, _)) = outcome else {
        let _ = sender.send(ChatEvent::Stopped { message }).await;
        return;
    };
    backend.inner.notifications.post_notice(&crate::notices::make_notice(
        roci_core::settings::notification_prefs::NotificationKind::ChatReplies,
        format!("chat-reply:{}", chat.id),
        if chat.title.trim().is_empty() {
            "Chat reply".into()
        } else {
            chat.title.clone()
        },
        make_excerpt(&answer, NOTICE_CHARS),
        Some(format!("chat:{}", chat.id)),
    ));
    let _ = sender.send(ChatEvent::Finished { message }).await;
    if cancel.is_cancelled() {
        return;
    }
    let extras = tokio::select! {
        extras = ask_chat_extras(&model, want, Some(&personalization), &question, &answer) => extras,
        () = cancel.cancelled() => return,
    };
    if let Some(usage) = &extras.usage {
        log_chat_usage(&backend, &chat.id, &provider, &model_id, usage).await;
    }
    let saved = apply_extras(
        &store,
        &chat.id,
        &reply_id,
        &sent_title,
        extras.title,
        extras.suggestions,
    )
    .await;
    // The follow-ups reach the reply they belong to on its own stream, whenever they come.
    if let Some(suggestions) = saved {
        let _ = sender
            .send(ChatEvent::Suggestions {
                message_id: reply_id,
                suggestions,
            })
            .await;
    }
}

enum Ending {
    Finished {
        text: String,
        usage: TokenUsage,
        context: Option<ContextTokens>,
        tokens_per_second: Option<f64>,
        call_limit_reached: bool,
        length_limit_reached: bool,
    },
    Stopped,
    Failed(roci_ai::Error),
}

/// A chat call's usage row, priced from models.dev.
async fn log_chat_usage(backend: &Backend, session_id: &str, provider: &str, model: &str, usage: &TokenUsage) {
    log_usage(
        backend.store(),
        &backend.inner.models_dev,
        UsageCall {
            category: CHAT_USAGE.into(),
            session_id: Some(session_id.to_string()),
            provider: Some(provider.to_string()),
            model: Some(model.to_string()),
            usage: Some(usage.to_core()),
            reasoning_tokens: usage.reasoning_tokens.map(|n| i64::try_from(n).unwrap_or(i64::MAX)),
            audio_seconds: None,
        },
    )
    .await;
}

/// A finished reply's title and follow-ups: the title only while the chat still has the title it had when its question
/// was sent (a rename meanwhile wins); follow-ups only while the reply is still the chat's last message.
async fn apply_extras(
    store: &roci_core::store::Store,
    session_id: &str,
    reply_id: &str,
    sent_title: &str,
    title: Option<String>,
    suggestions: Vec<String>,
) -> Option<Vec<String>> {
    let id = SessionId(session_id.to_string());
    let read = id.clone();
    let Ok(saved) = store.write_blocking(move |conn| chats::get_chat(conn, &read)).await else {
        return None;
    };
    if let Some(title) = title.filter(|_| saved.title == sent_title) {
        let rename = id.clone();
        if let Err(error) = store
            .write_blocking(move |conn| chats::rename_chat(conn, &rename, &title))
            .await
        {
            tracing::error!("chat title not saved: {error}");
        } else {
            store.events().send_event(roci_core::events::Event::ChatSaved {
                session_id: session_id.to_string(),
            });
        }
    }
    if suggestions.is_empty() || saved.messages.last().map(|m| m.id.as_str()) != Some(reply_id) {
        return None;
    }
    let Ok(saved) = store.write_blocking(move |conn| chats::get_chat(conn, &id)).await else {
        return None;
    };
    let mut chat = Chat {
        id: saved.id.0,
        title: saved.title,
        meeting_id: saved.meeting_id.map(|m| m.0),
        messages: saved.messages.iter().map(Message::from_row).collect(),
    };
    if let Some(last) = chat.messages.last_mut() {
        last.metadata["suggestions"] = json!(suggestions);
    }
    if let Err(error) = sessions::save_chat(store, chat.to_input()).await {
        tracing::error!("follow-ups not saved: {error}");
        return None;
    }
    Some(suggestions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_parts::MessagePart;
    use rig_agent::test_utils::{MockCompletionModel, MockStreamEvent};

    /// Asks "Hi?" of a mock model that streams `events`, and reads the reply to its end.
    async fn ask_mock(backend: &Backend, events: Vec<MockStreamEvent>) -> (ChatStream, Vec<ChatEvent>) {
        let mock = MockCompletionModel::from_stream_turns([events]);
        // No title or follow-ups call: the mock answers one reply.
        backend.set_setting("chatTitles".into(), "false".into()).await.unwrap();
        backend.set_setting("followUps".into(), "false".into()).await.unwrap();
        let chosen = ChatModel {
            model: ProviderModel {
                model: mock.into(),
                settings: CallSettings::default(),
                schema_in_prompt: false,
            },
            provider: "openai".into(),
            provider_title: "OpenAI".into(),
            model_id: "mock".into(),
            load: LoadWatch::None,
            input: vec![Modality::Text],
            output: vec![Modality::Text],
            takes_tools: false,
            context_tokens: None,
            web_search: false,
        };
        let input = ChatInput {
            text: "Hi?".into(),
            ..ChatInput::default()
        };
        let mut stream = backend.stream_chat_on(input, chosen).await.unwrap();
        let mut events = Vec::new();
        while let Some(event) = stream.next_event().await {
            events.push(event);
        }
        (stream, events)
    }

    #[tokio::test]
    async fn a_mock_model_streams_text_then_finishes_and_the_reply_is_saved() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        let (stream, events) = ask_mock(
            &backend,
            vec![
                MockStreamEvent::text("Hello "),
                MockStreamEvent::text("there."),
                MockStreamEvent::final_response_with_total_tokens(5),
            ],
        )
        .await;
        let deltas: Vec<&str> = events
            .iter()
            .filter_map(|e| match e {
                ChatEvent::TextDelta { text } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(deltas, vec!["Hello ", "there."], "{events:?}");
        let Some(ChatEvent::Finished { message, .. }) = events.last() else {
            panic!("{events:?}")
        };
        assert_eq!(message.text, "Hello there.");
        // The reply as it ended is the reply as the chat reloads it, under the id the stream gave from the start.
        let saved = backend.get_chat_messages(stream.session_id(), None, 10).await.unwrap();
        assert_eq!(saved.messages.len(), 2);
        assert_eq!(saved.messages[0].id, stream.question_id());
        assert_eq!(saved.messages[1], *message);
        assert_eq!(message.id, stream.reply_id());
    }

    /// A failed reply keeps what it did before it failed, and ends with the reply as saved.
    #[tokio::test]
    async fn a_failed_reply_keeps_its_work_and_ends_saved() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        let (stream, events) = ask_mock(
            &backend,
            vec![
                MockStreamEvent::reasoning("Looking it up"),
                MockStreamEvent::text("Half an "),
                MockStreamEvent::error("the provider went away"),
            ],
        )
        .await;
        let Some(ChatEvent::Failed {
            message: Some(message), ..
        }) = events.last()
        else {
            panic!("{events:?}")
        };
        assert!(message.error.is_some(), "{message:?}");
        assert!(
            message.parts.iter().any(|p| matches!(p, MessagePart::Reasoning { .. })),
            "{message:?}"
        );
        let saved = backend.get_chat_messages(stream.session_id(), None, 10).await.unwrap();
        assert_eq!(saved.messages[1], *message);
    }

    /// A file already in Knowledge is that copy in the chat, kept or not this time: no second copy, nothing read twice.
    #[tokio::test]
    async fn a_file_already_in_knowledge_is_used_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        let source = dir.path().join("paper.md");
        std::fs::write(&source, "# Attention").unwrap();
        let source = source.display().to_string();
        let kept = backend
            .add_to_knowledge(source.clone(), "paper.md".into(), "text/markdown".into(), false)
            .await
            .unwrap();
        assert_eq!(
            backend.find_kept_file(source.clone()).await.unwrap(),
            Some(kept.clone())
        );
        let input = ChatInput {
            text: "Summarize it".into(),
            attachments: vec![ChatAttachment {
                path: source,
                media_type: "text/markdown".into(),
                filename: "paper.md".into(),
                ..ChatAttachment::default()
            }],
            ..ChatInput::default()
        };
        let posted = backend.post_question(&input).await.unwrap();
        let file = posted
            .chat
            .messages
            .last()
            .unwrap()
            .parts
            .iter()
            .find(|p| p["type"] == "file")
            .unwrap()
            .clone();
        assert_eq!(file["url"], json!(kept));
    }

    #[tokio::test]
    async fn a_question_keeps_its_attachments_and_mentioned_meeting_ids() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        let source = dir.path().join("notes.md");
        std::fs::write(&source, "# Notes").unwrap();
        let input = ChatInput {
            text: "Summarize these".into(),
            mentioned_meeting_ids: vec!["m1".into()],
            attachments: vec![ChatAttachment {
                path: source.display().to_string(),
                media_type: "text/markdown".into(),
                filename: "notes.md".into(),
                send_whole: true,
                ..ChatAttachment::default()
            }],
            ..ChatInput::default()
        };
        let posted = backend.post_question(&input).await.unwrap();
        let question = posted.chat.messages.last().unwrap();
        let file = question.parts.iter().find(|p| p["type"] == "file").unwrap();
        let url = file["url"].as_str().unwrap();
        assert!(url.starts_with("assets/") && url.ends_with(".md"), "{url}");
        assert_eq!(
            std::fs::read_to_string(dir.path().join("app").join(url)).unwrap(),
            "# Notes"
        );
        assert_eq!(file["providerMetadata"][ATTACHMENT_SEND_KEY]["send"], "whole");
        assert!(backend.has_asset(url.into()).await.unwrap());
        let mentions = question.parts.iter().find(|p| p["type"] == "data-meetings").unwrap();
        assert_eq!(mentions["data"]["ids"], json!(["m1"]));
    }
}
