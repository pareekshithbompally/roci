//! Chat: one reply streamed as `ChatEvent`s, run by ai's agent loop, and saved the way the old chat saved it.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use futures::StreamExt;
use jiff::tz::TimeZone;
use parking_lot::Mutex;
use roci_ai::agent::r#loop::{
    ATTACHMENT_SEND_KEY, ChatMessage, ChatRequest, HistoryFiles, read_message_text, stream_chat,
};
use roci_ai::agent::{AgentEvent, ContextTokens, TokenUsage, WebSource};
use roci_ai::mcp::pasted::hold_back_keys;
use roci_ai::mcp::{McpSettings, register_granted_tools};
use roci_ai::prompts::attached::{REFERENCES_PART, Reference};
use roci_ai::prompts::chat_ending::ChatEnding;
use roci_ai::prompts::personalization::MemoryLine;
use roci_ai::prompts::routines::read_headline;
use roci_ai::prompts::{
    ChatModalities, ChatPromptOptions, ChatToolset, format_chat_time_context, make_chat_system_prompt,
};
use roci_ai::providers::{
    CallSettings, CloudImageGenerator, ImageGenerator as _, ImageRequest, ModelLoad, ModelOptions, ProviderModel,
    ProviderType, ReasoningEffort, TOOL_CONFIG_PARAM, create_model, get_provider_type, get_web_search_tool_config,
    get_web_search_tools, make_chat_settings, resolve_chat_model,
};
use roci_ai::tools::apple_calendar::AppleCalendarTool;
use roci_ai::tools::apple_notes::{APPLE_NOTES_TOOL, AppleNotesTool, is_note_write};
use roci_ai::tools::artifact::ArtifactTool;
use roci_ai::tools::audio::{AUDIO_TOOL, AudioGenerator, AudioTool, RenderedSpeech};
use roci_ai::tools::chart::ChartTool;
use roci_ai::tools::held::HeldTool;
use roci_ai::tools::image::{DrawnImage, ImageGenerator, ImageTool};
use roci_ai::tools::memory::{MemoryTool, list_memory_lines};
use roci_ai::tools::people::PeopleTool;
use roci_ai::tools::routine::RoutineTool;
use roci_ai::tools::settings::SettingsTool;
use roci_ai::tools::skill::SkillTool;
use roci_ai::tools::todo::TodoTool;
use roci_ai::tools::{
    AgentTool, Approval, ToolContext, ToolData, ToolRegistry, ToolResult, ToolResultMeta, build_lookup_registry,
};
use roci_core::knowledge::get_self_profile;
use roci_core::meetings::MeetingId;
use roci_core::memories::get_memory_graph;
use roci_core::models::registry::SettingValues;
use roci_core::models::registry::images::has_image_model;
use roci_core::models::registry::keys::ModelRef;
use roci_core::models::registry::profile::{ModelProfile, read_profile};
use roci_core::models::registry::sources::get_provider_title;
use roci_core::models::registry::sources::{ON_DEVICE_PROVIDER, ResolvedModel, is_local_provider};
use roci_core::models::registry::spine::Modality;
use roci_core::models::usage::{UsageCall, log_usage};
use roci_core::routines::runs::find_chat_run;
use roci_core::routines::{RunId, ToolGrants};
use roci_core::search::strip_passage_links;
use roci_core::sessions::chats::{self, ChatMessageInput, ChatsUpsertInput, RUN_TASK_KEY};
use roci_core::sessions::items::count_items;
use roci_core::sessions::{self, SessionId};
use roci_core::settings::default_models::read_default_models;
use roci_core::settings::personalization::read_personalization;
use roci_core::transcription::pipeline::CancelToken;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use tokio::sync::mpsc;

use crate::chat_attachments::MAX_ATTACHMENTS;
use crate::chat_parts::{
    ChatMessageView, ReplySource, STOPPED_TOOL_TEXT, ToolCallPart, find_passage, read_message, read_tool, split_data,
};
use crate::chat_tools::{ToolPick, WEB_SEARCH_TOOL, choose_tools, read_tool_choices};
use crate::chat_wait::{LoadWatch, ReplyWait, Waited};
use crate::excerpt::{NOTICE_CHARS, make_excerpt};
use crate::mcp::{LiveTail, ReplyApprover};
use crate::personalization::make_prompt_personalization;
use crate::proposals::ReplyApproval;
use crate::references::{SentReference, list_named_tools, place_references};
use crate::reply_feed::{ReplyDoor, ReplyFeed};
use crate::routines::RoutineBridge;
use crate::settings_catalog::SettingsCatalog;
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
    /// What the question names with "@", and what Ask put beside it.
    #[serde(default)]
    pub references: Vec<SentReference>,
    /// A new chat's thinking level (a chat keeps the one it started with).
    #[serde(default)]
    pub reasoning_effort: ReasoningEffort,
    /// Runs the reply on the GGUF chat model at this path, in this process, instead of the chosen model (the CLI).
    pub model_file: Option<String>,
    /// Files sent with the question: documents kept in Knowledge, images the chat's own.
    #[serde(default)]
    pub attachments: Vec<ChatAttachment>,
    /// A turn of a voice conversation: its reply is written to be heard.
    #[serde(skip)]
    pub voice: Option<SpokenTurn>,
}

/// What a question asked aloud says about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpokenTurn {
    pub conversation_id: String,
    /// It goes on from the chat's last question, not heard answered yet, and takes its place.
    pub goes_on: bool,
}

/// The message metadata naming the voice conversation it was said in.
const VOICE_KEY: &str = "voice";

impl ChatInput {
    /// The voice conversation it is a turn of.
    fn name_conversation(&self) -> Option<String> {
        self.voice.as_ref().map(|turn| turn.conversation_id.clone())
    }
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
    /// An MCP tool asks to run: answer with `Backend::answer_mcp_approval`; unanswered, it is denied after the limit.
    ApprovalNeeded {
        request: roci_ai::mcp::McpApprovalRequest,
    },
    /// The approval `call_id` is no longer waiting (its time ran out, or the reply stopped): take it away.
    ApprovalWithdrawn {
        call_id: String,
    },
    /// The reply finished and is saved: `message` is the reply as the chat will reload it.
    Finished {
        message: ChatMessageView,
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
    /// What it had written when it was joined; empty for the one who asked.
    written: Vec<ChatEvent>,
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

    /// Takes what it had written when it was joined, which comes before its next event.
    pub fn take_written(&mut self) -> Vec<ChatEvent> {
        std::mem::take(&mut self.written)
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

    /// Its words, said again: everything else it carries stays.
    fn set_text(&mut self, text: &str) {
        self.parts.retain(|part| part["type"] != "text");
        self.parts.push(json!({ "type": "text", "text": text }));
    }

    /// Cuts its words to the first `heard` characters, as they were written.
    fn keep_heard(&mut self, heard: usize) {
        let mut left = heard;
        self.parts.retain_mut(|part| {
            let Some(text) = part["text"].as_str().filter(|_| part["type"] == "text") else {
                return true;
            };
            let kept: String = text.chars().take(left).collect();
            left = left.saturating_sub(text.chars().count());
            let is_kept = !kept.trim().is_empty();
            part["text"] = json!(kept.trim_end());
            is_kept
        });
        if !self.parts.iter().any(|part| part["type"] == "text") {
            self.parts.push(json!({ "type": "text", "text": STOPPED_REPLY }));
        }
    }

    /// Its words, as search and the list of chats keep them.
    fn read_text(&self) -> String {
        strip_passage_links(&read_message_text(&self.to_model_message()))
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
            data: Some(self.to_data()),
            created_at: self.created_at,
        }
    }

    /// The parts and metadata as its row keeps them.
    fn to_data(&self) -> String {
        json!({ "parts": self.parts, "metadata": self.metadata }).to_string()
    }
}

/// A chat as this reply works on it.
#[derive(Debug, Clone)]
struct Chat {
    id: String,
    title: String,
    meeting_id: Option<String>,
    /// The model it runs on (`Backend::get_chat`).
    model: Option<ModelRef>,
    messages: Vec<Message>,
    /// The routine's run a new chat is made for.
    run_id: Option<RunId>,
}

impl Chat {
    /// The tools and apps its last question names.
    fn list_named_tools(&self) -> Vec<Reference> {
        let asked = self.messages.iter().rfind(|message| message.role == "user");
        asked
            .map(|question| list_named_tools(&question.parts))
            .unwrap_or_default()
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
            run_id: self.run_id.clone(),
            asset_paths: self.list_asset_paths(),
        }
    }
}

