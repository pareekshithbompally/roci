//! Settings › Default Models: the model each job runs on, read aloud's engine and voice, chat's titles and follow-ups.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::keys::{SettingKey, ValueShape, read_object, read_scalar};
use super::patch::Patch;
use super::values::{SettingValues, get_setting_text, get_value};
use crate::models::registry::defaults::make_speech_settings;
use crate::models::registry::images::read_image_choice;
use crate::models::registry::keys::ModelRef;
use crate::models::registry::sources::read_summary_key;
use crate::speech::SYSTEM_VOICES;
use crate::transcription::catalog::read_speech_selection;
use crate::{Error, Result};

/// A Default Models row: the job a model is chosen for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelChoiceJob {
    Chat,
    Summary,
    Transcription,
    Image,
    ReadAloud,
}

impl ModelChoiceJob {
    /// What the user reads when no model runs the job.
    pub const fn choose_text(self) -> &'static str {
        match self {
            ModelChoiceJob::Chat => "Choose a chat model in Settings › Default Models.",
            ModelChoiceJob::Summary => "Choose a summary model in Settings › Default Models.",
            ModelChoiceJob::Transcription => "Choose a transcription model in Settings › Default Models.",
            ModelChoiceJob::Image => "Choose an image model in Settings › Default Models.",
            ModelChoiceJob::ReadAloud => "Choose a voice in Settings › Default Models.",
        }
    }
}

/// What reads replies aloud: the system's voices, or a downloaded voice model (its id, as saved).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ReadAloudEngine {
    #[default]
    SystemVoices,
    Model {
        id: String,
    },
}

impl ReadAloudEngine {
    /// The engine a saved value names (`macos`: the system voices; empty: the default).
    pub fn from_stored(text: &str) -> ReadAloudEngine {
        match text {
            "" | SYSTEM_VOICES => ReadAloudEngine::SystemVoices,
            id => ReadAloudEngine::Model { id: id.to_string() },
        }
    }

    /// The engine as saved and as `core::speech` takes it.
    pub fn as_stored(&self) -> &str {
        match self {
            ReadAloudEngine::SystemVoices => SYSTEM_VOICES,
            ReadAloudEngine::Model { id } => id,
        }
    }
}

/// Read aloud's engine and its voice (None: the engine's default, saved as `null`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReadAloud {
    pub engine: ReadAloudEngine,
    pub voice: Option<String>,
    pub word_timings: WordTimings,
}

/// Highlight each word: whether it's on, and whether a model can do it (api sets `available`: it knows what's downloaded).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WordTimings {
    pub on: bool,
    pub available: bool,
}

/// The composer's Tools picker (`chatTools`): every tool on until turned off.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatTools {
    pub meeting_tools: bool,
    pub todos: bool,
    pub image_generation: bool,
    pub audio_generation: bool,
    pub result_views: bool,
    pub artifacts: bool,
    pub web_search: bool,
    pub apple_notes: bool,
    pub apple_calendar: bool,
    pub settings: bool,
    pub skills: bool,
    /// MCP tools switched off, by `make_mcp_tool_key`.
    pub disabled_mcp_tools: Vec<String>,
}

impl Default for ChatTools {
    fn default() -> Self {
        ChatTools {
            meeting_tools: true,
            todos: true,
            image_generation: true,
            audio_generation: true,
            result_views: true,
            artifacts: true,
            web_search: true,
            apple_notes: true,
            apple_calendar: true,
            settings: true,
            skills: true,
            disabled_mcp_tools: Vec::new(),
        }
    }
}

/// One of the Tools picker's built-in switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatTool {
    MeetingTools,
    Todos,
    ImageGeneration,
    AudioGeneration,
    ResultViews,
    Artifacts,
    WebSearch,
    AppleNotes,
    AppleCalendar,
    Settings,
    Skills,
}

impl ChatTool {
    /// Its field in `chatTools`.
    const fn stored_field(self) -> &'static str {
        match self {
            ChatTool::MeetingTools => "meetingTools",
            ChatTool::Todos => "todos",
            ChatTool::ImageGeneration => "imageGeneration",
            ChatTool::AudioGeneration => "audioGeneration",
            ChatTool::ResultViews => "resultViews",
            ChatTool::Artifacts => "artifacts",
            ChatTool::WebSearch => "webSearch",
            ChatTool::AppleNotes => "appleNotes",
            ChatTool::AppleCalendar => "appleCalendar",
            ChatTool::Settings => "settings",
            ChatTool::Skills => "skills",
        }
    }
}

/// Settings › Default Models, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultModels {
    /// The chat model's key; empty: none chosen.
    pub chat_model: String,
    /// The Summary model's key; empty: the chat model.
    pub analyze_model: String,
    /// The key summaries run on: the Summary model's, else the chat model's.
    pub summary_model: String,
    pub transcription: Option<ModelRef>,
    pub image: Option<ModelRef>,
    pub read_aloud: ReadAloud,
    pub chat_titles: bool,
    pub follow_ups: bool,
    pub chat_tools: ChatTools,
}