/// A new chat's title: the question's start.
fn make_draft_title(text: &str) -> String {
    text.trim().chars().take(DRAFT_TITLE_MAX_CHARS).collect()
}

/// What the reply's model is sent before the conversation: the system prompt, and the tools it speaks of.
struct ReplyPrompt {
    system_prompt: String,
    tools: ToolRegistry,
    mcp_settings: McpSettings,
}

/// What the system prompt and the tools need to know about the reply's model.
struct PromptModel {
    modalities: ChatModalities,
    takes_tools: bool,
    web_search: bool,
    ending: ChatEnding,
    /// The reply is heard, not read.
    is_spoken: bool,
}

impl Backend {
    /// The one place a chat's system prompt is built, for the reply and for Full System Prompt.
    async fn build_reply_prompt(
        &self,
        settings: &SettingValues,
        model: PromptModel,
        run: Option<&RunReply>,
        result_of: Option<&str>,
        named: &[Reference],
        feed: ReplyFeed,
    ) -> ApiResult<ReplyPrompt> {
        let saved = read_personalization(settings);
        let memory_on = saved.memory.enabled;
        let memories = if memory_on {
            let graph = self.store().read_blocking(get_memory_graph).await?;
            let lines = list_memory_lines(&graph).into_iter();
            Some(lines.map(|(id, text)| MemoryLine { id, text }).collect())
        } else {
            None
        };
        let (tools, toolset, mcp_settings) = self
            .build_chat_tools(
                model.takes_tools,
                model.web_search,
                settings,
                memory_on,
                ToolPick {
                    granted: run.map(|run| &run.tools),
                    named,
                    is_spoken: model.is_spoken,
                },
                feed,
            )
            .await?;
        let meetings = self.store().read_blocking(count_items).await?.meetings;
        let profile = self.store().read_blocking(get_self_profile).await?;
        let skills = self.list_skill_lines().await?;
        let system_prompt = make_chat_system_prompt(&ChatPromptOptions {
            tools: &toolset,
            modalities: &model.modalities,
            has_meetings: meetings > 0,
            time_context: &format_chat_time_context(&TimeZone::system()),
            skills: &skills,
            personalization: Some(&make_prompt_personalization(&saved, profile, memories)),
            app_name: &self.inner.app_name,
            ending: model.ending,
            is_run: run.is_some(),
            is_spoken: model.is_spoken,
            result_of,
        });
        Ok(ReplyPrompt {
            system_prompt,
            tools,
            mcp_settings,
        })
    }

    /// The routine whose result chat `id` is; None for the user's own chats.
    async fn find_result_routine(&self, id: &str) -> ApiResult<Option<String>> {
        let id = SessionId(id.to_owned());
        let run = self.store().read_blocking(move |conn| find_chat_run(conn, &id)).await?;
        Ok(run.map(|run| run.routine_name))
    }

    /// Personalization › Full System Prompt: what a new chat's model is sent (a text model's while none is chosen).
    pub async fn get_system_prompt_preview(&self) -> ApiResult<String> {
        let next = self.read_next_reply(None).await?;
        let model = match &next.model {
            Some((resolved, profile)) => PromptModel {
                modalities: ChatModalities {
                    input: profile.input.clone(),
                    output: profile.output.clone(),
                },
                takes_tools: profile.tools,
                web_search: read_tool_choices(&next.settings).web_search && get_web_search_tools(resolved).is_some(),
                ending: read_chat_ending(&next.settings, &resolved.provider),
                is_spoken: false,
            },
            None => PromptModel {
                modalities: ChatModalities {
                    input: vec![Modality::Text],
                    output: vec![Modality::Text],
                },
                takes_tools: true,
                web_search: false,
                ending: read_chat_ending(&next.settings, ""),
                is_spoken: false,
            },
        };
        // Nothing runs here, so nothing reads the tools' approvals.
        let unread = ReplyFeed::new(mpsc::channel(1).0);
        Ok(self
            .build_reply_prompt(&next.settings, model, None, None, &[], unread)
            .await?
            .system_prompt)
    }
}

/// What `provider`'s replies end with: what Settings › Default Models has on. The same on every turn, so the prompt stays cached.
fn read_chat_ending(settings: &SettingValues, provider: &str) -> ChatEnding {
    // The on-device models (2 to 4B) write the block where the answer belongs, so they are asked for the answer alone.
    if get_provider_type(provider) == ProviderType::OnDevice {
        return ChatEnding::default();
    }
    let defaults = read_default_models(settings);
    ChatEnding {
        title: defaults.chat_titles,
        suggestions: defaults.follow_ups,
    }
}

pub(crate) fn is_memory_on(settings: &SettingValues) -> bool {
    read_personalization(settings).memory.enabled
}

/// roci_image's generator: the chosen image model, through the providers.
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

/// roci_audio's generator: the Read Aloud engine and voice, rendered without playing.
struct AudioBridge(Backend);