/// One change to Settings › Default Models.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefaultModelsChange {
    SetChatModel(String),
    /// Empty: summaries run on the chat model.
    SetAnalyzeModel(String),
    /// Through `make_speech_settings`: Apple Speech turns the Apple Intelligence integration on too.
    SetTranscriptionModel(Option<ModelRef>),
    SetImageModel(Option<ModelRef>),
    /// A new engine starts on its default voice.
    SetReadAloudEngine(ReadAloudEngine),
    SetReadAloudVoice(Option<String>),
    SetReadAloudWordTimings(bool),
    SetChatTitles(bool),
    SetFollowUps(bool),
    SetChatTool {
        tool: ChatTool,
        on: bool,
    },
    /// MCP tools (by `make_mcp_tool_key`) switched on or off together in the Tools menu: one tool, or a whole server.
    SetMcpTools {
        keys: Vec<String>,
        on: bool,
    },
}

impl DefaultModelsChange {
    /// The patches this change makes; `current` is what is saved now (an MCP tool switch edits the saved list).
    pub fn to_patches(&self, current: &DefaultModels) -> Result<Vec<Patch>> {
        Ok(match self {
            DefaultModelsChange::SetChatModel(key) => vec![Patch::set(SettingKey::ChatModel, key)],
            DefaultModelsChange::SetAnalyzeModel(key) => vec![Patch::set(SettingKey::AnalyzeModel, key)],
            DefaultModelsChange::SetTranscriptionModel(model) => list_patches(make_speech_settings(model.as_ref()))?,
            DefaultModelsChange::SetImageModel(model) => vec![
                Patch::set(SettingKey::ImageProvider, model.as_ref().map(|m| &m.provider)),
                Patch::set(SettingKey::ImageModel, model.as_ref().map(|m| &m.model)),
            ],
            DefaultModelsChange::SetReadAloudEngine(engine) => vec![
                Patch::set(SettingKey::ReadAloudEngine, engine.as_stored()),
                Patch::set(SettingKey::ReadAloudVoice, Value::Null),
            ],
            DefaultModelsChange::SetReadAloudVoice(voice) => vec![Patch::set(SettingKey::ReadAloudVoice, voice)],
            DefaultModelsChange::SetReadAloudWordTimings(on) => vec![Patch::set(SettingKey::ReadAloudWordTimings, on)],
            DefaultModelsChange::SetChatTitles(on) => vec![Patch::set(SettingKey::ChatTitles, on)],
            DefaultModelsChange::SetFollowUps(on) => vec![Patch::set(SettingKey::FollowUps, on)],
            DefaultModelsChange::SetChatTool { tool, on } => {
                vec![Patch::set_at(SettingKey::ChatTools, &[tool.stored_field()], on)]
            }
            DefaultModelsChange::SetMcpTools { keys, on } => {
                let mut disabled = current.chat_tools.disabled_mcp_tools.clone();
                disabled.retain(|k| !keys.contains(k));
                if !on {
                    disabled.extend(keys.iter().cloned());
                }
                vec![Patch::set_at(SettingKey::ChatTools, &["disabledMcpTools"], disabled)]
            }
        })
    }
}

/// Settings written together as patches: a whole value for a scalar key, each field for an object key.
pub fn list_patches(values: SettingValues) -> Result<Vec<Patch>> {
    let mut patches = Vec::new();
    for (name, value) in values {
        let key = SettingKey::parse(&name).ok_or_else(|| Error::Internal(format!("unknown setting {name}")))?;
        match value {
            Value::Object(fields) if key.shape() == ValueShape::Object => {
                patches.extend(
                    fields
                        .into_iter()
                        .map(|(field, value)| Patch::set_at(key, &[&field], value)),
                );
            }
            value => patches.push(Patch::set(key, value)),
        }
    }
    Ok(patches)
}

/// Settings › Default Models from the saved settings, each unset one at the old app's default.
pub fn read_default_models(settings: &SettingValues) -> DefaultModels {
    let text = |key| get_setting_text(settings, key).unwrap_or_default().to_string();
    let on_unless_off = |key| read_scalar::<bool>(get_value(settings, key)).unwrap_or(true);
    DefaultModels {
        chat_model: text(SettingKey::ChatModel),
        analyze_model: text(SettingKey::AnalyzeModel),
        summary_model: read_summary_key(settings).unwrap_or_default().to_string(),
        transcription: read_speech_selection(settings).map(|s| ModelRef::new(s.provider, s.model)),
        image: read_image_choice(settings).map(|(provider, model)| ModelRef::new(provider, model)),
        read_aloud: read_read_aloud(settings),
        chat_titles: on_unless_off(SettingKey::ChatTitles),
        follow_ups: on_unless_off(SettingKey::FollowUps),
        chat_tools: read_object(get_value(settings, SettingKey::ChatTools)),
    }
}

/// Read aloud's engine (the system voices unless chosen) and voice.
pub fn read_read_aloud(settings: &SettingValues) -> ReadAloud {
    ReadAloud {
        engine: ReadAloudEngine::from_stored(
            get_setting_text(settings, SettingKey::ReadAloudEngine).unwrap_or_default(),
        ),
        voice: get_setting_text(settings, SettingKey::ReadAloudVoice)
            .filter(|v| !v.is_empty())
            .map(str::to_string),
        word_timings: WordTimings {
            on: get_value(settings, SettingKey::ReadAloudWordTimings) == Some(&Value::Bool(true)),
            available: false,
        },
    }
}