impl AudioGenerator for AudioBridge {
    fn generate_audio<'a>(&'a self, text: &'a str) -> futures::future::BoxFuture<'a, roci_ai::Result<RenderedSpeech>> {
        Box::pin(async move {
            self.0
                .render_read_aloud(text)
                .await
                .map_err(|error| roci_ai::Error::Tool {
                    tool: AUDIO_TOOL.into(),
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

/// A routine's run, for the one reply that carries it out.
#[derive(Clone)]
pub(crate) struct RunReply {
    pub(crate) id: RunId,
    /// The routine's name, its chat's title.
    pub(crate) name: String,
    pub(crate) model: Option<ModelRef>,
    pub(crate) tools: ToolGrants,
    pub(crate) max_tool_calls: usize,
    /// Why it can't start: it fails with this, before any model is asked.
    pub(crate) refusal: Option<ApiError>,
    /// Today's runs reached the daily limit: only a model on this Mac may go on.
    pub(crate) is_over_cost: bool,
    /// Where the reply leaves its headline; empty: nothing to report.
    pub(crate) headline: Arc<OnceLock<String>>,
}

impl RunReply {
    /// The model it runs on, or why it can't run.
    fn check_model(&self, chosen: ChatModel) -> ApiResult<ChatModel> {
        if self.is_over_cost && !is_local_provider(&chosen.provider) {
            return Err(ApiError::new("daily_limit", "Today's runs reached the daily limit."));
        }
        if !self.tools.is_empty() && !chosen.takes_tools {
            return Err(ApiError::new("no_tools", "This model can't use tools."));
        }
        if self.tools.contains_key(WEB_SEARCH_TOOL) && !chosen.web_search {
            return Err(ApiError::new("no_web_search", "This model can't search the web."));
        }
        Ok(chosen)
    }
}

/// The question, saved in its chat, and what the reply needs from that step.
struct PostedQuestion {
    chat: Chat,
    settings: SettingValues,
    providers: Vec<roci_core::models::registry::ModelProvider>,
    is_new: bool,
    question_id: String,
    reply_id: String,
    run: Option<RunReply>,
    /// The voice conversation it was asked in.
    voice: Option<String>,
}

/// A reply under way, or just ended.
pub(crate) struct RunningReply {
    id: String,
    chat_id: String,
    question_id: String,
    asked: Asked,
    door: ReplyDoor,
    /// Emptied once the reply is saved: the saved message has them from there.
    parts: Arc<Mutex<PartsBuilder>>,
    pub(crate) cancel: CancelToken,
    pub(crate) task: tokio::task::JoinHandle<()>,
}

/// Where a reply's question came from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// Typed in the chat: other windows and devices join its reply.
    InChat,
    /// Said in a conversation: its reply is shown as it is heard, where it is heard.
    Aloud,
    /// By a routine: nobody streams its reply, so its steps are read from `RunningReply`.
    ByRoutine,
}

/// What the reply's task works with.
struct Reply {
    backend: Backend,
    chat: Chat,
    parts: Arc<Mutex<PartsBuilder>>,
    request: ChatRequest,
    provider: String,
    provider_title: String,
    model_id: String,
    load: LoadWatch,
    reply_id: String,
    /// The chat starts with this question: the reply names it.
    is_new: bool,
    run: Option<RunReply>,
    voice: Option<String>,
    feed: ReplyFeed,
    cancel: CancelToken,
}

impl Backend {
    /// Sends a question and streams its reply.
    pub async fn stream_chat(&self, input: ChatInput) -> ApiResult<ChatStream> {
        let question = match (&input.voice, &input.session_id) {
            (Some(turn), Some(chat)) if turn.goes_on => self.repost_question(chat.clone(), &input).await?,
            _ => self.post_question(&input, None).await?,
        };
        let chosen = self
            .choose_chat_model(&input, &question.chat, &question.settings, &question.providers, None)
            .await;
        self.start_reply(question, chosen).await
    }

    /// Carries out a routine's run: a new chat asks `input`; a run tried again answers the question its chat has.
    pub(crate) async fn stream_run(&self, input: ChatInput, run: RunReply) -> ApiResult<ChatStream> {
        let mut question = match input.session_id.clone() {
            Some(chat) => self.repost_question(chat, &ChatInput::default()).await?,
            None => self.post_question(&input, Some(&run)).await?,
        };
        question.chat.model = run.model.clone();
        let chosen = match run.refusal.clone() {
            Some(refusal) => Err(refusal),
            None => self
                .choose_chat_model(
                    &input,
                    &question.chat,
                    &question.settings,
                    &question.providers,
                    Some(&run.tools),
                )
                .await
                .and_then(|chosen| run.check_model(chosen)),
        };
        question.run = Some(run);
        self.start_reply(question, chosen).await
    }

    /// Answers the chat's last question again, in place: the reply after it (failed or stopped) goes, the question stays.
    pub async fn retry_reply(&self, session_id: String, reasoning_effort: ReasoningEffort) -> ApiResult<ChatStream> {
        let input = ChatInput {
            reasoning_effort,
            ..ChatInput::default()
        };
        let question = self.repost_question(session_id, &input).await?;
        let chosen = self
            .choose_chat_model(&input, &question.chat, &question.settings, &question.providers, None)
            .await;
        self.start_reply(question, chosen).await
    }

    /// The chat cut back to its last question, saved; the question reads `input`'s text, when it has any.
    async fn repost_question(&self, session_id: String, input: &ChatInput) -> ApiResult<PostedQuestion> {
        let (settings, providers) = self.read_settings_and_providers().await?;
        let writing = self.inner.chat_writes.lock().await;
        let mut chat = self.load_saved_chat(session_id).await?;
        let Some(asked) = chat.messages.iter().rposition(|message| message.role == "user") else {
            return Err(ApiError::new(
                "invalid_input",
                "the chat has no question to answer again",
            ));
        };
        chat.messages.truncate(asked + 1);
        let text = input.text.trim();
        let is_new = asked == 0 && !text.is_empty();
        if is_new {
            chat.title = make_draft_title(text);
        }
        if !text.is_empty() {
            chat.messages[asked].set_text(text);
        }
        let question_id = chat.messages[asked].id.clone();
        sessions::save_chat(self.store(), chat.to_input()).await?;
        drop(writing);
        Ok(PostedQuestion {
            chat,
            settings,
            providers,
            is_new,
            question_id,
            reply_id: roci_core::now_ms().to_string(),
            run: None,
            voice: input.name_conversation(),
        })
    }

    /// `stream_chat` on a model the caller gives (a test's mock).
    #[cfg(test)]
    async fn stream_chat_on(&self, input: ChatInput, chosen: ChatModel) -> ApiResult<ChatStream> {
        let question = self.post_question(&input, None).await?;
        self.start_reply(question, Ok(chosen)).await
    }

    /// The question in its chat (a new one for none, the run's when it is asked for one), saved.
    async fn post_question(&self, input: &ChatInput, run: Option<&RunReply>) -> ApiResult<PostedQuestion> {
        // Keys in a pasted MCP configuration stop here: neither the saved chat nor the model gets them.
        let (text, keys) = hold_back_keys(input.text.trim());
        if text.is_empty() {
            return Err(ApiError::new("invalid_input", "a question needs text"));
        }
        let references = place_references(&input.references, &input.text, &text)?;
        let mut attachments = input.attachments.clone();
        attachments.extend(self.list_reference_files(&references).await?);
        if attachments.len() > MAX_ATTACHMENTS {
            return Err(ApiError::new(
                "invalid_input",
                format!("A message takes at most {MAX_ATTACHMENTS} files"),
            ));
        }
        let (settings, providers) = self.read_settings_and_providers().await?;
        let writing = self.inner.chat_writes.lock().await;
        let mut chat = self.load_chat(input, &text).await?;
        if let Some(run) = run {
            chat.title.clone_from(&run.name);
            chat.run_id = Some(run.id.clone());
        }
        let now = roci_core::now_ms();
        let mut question = Message {
            id: now.to_string(),
            role: "user".into(),
            parts: vec![
                json!({ "type": "data-sentAt", "data": { "at": now } }),
                json!({ "type": "text", "text": text }),
            ],
            metadata: match run {
                Some(_) => json!({ "createdAt": now, RUN_TASK_KEY: true }),
                None => json!({ "createdAt": now }),
            },
            created_at: now,
        };
        if let Some(conversation) = input.name_conversation() {
            question.metadata[VOICE_KEY] = json!(conversation);
        }
        question.parts.extend(self.save_attachments(&attachments).await?);
        let own_meeting = chat.meeting_id.clone().map(MeetingId);
        let context = self
            .read_reference_context(&text, &references, input.session_id.as_deref(), own_meeting.as_ref())
            .await?;
        if !context.is_empty() || !references.is_empty() {
            question.parts.push(json!({
                "type": REFERENCES_PART,
                "data": { "context": context, "references": references },
            }));
        }
        let question_id = question.id.clone();
        chat.messages.push(question);
        self.inner.pasted_keys.hold(&chat.id, keys);
        sessions::save_chat(self.store(), chat.to_input()).await?;
        drop(writing);
        Ok(PostedQuestion {
            chat,
            settings,
            providers,
            is_new: input.session_id.is_none(),
            question_id,
            reply_id: (now + 1).to_string(),
            run: None,
            voice: input.name_conversation(),
        })
    }

    /// Starts the reply on `chosen`.
    async fn start_reply(&self, posted: PostedQuestion, chosen: ApiResult<ChatModel>) -> ApiResult<ChatStream> {
        let PostedQuestion {
            chat,
            settings,
            is_new,
            question_id,
            reply_id,
            run,
            voice,
            ..
        } = posted;
        let (asker, receiver) = mpsc::channel(CHANNEL_CAPACITY);
        let feed = ReplyFeed::new(asker);
        let cancel = CancelToken::new();
        let stream = ChatStream {
            session_id: chat.id.clone(),
            question_id: question_id.clone(),
            reply_id: reply_id.clone(),
            written: Vec::new(),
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
                self.save_reply(&chat.id, notice).await?;
                feed.answer(ChatEvent::Failed {
                    error: problem,
                    message,
                })
                .await;
                return Ok(stream);
            }
        };

        let request = self
            .build_reply_request(&chat, &settings, &chosen, run.as_ref(), voice.is_some(), feed.clone())
            .await?;
        let parts = Arc::new(Mutex::new(PartsBuilder::new(&request.tools)));
        let chat_id = chat.id.clone();
        let asked = match (&run, &voice) {
            (Some(_), _) => Asked::ByRoutine,
            (None, Some(_)) => Asked::Aloud,
            (None, None) => Asked::InChat,
        };
        let door = feed.open_door();
        let reply = Reply {
            backend: self.clone(),
            is_new,
            run,
            voice,
            chat,
            parts: parts.clone(),
            request,
            provider: chosen.provider,
            provider_title: chosen.provider_title,
            model_id: chosen.model_id,
            load: chosen.load,
            reply_id: reply_id.clone(),
            feed,
            cancel: cancel.clone(),
        };
        let task = tokio::spawn(run_reply(reply));
        let mut replies = self.inner.replies.lock();
        replies.retain(|reply| !reply.task.is_finished());
        replies.push(RunningReply {
            id: reply_id,
            chat_id: chat_id.clone(),
            question_id,
            asked,
            door,
            parts,
            cancel,
            task,
        });
        drop(replies);
        if asked == Asked::InChat {
            let started = roci_core::events::Event::ReplyStarted { session_id: chat_id };
            self.store().events().send_event(started);
        }
        Ok(stream)
    }

    /// The reply being written in chat `session_id`, from here on, with what it has so far; None when there is none.
    pub fn join_reply(&self, session_id: &str) -> Option<ChatStream> {
        let replies = self.inner.replies.lock();
        let is_it = |reply: &&RunningReply| reply.chat_id == session_id && reply.asked == Asked::InChat;
        let reply = replies.iter().rev().find(is_it)?;
        let parts = reply.parts.lock();
        let (written, receiver) = reply.door.join(&parts.parts)?;
        Some(ChatStream {
            session_id: reply.chat_id.clone(),
            question_id: reply.question_id.clone(),
            reply_id: reply.id.clone(),
            written,
            receiver,
            cancel: reply.cancel.clone(),
        })
    }

    /// Stops the reply being written in chat `session_id`, whoever asked for it.
    pub fn stop_reply(&self, session_id: &str) {
        for reply in self.inner.replies.lock().iter() {
            if reply.chat_id == session_id && reply.asked == Asked::InChat {
                reply.cancel.cancel();
            }
        }
    }

    /// What the reply's model is sent: its prompt, its tools, and the chat so far.
    async fn build_reply_request(
        &self,
        chat: &Chat,
        settings: &SettingValues,
        chosen: &ChatModel,
        run: Option<&RunReply>,
        is_spoken: bool,
        feed: ReplyFeed,
    ) -> ApiResult<ChatRequest> {
        let mut ending = read_chat_ending(settings, &chosen.provider);
        ending.suggestions &= !is_spoken;
        let model = PromptModel {
            modalities: ChatModalities {
                input: chosen.input.clone(),
                output: chosen.output.clone(),
            },
            takes_tools: chosen.takes_tools,
            web_search: chosen.web_search,
            ending,
            is_spoken,
        };
        let result_of = match run {
            Some(_) => None,
            None => self.find_result_routine(&chat.id).await?,
        };
        let ReplyPrompt {
            system_prompt,
            tools,
            mcp_settings,
        } = self
            .build_reply_prompt(
                settings,
                model,
                run,
                result_of.as_deref(),
                &chat.list_named_tools(),
                feed,
            )
            .await?;
        let approval: Arc<dyn Approval> = Arc::new(ReplyApproval::new(self.inner.declined_memories.clone()));
        let context = ToolContext {
            approval,
            session_id: Some(SessionId(chat.id.clone())),
            context_tokens: chosen.context_tokens,
        };
        let mut messages: Vec<ChatMessage> = chat.messages.iter().map(Message::to_model_message).collect();
        // Not asked for, earlier replies' follow-ups would still ask the model for more.
        if !ending.suggestions {
            for metadata in messages.iter_mut().filter_map(|m| m.metadata.as_object_mut()) {
                metadata.remove("suggestions");
            }
        }
        let mut request = ChatRequest::new(chosen.model.model.clone(), system_prompt, messages, context);
        request.tools = tools;
        request.max_tool_calls = run.map_or_else(|| mcp_settings.max_tool_calls(), |run| run.max_tool_calls);
        request.context_tokens = chosen.context_tokens;
        request.input = chosen.input.clone();
        request.files = HistoryFiles {
            app_data: self.store().paths().app_data.clone(),
            indexer: Some(self.inner.indexer.clone()),
        };
        request.settings = chosen.model.settings.clone();
        Ok(request)
    }

    /// Has a chat model on this Mac read a spoken turn's prompt before the first question, so that one starts at once.
    pub(crate) async fn read_prompt_ahead(&self, input: ChatInput) -> ApiResult<()> {
        let (settings, providers) = self.read_settings_and_providers().await?;
        let mut chat = self.load_chat(&input, "").await?;
        let chosen = self
            .choose_chat_model(&input, &chat, &settings, &providers, None)
            .await?;
        if get_provider_type(&chosen.provider) != ProviderType::OnDevice {
            return Ok(());
        }
        chat.messages.push(Message {
            id: String::new(),
            role: "user".into(),
            parts: vec![json!({ "type": "text", "text": "Hello" })],
            metadata: json!({}),
            created_at: roci_core::now_ms(),
        });
        // Its answer is never read, and its tools never run: it stops at its first word.
        let unread = ReplyFeed::new(mpsc::channel(1).0);
        let request = self
            .build_reply_request(&chat, &settings, &chosen, None, true, unread)
            .await?;
        let mut events = stream_chat(request);
        while let Some(event) = events.next().await {
            if !matches!(event, AgentEvent::Working) {
                break;
            }
        }
        Ok(())
    }

    /// Cuts reply `reply_id`, saved, to the `heard` characters its listener heard: the model never thinks more was said.
    pub(crate) async fn cut_reply(&self, session_id: &str, reply_id: &str, heard: usize) -> ApiResult<()> {
        let _writing = self.inner.chat_writes.lock().await;
        let mut chat = self.load_saved_chat(session_id.to_owned()).await?;
        if let Some(reply) = chat.messages.iter_mut().find(|message| message.id == reply_id) {
            reply.keep_heard(heard);
            sessions::save_chat(self.store(), chat.to_input()).await?;
        }
        Ok(())
    }

    /// The chat the question goes into: the saved one, or a new one named after the question.
    async fn load_chat(&self, input: &ChatInput, text: &str) -> ApiResult<Chat> {
        let Some(id) = input.session_id.clone() else {
            return Ok(Chat {
                id: roci_core::now_ms().to_string(),
                title: make_draft_title(text),
                meeting_id: input.meeting_id.clone(),
                model: None,
                messages: Vec::new(),
                run_id: None,
            });
        };
        self.load_saved_chat(id).await
    }

    async fn load_saved_chat(&self, id: String) -> ApiResult<Chat> {
        let model = self.get_chat(id.clone()).await?.model;
        let saved = self
            .store()
            .write_blocking(move |conn| chats::get_chat(conn, &SessionId(id)))
            .await?;
        Ok(Chat {
            id: saved.id.0,
            title: saved.title,
            meeting_id: saved.meeting_id.map(|m| m.0),
            model,
            messages: saved.messages.iter().map(Message::from_row).collect(),
            // Its row keeps the run it has.
            run_id: None,
        })
    }

    /// What the run at work in chat `chat_id` has done so far; None when none is.
    pub(crate) fn read_running_run(&self, chat_id: &str) -> Option<ChatMessageView> {
        let replies = self.inner.replies.lock();
        let reply = replies
            .iter()
            .find(|r| r.asked == Asked::ByRoutine && r.chat_id == chat_id)?;
        let parts = reply.parts.lock();
        // Emptied: the reply is saved, and the chat has it.
        (!parts.parts.is_empty())
            .then(|| read_message(&reply.id, "model", roci_core::now_ms(), &parts.parts, &json!({})))
    }

    /// Adds a reply to its chat as it is saved now: what was renamed or answered while the reply ran stays.
    async fn save_reply(&self, chat_id: &str, reply: Message) -> ApiResult<()> {
        let _writing = self.inner.chat_writes.lock().await;
        self.append_reply(chat_id, reply).await
    }

    /// `save_reply`, its caller holding `chat_writes`.
    async fn append_reply(&self, chat_id: &str, reply: Message) -> ApiResult<()> {
        let mut chat = self.load_saved_chat(chat_id.to_owned()).await?;
        chat.messages.push(reply);
        Ok(sessions::save_chat(self.store(), chat.to_input()).await?)
    }

    /// Changes a message's parts where they are now: in the reply still running, or saved.
    pub(crate) async fn change_message_parts<T>(
        &self,
        message_id: &str,
        change: impl FnOnce(&mut [Value]) -> ApiResult<T>,
    ) -> ApiResult<T> {
        let _writing = self.inner.chat_writes.lock().await;
        if let Some(parts) = self.find_running_parts(message_id) {
            let mut builder = parts.lock();
            if !builder.parts.is_empty() {
                return change(&mut builder.parts);
            }
        }
        let id = message_id.to_owned();
        let row = self
            .store()
            .read_blocking(move |conn| chats::get_chat_message(conn, &id))
            .await?;
        let mut message = Message::from_row(&row);
        let changed = change(&mut message.parts)?;
        let chat = self
            .store()
            .write_blocking(move |conn| chats::update_message_data(conn, &message.id, &message.to_data()))
            .await?;
        self.store()
            .events()
            .send_event(roci_core::events::Event::ChatSaved { session_id: chat.0 });
        Ok(changed)
    }

    /// The place a link in chat `chat_id` opens, by its key: from its saved replies, or the one being written.
    pub async fn find_passage(&self, chat_id: String, key: String) -> ApiResult<Option<ReplySource>> {
        let writing: Vec<_> = self.inner.replies.lock().iter().map(|r| r.parts.clone()).collect();
        let mut messages: Vec<Vec<Value>> = writing.iter().map(|parts| parts.lock().parts.clone()).collect();
        let id = SessionId(chat_id);
        let saved = self.store().read_blocking(move |conn| chats::get_chat(conn, &id)).await;
        // A new chat's first reply is linked from before its chat is read back.
        if let Ok(saved) = saved {
            messages.extend(saved.messages.iter().map(|row| Message::from_row(row).parts));
        }
        Ok(find_passage(&messages, &key))
    }

    fn find_running_parts(&self, reply_id: &str) -> Option<Arc<Mutex<PartsBuilder>>> {
        let replies = self.inner.replies.lock();
        replies.iter().find(|r| r.id == reply_id).map(|r| r.parts.clone())
    }

    /// Each attachment as its message part; the same file twice is one part, sent whole if either was.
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
            let known = parts.iter().position(|part: &Value| part["url"] == path.as_str());
            let at = known.unwrap_or_else(|| {
                parts.push(json!({
                    "type": "file",
                    "mediaType": attachment.media_type,
                    "filename": attachment.filename,
                    "url": path,
                }));
                parts.len() - 1
            });
            if attachment.send_whole {
                parts[at]["providerMetadata"] = json!({ ATTACHMENT_SEND_KEY: { "send": "whole" } });
            }
        }
        Ok(parts)
    }

    /// The model the reply runs on: a GGUF file in this process when asked (the CLI), else the chat's own (`Backend::get_chat`) or the chat model setting. The error is the reply the user is shown instead.
    async fn choose_chat_model(
        &self,
        input: &ChatInput,
        chat: &Chat,
        settings: &SettingValues,
        providers: &[roci_core::models::registry::ModelProvider],
        granted: Option<&ToolGrants>,
    ) -> ApiResult<ChatModel> {
        // A spoken reply is waited for in silence: it starts without thinking first.
        let effort = match input.voice {
            Some(_) => ReasoningEffort::None,
            None => input.reasoning_effort,
        };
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
        let kept = chat.model.as_ref();
        let Some((resolved, profile)) = self.resolve_reply_model(kept, settings, providers).await? else {
            let message = match kept {
                Some(kept) if providers.iter().any(|p| p.provider == kept.provider && p.active) => format!(
                    "{} isn't available now. Choose another {} model to go on.",
                    kept.model,
                    get_provider_title(&kept.provider, providers)
                ),
                Some(_) => "This chat's provider was removed. Start a new chat to use another.".into(),
                None => NO_MODEL_REPLY.into(),
            };
            return Err(ApiError::new("setup_required", message));
        };
        let catalog = self.inner.models_dev.get_catalog();
        let named = chat.list_named_tools();
        let pick = ToolPick {
            granted,
            named: &named,
            is_spoken: input.voice.is_some(),
        };
        let web_tools = if choose_tools(settings, pick).web_search {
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
        let context_tokens = self.read_context_tokens(&resolved, settings);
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
            context_tokens,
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

    /// The model a chat's next reply runs on, with what it can do: its own (`kept`), else the chat model setting.
    pub(crate) async fn resolve_reply_model(
        &self,
        kept: Option<&ModelRef>,
        settings: &SettingValues,
        providers: &[roci_core::models::registry::ModelProvider],
    ) -> ApiResult<Option<(ResolvedModel, ModelProfile)>> {
        let local = self.inner.models.list_models().await?;
        let Some(resolved) = resolve_chat_model(settings, providers, kept, &local) else {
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

    /// roci_image on the chosen image model.
    pub(crate) fn image_tool(&self) -> ImageTool {
        ImageTool::new(Arc::new(ImageBridge(CloudImageGenerator {
            store: self.store().clone(),
            models_dev: self.inner.models_dev.clone(),
        })))
    }

    /// roci_audio for a chat: the Read Aloud engine and voice chosen in Settings, saved as the chat's file.
    pub(crate) fn audio_tool(&self) -> AudioTool {
        AudioTool::new(Arc::new(AudioBridge(self.clone())), self.store().clone())
    }

    /// roci_settings: the app's settings, changed only on a card the user approves.
    pub(crate) fn settings_tool(&self) -> SettingsTool {
        SettingsTool::new(Arc::new(SettingsCatalog(self.clone())), self.inner.app_name.clone())
    }

    /// roci_routine, knowing the tools and connected apps there are now.
    async fn routine_tool(&self) -> ApiResult<RoutineTool> {
        let choices = self.list_routine_tools().await?.list_choices();
        Ok(RoutineTool::new(
            self.tool_data(),
            choices,
            Arc::new(RoutineBridge(self.clone())),
        ))
    }

    /// apple_notes, while the app can use Notes.
    pub(crate) fn notes_tool(&self) -> Option<AppleNotesTool> {
        let notes = self.inner.notes.clone()?;
        Some(AppleNotesTool::new(notes, self.store().clone()))
    }

    /// apple_calendar, while there is a calendar.
    pub(crate) fn calendar_tool(&self) -> Option<AppleCalendarTool> {
        let calendar = self.inner.calendar.clone()?;
        Some(AppleCalendarTool::new(calendar, self.inner.app_name.clone()))
    }

    /// What the built-in tools read and write through.
    pub(crate) fn tool_data(&self) -> ToolData {
        ToolData {
            store: self.store().clone(),
            indexer: self.inner.indexer.clone(),
            live: Some(Arc::new(LiveTail(self.inner.meeting_live.clone()))),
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
        pick: ToolPick<'_>,
        feed: ReplyFeed,
    ) -> ApiResult<(ToolRegistry, ChatToolset, McpSettings)> {
        let mut toolset = ChatToolset {
            web_search,
            ..ChatToolset::default()
        };
        let mut tools = ToolRegistry::new();
        let mcp_settings = self.inner.mcp.client.load_mcp_settings().await;
        if !takes_tools {
            return Ok((tools, toolset, mcp_settings));
        }
        let mut choices = choose_tools(settings, pick);
        let data = self.tool_data();
        if choices.meetings {
            tools = build_lookup_registry(&data)?;
            toolset.meetings = true;
            // A run only looks people up: nobody asked it to change their cards.
            if pick.granted.is_none() {
                tools.register_tool(Arc::new(PeopleTool::new(data.clone())))?;
                toolset.people = true;
            }
        }
        if choices.todos {
            tools.register_tool(Arc::new(TodoTool::new(data.clone())))?;
            toolset.todos = true;
        }
        if choices.settings {
            tools.register_tool(Arc::new(self.settings_tool()))?;
            toolset.settings = true;
        }
        if choices.skills {
            tools.register_tool(Arc::new(SkillTool::new(data.clone())))?;
            toolset.skills = true;
            tools.register_tool(Arc::new(self.routine_tool().await?))?;
            toolset.routines = true;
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
            tools.register_tool(Arc::new(ChartTool))?;
            toolset.views = true;
        }
        if choices.artifacts {
            tools.register_tool(Arc::new(ArtifactTool::new(data.clone())))?;
            toolset.artifacts = true;
        }
        if choices.apple_notes
            && let Some(tool) = self.notes_tool()
        {
            let tool: Arc<dyn AgentTool> = Arc::new(tool);
            tools.register_tool(match pick.granted {
                // Notes saves at once: with nobody there, a change to one waits.
                Some(_) => Arc::new(HeldTool::new(tool, None, APPLE_NOTES_TOOL.into(), is_note_write)),
                None => tool,
            })?;
            toolset.notes = true;
        }
        if choices.apple_calendar
            && let Some(tool) = self.calendar_tool()
        {
            tools.register_tool(Arc::new(tool))?;
            toolset.calendar = true;
        }
        if memory_on && choices.memory {
            tools.register_tool(Arc::new(MemoryTool::new(data)))?;
            toolset.memory = true;
        }
        if let Some(grants) = pick.granted {
            register_granted_tools(&mut tools, &self.inner.mcp.client, grants, self.store()).await?;
            note_app_tools(&mut toolset, &tools);
            return Ok((tools, toolset, mcp_settings));
        }
        self.turn_on_named_apps(pick.named, &mut choices.disabled_mcp_tools)
            .await?;
        // Connected MCP servers' tools join too, each call asking the user first.
        let approver = Arc::new(ReplyApprover {
            approvals: self.inner.mcp.approvals.clone(),
            feed,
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
        note_app_tools(&mut toolset, &tools);
        Ok((tools, toolset, mcp_settings))
    }
}

/// Tells the prompt which connected apps' tools the reply has: those that wait are named with their app, in name order.
fn note_app_tools(toolset: &mut ChatToolset, tools: &ToolRegistry) {
    let mut waiting: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for tool in tools.list_tools() {
        match tool.source() {
            Some(app) if tool.deferred() => waiting.entry(app).or_default().push(tool.name()),
            Some(_) => toolset.app_tools = true,
            None => {}
        }
    }
    toolset.apps = waiting
        .into_iter()
        .map(|(app, names)| format!("{app} ({})", names.join(", ")))
        .collect();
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

/// Runs one reply to its end — finished, failed or stopped.
async fn run_reply(reply: Reply) {
    let Reply {
        backend,
        chat,
        parts,
        request,
        provider,
        provider_title,
        model_id,
        load,
        reply_id,
        is_new,
        run,
        voice,
        feed,
        cancel,
    } = reply;
    let created_at = roci_core::now_ms();
    let mut events = stream_chat(request);
    let mut metadata = json!({ "createdAt": created_at, "provider": provider, "model": model_id });
    if let Some(conversation) = &voice {
        metadata[VOICE_KEY] = json!(conversation);
    }
    let mut wait = ReplyWait::start(&load, &backend.inner.events);
    // What the reply's finished model calls used; None until one has.
    let mut used = None;
    let ending = loop {
        let event = tokio::select! {
            event = events.next() => event,
            waited = wait.next() => match waited {
                Waited::Load(load) => {
                    feed.send(ChatEvent::ModelLoad { load }).await;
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
        let sent = {
            let mut parts = parts.lock();
            let sent = match event {
                AgentEvent::Working => continue,
                AgentEvent::CallFinished { usage } => {
                    used = Some(usage);
                    continue;
                }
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
                } => {
                    let started = parts.start_tool(&call_id, &tool_name, &input);
                    match started {
                        Some(call) => ChatEvent::ToolCall { call },
                        None => continue,
                    }
                }
                AgentEvent::ToolCallFinished { call_id, result } => {
                    let finished = parts.finish_tool(&call_id, &result);
                    match finished {
                        Some(call) => ChatEvent::ToolCall { call },
                        None => continue,
                    }
                }
                AgentEvent::SourcesFound(sources) => {
                    parts.add_sources(&sources);
                    ChatEvent::SourcesFound { sources }
                }
                AgentEvent::Finished {
                    text,
                    ending,
                    context,
                    tokens_per_second,
                    call_limit_reached,
                    length_limit_reached,
                } => {
                    break Ending::Finished {
                        text,
                        ending,
                        context,
                        tokens_per_second,
                        call_limit_reached,
                        length_limit_reached,
                    };
                }
                AgentEvent::Failed(error) => break Ending::Failed(error),
            };
            feed.share(&sent);
            sent
        };
        // The app stopped reading: the reply goes on and is saved.
        feed.answer(sent).await;
    };
    // The model is done: its stream and its waits (a load follower's connection) go before the save.
    drop(events);
    drop(wait);

    let store = backend.store().clone();
    let mut failure = None;
    // Paid for whether the reply finished, failed or was stopped.
    if let Some(usage) = used {
        metadata["usage"] = usage_metadata(&usage);
        if let Some(cost) = log_chat_usage(&backend, &chat.id, &provider, &model_id, &usage).await {
            metadata["cost"] = json!(cost);
        }
    }
    let outcome = match ending {
        Ending::Finished {
            text,
            ending,
            context,
            tokens_per_second,
            call_limit_reached,
            length_limit_reached,
        } => {
            metadata["state"] = json!("complete");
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
            if !ending.suggestions.is_empty() {
                metadata["suggestions"] = json!(ending.suggestions);
            }
            // Its links to passages open nothing in a headline or a notice.
            Some((strip_passage_links(&text), ending.title))
        }
        Ending::Stopped => {
            metadata["state"] = json!("complete");
            let mut parts = parts.lock();
            parts.stop_unfinished_tools();
            if !parts.shows_anything() {
                parts.parts.push(json!({ "type": "text", "text": STOPPED_REPLY }));
            }
            None
        }
        Ending::Failed(error) => {
            tracing::error!("chat reply failed: {error}");
            parts.lock().stop_unfinished_tools();
            metadata["state"] = json!("complete");
            let error = crate::error::describe_reply_failure(&error);
            record_failure(&mut metadata, &error);
            failure = Some(error);
            None
        }
    };
    // How long the reply ran, from asking the model to its end, whatever the ending.
    metadata["durationMs"] = json!(roci_core::now_ms().saturating_sub(created_at));
    // From here the saved message has the parts, and an answer to what it proposed waits for it.
    let writing = backend.inner.chat_writes.lock().await;
    let written = {
        let mut parts = parts.lock();
        feed.close();
        std::mem::take(&mut parts.parts)
    };
    let saved = Message {
        id: reply_id,
        role: "model".into(),
        parts: written,
        metadata,
        created_at,
    };
    let message = saved.to_view();
    let appended = backend.append_reply(&chat.id, saved).await;
    drop(writing);
    // Every ending is sent once the reply is saved, with the reply as the chat will reload it.
    if let Err(error) = appended {
        tracing::error!("chat reply not saved: {error}");
        let error = failure.unwrap_or(error);
        feed.send(ChatEvent::Failed { error, message: None }).await;
        return;
    }
    if let Some(error) = failure {
        feed.send(ChatEvent::Failed {
            error,
            message: Some(message),
        })
        .await;
        return;
    }
    let Some((answer, title)) = outcome else {
        feed.send(ChatEvent::Stopped { message }).await;
        return;
    };
    if let Some(run) = run {
        // The routine tells the user, in its own notice.
        if let Some(headline) = read_headline(title.as_deref(), &answer) {
            let _ = run.headline.set(headline);
        }
        feed.send(ChatEvent::Finished { message }).await;
        return;
    }
    if let Some(title) = title.filter(|_| is_new) {
        name_chat(&store, &chat.id, &chat.title, title).await;
    }
    // Heard as it was written: nothing to tell.
    if voice.is_some() {
        feed.send(ChatEvent::Finished { message }).await;
        return;
    }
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
    feed.send(ChatEvent::Finished { message }).await;
}

enum Ending {
    Finished {
        text: String,
        ending: roci_ai::agent::ending::Ending,
        context: Option<ContextTokens>,
        tokens_per_second: Option<f64>,
        call_limit_reached: bool,
        length_limit_reached: bool,
    },
    Stopped,
    Failed(roci_ai::Error),
}

/// A chat call's usage row, priced from models.dev; gives its cost, when its price is known.
async fn log_chat_usage(
    backend: &Backend,
    session_id: &str,
    provider: &str,
    model: &str,
    usage: &TokenUsage,
) -> Option<f64> {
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
    .await
}

/// Names a new chat, unless it was renamed since its question was sent (`sent_title`).
async fn name_chat(store: &roci_core::store::Store, session_id: &str, sent_title: &str, title: String) {
    let id = SessionId(session_id.to_string());
    let sent_title = sent_title.to_string();
    let renamed = store
        .write_blocking(move |conn| {
            if chats::get_chat(conn, &id)?.title != sent_title {
                return Ok(false);
            }
            chats::rename_chat(conn, &id, &title)?;
            Ok(true)
        })
        .await;
    match renamed {
        Ok(true) => store.events().send_event(roci_core::events::Event::ChatSaved {
            session_id: session_id.to_string(),
        }),
        Ok(false) => {}
        Err(error) => tracing::error!("chat title not saved: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ProposalEdits;
    use crate::chat_parts::MessagePart;
    use rig_agent::test_utils::{MockCompletionModel, MockStreamEvent};
    use roci_ai::prompts::attached::ReferenceKind;
    use roci_ai::tools::todo::TODO_TOOL;
    use roci_core::search::TextRange;
    use roci_core::settings::default_models::{ChatTool, DefaultModelsChange};

    /// Asks "Hi?" of a mock model that streams `events`, and reads the reply to its end.
    async fn ask_mock(backend: &Backend, events: Vec<MockStreamEvent>) -> (ChatStream, Vec<ChatEvent>) {
        ask(backend, MockCompletionModel::from_stream_turns([events]), false).await
    }

    fn ask_input() -> ChatInput {
        ChatInput {
            text: "Hi?".into(),
            ..ChatInput::default()
        }
    }

    fn mock_model(mock: MockCompletionModel, takes_tools: bool) -> ChatModel {
        ChatModel {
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
            takes_tools,
            context_tokens: None,
            web_search: false,
        }
    }

    async fn ask(backend: &Backend, mock: MockCompletionModel, takes_tools: bool) -> (ChatStream, Vec<ChatEvent>) {
        let mut stream = backend
            .stream_chat_on(ask_input(), mock_model(mock, takes_tools))
            .await
            .unwrap();
        let mut events = Vec::new();
        while let Some(event) = stream.next_event().await {
            events.push(event);
        }
        (stream, events)
    }

    // Everything set on the Prompts page is in the system prompt sent, and Full System Prompt shows that same text.
    #[tokio::test]
    async fn what_is_set_is_what_the_model_is_sent() {
        use crate::personalization::PersonalizationChange as C;
        use roci_ai::prompts::personalization::{ResponseFormat, ResponseLength, ResponseTone};
        use roci_core::knowledge::{EntityEdit, EntityProfile};
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        for change in [
            C::SetLength(ResponseLength::Brief),
            C::SetTone(ResponseTone::Formal),
            C::SetFormat(ResponseFormat::Prose),
            C::SetCustomInstructions("Use metric units.".into()),
            C::SaveTerm {
                previous: None,
                term: "Ottobit".into(),
                sounds_like: String::new(),
            },
        ] {
            assert_eq!(backend.update_personalization(change).await.unwrap(), None);
        }
        let card = EntityEdit {
            id: None,
            entity_type: "person".into(),
            profile: EntityProfile {
                name: "Ana".into(),
                about: Some("Runs payments.".into()),
                ..EntityProfile::default()
            },
            is_self: true,
            combine: false,
        };
        backend.save_entity(card).await.unwrap();
        let mock = MockCompletionModel::from_stream_turns([vec![
            MockStreamEvent::text("Hello."),
            MockStreamEvent::final_response_with_total_tokens(1),
        ]]);
        ask(&backend, mock.clone(), true).await;
        let requests = mock.requests();
        let sent = requests[0].system_instructions().unwrap();
        for set in [
            "Name: Ana",
            "Runs payments.",
            "as few words as the question allows; write in sentences",
            "formal, professional tone",
            "Use metric units.",
            "Ottobit",
        ] {
            assert!(sent.contains(set), "{set:?} is missing from:\n{sent}");
        }
        assert_eq!(backend.get_system_prompt_preview().await.unwrap(), sent);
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

    /// One answer names its chat and brings its follow-ups: saved with it, never in its words.
    #[tokio::test]
    async fn a_reply_brings_its_title_and_follow_ups_itself() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        let (stream, events) = ask_mock(
            &backend,
            vec![
                MockStreamEvent::text("Hello there.\n\n<next"),
                MockStreamEvent::text("_steps>\ntitle: Greeting\n- More\n- Why?\n- Thanks\n</next_steps>"),
                MockStreamEvent::final_response_with_total_tokens(5),
            ],
        )
        .await;
        let Some(ChatEvent::Finished { message }) = events.last() else {
            panic!("{events:?}")
        };
        assert_eq!(message.text, "Hello there.");
        assert_eq!(message.suggestions, ["More", "Why?", "Thanks"]);
        let chat = backend.get_chat(stream.session_id().to_string()).await.unwrap();
        assert_eq!(chat.title, "Greeting");
    }

    // The calls a reply made before it failed were paid for: they are in the usage, and in the chat's cost.
    #[tokio::test]
    async fn a_failed_reply_logs_the_calls_it_finished() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        let mock = MockCompletionModel::from_stream_turns([
            vec![
                MockStreamEvent::tool_call("p", "roci_knowledge", json!({ "action": "find", "in": "todos" })),
                MockStreamEvent::final_response_with_total_tokens(7),
            ],
            vec![MockStreamEvent::error("the provider went away")],
        ]);
        let (stream, events) = ask(&backend, mock, true).await;
        assert!(matches!(events.last(), Some(ChatEvent::Failed { .. })), "{events:?}");
        let logged = roci_core::models::usage::list_session_usage(backend.store(), stream.session_id())
            .await
            .unwrap();
        assert_eq!(logged.len(), 1);
        // Nothing was used when the first call failed.
        let (stream, _) = ask_mock(&backend, vec![MockStreamEvent::error("the provider went away")]).await;
        let logged = roci_core::models::usage::list_session_usage(backend.store(), stream.session_id())
            .await
            .unwrap();
        assert!(logged.is_empty());
    }

    /// An on-device model asked for a title and follow-ups writes them in place of its answer.
    #[tokio::test]
    async fn an_on_device_model_is_asked_for_the_answer_alone() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        for (provider, is_asked) in [("openai", true), (ON_DEVICE_PROVIDER, false)] {
            let mock = MockCompletionModel::from_stream_turns([vec![
                MockStreamEvent::text("Paris."),
                MockStreamEvent::final_response_with_total_tokens(1),
            ]]);
            let model = ChatModel {
                provider: provider.into(),
                ..mock_model(mock.clone(), false)
            };
            let mut stream = backend.stream_chat_on(ask_input(), model).await.unwrap();
            while stream.next_event().await.is_some() {}
            let requests = mock.requests();
            let sent = requests[0].system_instructions().unwrap();
            assert_eq!(sent.contains("<next_steps>"), is_asked, "{provider}");
            let chat = backend.get_chat(stream.session_id().to_string()).await.unwrap();
            assert_eq!(chat.title, "Hi?");
        }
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

    /// A chat goes on with any of its provider's models, kept however often it is opened.
    #[tokio::test]
    async fn a_chat_switches_models_within_its_provider_only() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        let save = |models: &'static str| {
            let input = roci_core::settings::providers::ProviderUpsertInput {
                provider: "openai".into(),
                active: Some(true),
                api_key: Some("key".into()),
                base_url: Some("https://api.test.com".into()),
                data: Some(format!("{{\"models\":[{models}]}}")),
            };
            backend.save_provider(input)
        };
        save(r#"{"id":"mock"},{"id":"other"}"#).await.unwrap();
        let (stream, _) = ask_mock(
            &backend,
            vec![
                MockStreamEvent::text("Hi"),
                MockStreamEvent::final_response_with_total_tokens(1),
            ],
        )
        .await;
        let id = stream.session_id();
        let runs_on = async || {
            let next = backend.read_next_reply(Some(id.clone())).await.unwrap();
            next.model.map(|(model, _)| model.model_id)
        };
        assert_eq!(runs_on().await.as_deref(), Some("mock"));

        backend
            .set_chat_model(id.clone(), "openai::other".into())
            .await
            .unwrap();
        backend.rename_chat(id.clone(), "Renamed".into()).await.unwrap();
        assert_eq!(runs_on().await.as_deref(), Some("other"));
        for refused in ["anthropic::mock", "openai::gone", "other"] {
            assert!(backend.set_chat_model(id.clone(), refused.into()).await.is_err());
        }

        save(r#"{"id":"mock"}"#).await.unwrap();
        assert_eq!(runs_on().await, None);
        backend.set_chat_model(id.clone(), "openai::mock".into()).await.unwrap();
        assert_eq!(runs_on().await.as_deref(), Some("mock"));
        backend.delete_provider("openai".into()).await.unwrap();
        assert_eq!(runs_on().await, None);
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
            references: vec![SentReference {
                reference: Reference {
                    kind: ReferenceKind::File,
                    id: kept.clone(),
                    label: "paper.md".into(),
                },
                range: None,
                send_whole: true,
            }],
            attachments: vec![ChatAttachment {
                path: source,
                media_type: "text/markdown".into(),
                filename: "paper.md".into(),
                ..ChatAttachment::default()
            }],
            ..ChatInput::default()
        };
        let posted = backend.post_question(&input, None).await.unwrap();
        let parts = &posted.chat.messages.last().unwrap().parts;
        let files: Vec<_> = parts.iter().filter(|p| p["type"] == "file").collect();
        assert_eq!(files.len(), 1, "attached and named, it is one file");
        assert_eq!(files[0]["providerMetadata"][ATTACHMENT_SEND_KEY]["send"], "whole");
        assert_eq!(files[0]["url"], json!(kept));
    }

    #[tokio::test]
    async fn a_question_keeps_its_attachments_and_references() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        let source = dir.path().join("notes.md");
        std::fs::write(&source, "# Notes").unwrap();
        let input = ChatInput {
            text: "Summarize these".into(),
            references: vec![SentReference {
                reference: Reference {
                    kind: ReferenceKind::Tool,
                    id: WEB_SEARCH_TOOL.into(),
                    label: "these".into(),
                },
                range: Some(TextRange { start: 10, end: 15 }),
                send_whole: false,
            }],
            attachments: vec![ChatAttachment {
                path: source.display().to_string(),
                media_type: "text/markdown".into(),
                filename: "notes.md".into(),
                send_whole: true,
                ..ChatAttachment::default()
            }],
            ..ChatInput::default()
        };
        let posted = backend.post_question(&input, None).await.unwrap();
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
        let shown = question.to_view().parts;
        assert!(shown.iter().any(|part| *part
            == MessagePart::References {
                references: vec![input.references[0].clone().into()]
            }));

        // Named, it works though it is off in Tools, for this message alone.
        let off = DefaultModelsChange::SetChatTool {
            tool: ChatTool::WebSearch,
            on: false,
        };
        backend.update_default_models(off).await.unwrap();
        let settings = backend.read_settings_and_providers().await.unwrap().0;
        let named = posted.chat.list_named_tools();
        let pick = ToolPick {
            granted: None,
            named: &named,
            is_spoken: false,
        };
        assert!(choose_tools(&settings, pick).web_search);
        assert!(!choose_tools(&settings, ToolPick::default()).web_search);
    }

    /// What a reply proposes is answered while the reply still runs, or once it is saved.
    #[tokio::test]
    async fn a_proposal_keeps_its_answer_in_its_reply() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        let propose = |id: &str, text: &str| {
            MockStreamEvent::tool_call(
                id,
                TODO_TOOL,
                json!({ "action": "create", "text": text, "reminder_at": "2030-01-02T09:00" }),
            )
        };
        // More words than the channel holds: the reply can't end before they are read.
        let mut words = vec![MockStreamEvent::text("word "); CHANNEL_CAPACITY * 2];
        words.push(MockStreamEvent::final_response_with_total_tokens(1));
        let mock = MockCompletionModel::from_stream_turns([
            vec![
                propose("now", "Send the deck"),
                propose("later", "Book the room"),
                propose("never", "Buy a boat"),
                MockStreamEvent::final_response_with_total_tokens(1),
            ],
            words,
        ]);
        let mut stream = backend
            .stream_chat_on(ask_input(), mock_model(mock, true))
            .await
            .unwrap();
        let (chat, reply) = (stream.session_id(), stream.reply_id());
        let mut proposed = 0;
        while proposed < 3 {
            if let Some(ChatEvent::ToolCall { call }) = stream.next_event().await
                && call.output.is_some()
            {
                proposed += 1;
            }
        }
        let answer = |call: &str, approved: bool, text: Option<&str>| {
            let edits = ProposalEdits {
                text: text.map(str::to_owned),
                ..ProposalEdits::default()
            };
            backend.answer_proposal(reply.clone(), call.into(), approved, edits)
        };
        answer("now", true, Some("Send the new deck")).await.unwrap();
        while stream.next_event().await.is_some() {}
        answer("never", false, None).await.unwrap();

        let saved = backend.get_chat_messages(chat.clone(), None, 10).await.unwrap();
        let read = |id: &str| {
            let call = saved.messages[1].parts.iter().find_map(|part| match part {
                MessagePart::Tool { call } if call.id == id => Some(call),
                _ => None,
            });
            let output = call.unwrap().output.clone().unwrap();
            (output.content, output.meta.unwrap().proposed.unwrap().decision)
        };
        use roci_ai::tools::Decision;
        assert_eq!(
            read("now"),
            (
                "Done: create to-do \"Send the new deck\" — reminder 2030-01-02T09:00, not tied to a meeting.".into(),
                Decision::Committed
            )
        );
        assert_eq!(read("later").1, Decision::Proposed);
        assert_eq!(read("never").1, Decision::Declined);
        // Answered once: a second press saves nothing more.
        assert!(answer("now", true, None).await.is_err());
        let (todos, _) = backend
            .store()
            .write_blocking(|conn| roci_core::meetings::todos::list_todos_with_reminders(conn, None, None, None, None))
            .await
            .unwrap();
        assert_eq!(
            todos.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(),
            ["Send the new deck"]
        );
        assert!(todos[0].reminder.is_some());
    }
}
