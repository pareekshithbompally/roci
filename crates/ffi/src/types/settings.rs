//! Settings (each area a typed record, changed by its typed change), storage, Hex, and which features run here.

use roci_core::integrations::hex;
use roci_core::integrations::reminders as core_reminders;
use roci_core::integrations::{apple_notes, calendar};
use roci_core::meetings::due as core_due;
use roci_core::models::registry::{defaults as core_defaults, keys};
use roci_core::settings::{default_models, general, integrations, notification_prefs, storage as storage_settings};

use super::{CaptureSource, convert_all};

// ── General ──

/// When a recording is transcribed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Transcribe {
    /// While recording, then from the in-call transcript.
    Live,
    /// As soon as it stops.
    After,
    /// Only when asked.
    Manual,
}

impl From<general::Transcribe> for Transcribe {
    fn from(when: general::Transcribe) -> Self {
        match when {
            general::Transcribe::Live => Self::Live,
            general::Transcribe::After => Self::After,
            general::Transcribe::Manual => Self::Manual,
        }
    }
}

impl From<Transcribe> for general::Transcribe {
    fn from(when: Transcribe) -> Self {
        match when {
            Transcribe::Live => Self::Live,
            Transcribe::After => Self::After,
            Transcribe::Manual => Self::Manual,
        }
    }
}

/// Settings › General.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GeneralSettings {
    pub hide_tool_calls: bool,
    pub show_model_avatars: bool,
    pub capture_source: CaptureSource,
    pub transcribe: Transcribe,
    /// Imports processed at once (1: one at a time).
    pub imports_at_once: u32,
    /// The most `imports_at_once` may be.
    pub max_imports_at_once: u32,
    pub refine_search: bool,
    /// Minutes with nothing heard before the recording check asks; None is Off.
    pub silence_check_minutes: Option<u8>,
    /// The minutes the recording check offers (Off is None, besides these).
    pub silence_check_options: Vec<u8>,
    /// Minutes the check waits for an answer before it stops the recording and saves it for later.
    pub silence_answer_minutes: u8,
    /// The first-run setup was finished or skipped.
    pub onboarded: bool,
}

impl From<general::GeneralSettings> for GeneralSettings {
    fn from(settings: general::GeneralSettings) -> Self {
        Self {
            hide_tool_calls: settings.hide_tool_calls,
            show_model_avatars: settings.show_model_avatars,
            capture_source: settings.capture_source.into(),
            transcribe: settings.transcribe.into(),
            imports_at_once: settings.imports_at_once(),
            max_imports_at_once: general::MAX_IMPORTS_AT_ONCE,
            refine_search: settings.refine_search,
            silence_check_minutes: settings.silence_check_minutes,
            silence_check_options: general::SILENCE_CHECK_OPTIONS.to_vec(),
            silence_answer_minutes: general::SILENCE_ANSWER_MINUTES,
            onboarded: settings.onboarded,
        }
    }
}

/// One change to Settings › General.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GeneralChange {
    SetHideToolCalls {
        on: bool,
    },
    SetShowModelAvatars {
        on: bool,
    },
    SetCaptureSource {
        source: CaptureSource,
    },
    SetTranscribe {
        when: Transcribe,
    },
    /// 1 to `max_imports_at_once`.
    SetImportsAtOnce {
        count: u32,
    },
    SetRefineSearch {
        on: bool,
    },
    /// One of the check's minutes options, or None for Off.
    SetSilenceCheckMinutes {
        minutes: Option<u8>,
    },
    SetOnboarded {
        done: bool,
    },
}

impl From<GeneralChange> for general::GeneralChange {
    fn from(change: GeneralChange) -> Self {
        match change {
            GeneralChange::SetHideToolCalls { on } => Self::SetHideToolCalls(on),
            GeneralChange::SetShowModelAvatars { on } => Self::SetShowModelAvatars(on),
            GeneralChange::SetCaptureSource { source } => Self::SetCaptureSource(source.into()),
            GeneralChange::SetTranscribe { when } => Self::SetTranscribe(when.into()),
            GeneralChange::SetImportsAtOnce { count } => Self::SetImportsAtOnce(count),
            GeneralChange::SetRefineSearch { on } => Self::SetRefineSearch(on),
            GeneralChange::SetSilenceCheckMinutes { minutes } => Self::SetSilenceCheckMinutes(minutes),
            GeneralChange::SetOnboarded { done } => Self::SetOnboarded(done),
        }
    }
}

// ── Default Models ──

/// A model by provider and id.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ModelRef {
    pub provider: String,
    pub model: String,
}

impl From<keys::ModelRef> for ModelRef {
    fn from(model: keys::ModelRef) -> Self {
        Self {
            provider: model.provider,
            model: model.model,
        }
    }
}

impl From<ModelRef> for keys::ModelRef {
    fn from(model: ModelRef) -> Self {
        Self::new(model.provider, model.model)
    }
}

/// A Default Models row: the job a model is chosen for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ModelChoiceJob {
    Chat,
    Summary,
    Transcription,
    Image,
    ReadAloud,
}

impl From<default_models::ModelChoiceJob> for ModelChoiceJob {
    fn from(job: default_models::ModelChoiceJob) -> Self {
        use default_models::ModelChoiceJob as Core;
        match job {
            Core::Chat => Self::Chat,
            Core::Summary => Self::Summary,
            Core::Transcription => Self::Transcription,
            Core::Image => Self::Image,
            Core::ReadAloud => Self::ReadAloud,
        }
    }
}

impl From<ModelChoiceJob> for default_models::ModelChoiceJob {
    fn from(job: ModelChoiceJob) -> Self {
        match job {
            ModelChoiceJob::Chat => Self::Chat,
            ModelChoiceJob::Summary => Self::Summary,
            ModelChoiceJob::Transcription => Self::Transcription,
            ModelChoiceJob::Image => Self::Image,
            ModelChoiceJob::ReadAloud => Self::ReadAloud,
        }
    }
}

/// What reads replies aloud.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum ReadAloudEngine {
    SystemVoices,
    /// A downloaded voice model, by id.
    Model {
        id: String,
    },
}

impl From<default_models::ReadAloudEngine> for ReadAloudEngine {
    fn from(engine: default_models::ReadAloudEngine) -> Self {
        match engine {
            default_models::ReadAloudEngine::SystemVoices => Self::SystemVoices,
            default_models::ReadAloudEngine::Model { id } => Self::Model { id },
        }
    }
}

impl From<ReadAloudEngine> for default_models::ReadAloudEngine {
    fn from(engine: ReadAloudEngine) -> Self {
        match engine {
            ReadAloudEngine::SystemVoices => Self::SystemVoices,
            ReadAloudEngine::Model { id } => Self::Model { id },
        }
    }
}

/// Read aloud's engine and voice (none: the engine's default).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ReadAloud {
    pub engine: ReadAloudEngine,
    pub voice: Option<String>,
    pub word_timings: WordTimings,
}

/// Highlight each word: whether it's on, and whether a downloaded on-device speech model can do it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct WordTimings {
    pub on: bool,
    pub available: bool,
}

impl From<default_models::ReadAloud> for ReadAloud {
    fn from(read_aloud: default_models::ReadAloud) -> Self {
        Self {
            engine: read_aloud.engine.into(),
            voice: read_aloud.voice,
            word_timings: WordTimings {
                on: read_aloud.word_timings.on,
                available: read_aloud.word_timings.available,
            },
        }
    }
}

/// The composer's Tools picker.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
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
    /// MCP tools switched off, by their tool key.
    pub disabled_mcp_tools: Vec<String>,
}

impl From<default_models::ChatTools> for ChatTools {
    fn from(tools: default_models::ChatTools) -> Self {
        Self {
            meeting_tools: tools.meeting_tools,
            todos: tools.todos,
            image_generation: tools.image_generation,
            audio_generation: tools.audio_generation,
            result_views: tools.result_views,
            artifacts: tools.artifacts,
            web_search: tools.web_search,
            apple_notes: tools.apple_notes,
            apple_calendar: tools.apple_calendar,
            settings: tools.settings,
            skills: tools.skills,
            disabled_mcp_tools: tools.disabled_mcp_tools,
        }
    }
}

/// One of the Tools picker's built-in switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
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

impl From<ChatTool> for default_models::ChatTool {
    fn from(tool: ChatTool) -> Self {
        match tool {
            ChatTool::MeetingTools => Self::MeetingTools,
            ChatTool::Todos => Self::Todos,
            ChatTool::ImageGeneration => Self::ImageGeneration,
            ChatTool::AudioGeneration => Self::AudioGeneration,
            ChatTool::ResultViews => Self::ResultViews,
            ChatTool::Artifacts => Self::Artifacts,
            ChatTool::WebSearch => Self::WebSearch,
            ChatTool::AppleNotes => Self::AppleNotes,
            ChatTool::AppleCalendar => Self::AppleCalendar,
            ChatTool::Settings => Self::Settings,
            ChatTool::Skills => Self::Skills,
        }
    }
}

/// Settings › Default Models.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DefaultModels {
    /// The chat model's key (`provider::model`); empty: none chosen.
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

impl From<default_models::DefaultModels> for DefaultModels {
    fn from(models: default_models::DefaultModels) -> Self {
        Self {
            chat_model: models.chat_model,
            analyze_model: models.analyze_model,
            summary_model: models.summary_model,
            transcription: models.transcription.map(Into::into),
            image: models.image.map(Into::into),
            read_aloud: models.read_aloud.into(),
            chat_titles: models.chat_titles,
            follow_ups: models.follow_ups,
            chat_tools: models.chat_tools.into(),
        }
    }
}

/// One change to Settings › Default Models.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum DefaultModelsChange {
    SetChatModel {
        key: String,
    },
    /// Empty: summaries run on the chat model.
    SetAnalyzeModel {
        key: String,
    },
    /// Apple Speech turns the Apple Intelligence integration on too.
    SetTranscriptionModel {
        model: Option<ModelRef>,
    },
    SetImageModel {
        model: Option<ModelRef>,
    },
    /// A new engine starts on its default voice.
    SetReadAloudEngine {
        engine: ReadAloudEngine,
    },
    SetReadAloudVoice {
        voice: Option<String>,
    },
    SetReadAloudWordTimings {
        on: bool,
    },
    SetChatTitles {
        on: bool,
    },
    SetFollowUps {
        on: bool,
    },
    SetChatTool {
        tool: ChatTool,
        on: bool,
    },
    SetMcpTools {
        keys: Vec<String>,
        on: bool,
    },
}

impl From<DefaultModelsChange> for default_models::DefaultModelsChange {
    fn from(change: DefaultModelsChange) -> Self {
        match change {
            DefaultModelsChange::SetChatModel { key } => Self::SetChatModel(key),
            DefaultModelsChange::SetAnalyzeModel { key } => Self::SetAnalyzeModel(key),
            DefaultModelsChange::SetTranscriptionModel { model } => Self::SetTranscriptionModel(model.map(Into::into)),
            DefaultModelsChange::SetImageModel { model } => Self::SetImageModel(model.map(Into::into)),
            DefaultModelsChange::SetReadAloudEngine { engine } => Self::SetReadAloudEngine(engine.into()),
            DefaultModelsChange::SetReadAloudVoice { voice } => Self::SetReadAloudVoice(voice),
            DefaultModelsChange::SetReadAloudWordTimings { on } => Self::SetReadAloudWordTimings(on),
            DefaultModelsChange::SetChatTitles { on } => Self::SetChatTitles(on),
            DefaultModelsChange::SetFollowUps { on } => Self::SetFollowUps(on),
            DefaultModelsChange::SetChatTool { tool, on } => Self::SetChatTool { tool: tool.into(), on },
            DefaultModelsChange::SetMcpTools { keys, on } => Self::SetMcpTools { keys, on },
        }
    }
}

/// This device's default sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum OnDeviceSet {
    /// English and European languages.
    Western,
    /// Indian languages.
    Indic,
}

impl From<OnDeviceSet> for core_defaults::OnDeviceSet {
    fn from(set: OnDeviceSet) -> Self {
        match set {
            OnDeviceSet::Western => Self::Western,
            OnDeviceSet::Indic => Self::Indic,
        }
    }
}

// ── Notifications ──

/// A kind of notification the user can switch off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum NotificationKind {
    MeetingReminders,
    DetectedCalls,
    RecordingReady,
    HexImports,
    ModelDownloads,
    ChatReplies,
    TodoReminders,
    Dictations,
    RoutineResults,
}

impl From<notification_prefs::NotificationKind> for NotificationKind {
    fn from(kind: notification_prefs::NotificationKind) -> Self {
        use notification_prefs::NotificationKind as Core;
        match kind {
            Core::MeetingReminders => Self::MeetingReminders,
            Core::DetectedCalls => Self::DetectedCalls,
            Core::RecordingReady => Self::RecordingReady,
            Core::HexImports => Self::HexImports,
            Core::ModelDownloads => Self::ModelDownloads,
            Core::ChatReplies => Self::ChatReplies,
            Core::TodoReminders => Self::TodoReminders,
            Core::Dictations => Self::Dictations,
            Core::RoutineResults => Self::RoutineResults,
        }
    }
}

impl From<NotificationKind> for notification_prefs::NotificationKind {
    fn from(kind: NotificationKind) -> Self {
        match kind {
            NotificationKind::MeetingReminders => Self::MeetingReminders,
            NotificationKind::DetectedCalls => Self::DetectedCalls,
            NotificationKind::RecordingReady => Self::RecordingReady,
            NotificationKind::HexImports => Self::HexImports,
            NotificationKind::ModelDownloads => Self::ModelDownloads,
            NotificationKind::ChatReplies => Self::ChatReplies,
            NotificationKind::TodoReminders => Self::TodoReminders,
            NotificationKind::Dictations => Self::Dictations,
            NotificationKind::RoutineResults => Self::RoutineResults,
        }
    }
}

/// Each kind's switch, and how long before a meeting its reminder shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct NotificationPrefs {
    pub meeting_reminders: bool,
    pub detected_calls: bool,
    pub recording_ready: bool,
    pub hex_imports: bool,
    pub model_downloads: bool,
    pub chat_replies: bool,
    pub todo_reminders: bool,
    pub dictations: bool,
    pub routine_results: bool,
    pub meeting_lead_minutes: u32,
}

impl From<notification_prefs::NotificationPrefs> for NotificationPrefs {
    fn from(prefs: notification_prefs::NotificationPrefs) -> Self {
        Self {
            meeting_reminders: prefs.meeting_reminders,
            detected_calls: prefs.detected_calls,
            recording_ready: prefs.recording_ready,
            hex_imports: prefs.hex_imports,
            model_downloads: prefs.model_downloads,
            chat_replies: prefs.chat_replies,
            todo_reminders: prefs.todo_reminders,
            dictations: prefs.dictations,
            routine_results: prefs.routine_results,
            meeting_lead_minutes: prefs.meeting_lead_minutes,
        }
    }
}

/// A kind, and whether this device sends it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct NotificationKindOffer {
    pub kind: NotificationKind,
    pub available: bool,
}

/// Settings › Notifications: the switches, the kinds in their order with availability, the lead times offered.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct NotificationSettings {
    pub prefs: NotificationPrefs,
    pub kinds: Vec<NotificationKindOffer>,
    pub meeting_lead_minutes_options: Vec<u32>,
}

impl From<roci_api::NotificationSettings> for NotificationSettings {
    fn from(settings: roci_api::NotificationSettings) -> Self {
        Self {
            prefs: settings.prefs.into(),
            kinds: settings
                .kinds
                .into_iter()
                .map(|offer| NotificationKindOffer {
                    kind: offer.kind.into(),
                    available: offer.available,
                })
                .collect(),
            meeting_lead_minutes_options: settings.meeting_lead_minutes_options,
        }
    }
}

/// One change to Settings › Notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum NotificationsChange {
    SetKind {
        kind: NotificationKind,
        on: bool,
    },
    /// One of `meeting_lead_minutes_options`.
    SetMeetingLeadMinutes {
        minutes: u32,
    },
}

impl From<NotificationsChange> for notification_prefs::NotificationsChange {
    fn from(change: NotificationsChange) -> Self {
        match change {
            NotificationsChange::SetKind { kind, on } => Self::SetKind { kind: kind.into(), on },
            NotificationsChange::SetMeetingLeadMinutes { minutes } => Self::SetMeetingLeadMinutes(minutes),
        }
    }
}

// ── Integrations ──

/// Each integration with a switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum IntegrationKind {
    AppleIntelligence,
    Calendar,
    Reminders,
    AppleNotes,
    Spotlight,
    Hex,
}

impl From<integrations::IntegrationKind> for IntegrationKind {
    fn from(kind: integrations::IntegrationKind) -> Self {
        use integrations::IntegrationKind as Core;
        match kind {
            Core::AppleIntelligence => Self::AppleIntelligence,
            Core::Calendar => Self::Calendar,
            Core::Reminders => Self::Reminders,
            Core::AppleNotes => Self::AppleNotes,
            Core::Spotlight => Self::Spotlight,
            Core::Hex => Self::Hex,
        }
    }
}

impl From<IntegrationKind> for integrations::IntegrationKind {
    fn from(kind: IntegrationKind) -> Self {
        match kind {
            IntegrationKind::AppleIntelligence => Self::AppleIntelligence,
            IntegrationKind::Calendar => Self::Calendar,
            IntegrationKind::Reminders => Self::Reminders,
            IntegrationKind::AppleNotes => Self::AppleNotes,
            IntegrationKind::Spotlight => Self::Spotlight,
            IntegrationKind::Hex => Self::Hex,
        }
    }
}

/// An integration's switch and the fields some carry.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct IntegrationSetting {
    pub enabled: bool,
    /// Apple Notes: Unix ms it was turned on.
    pub since: Option<i64>,
    /// Reminders: the list synced with.
    pub list_id: Option<String>,
}

impl From<integrations::IntegrationSetting> for IntegrationSetting {
    fn from(setting: integrations::IntegrationSetting) -> Self {
        Self {
            enabled: setting.enabled,
            since: setting.since,
            list_id: setting.list_id,
        }
    }
}

/// One change to an integration.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum IntegrationChange {
    /// Turning Apple Notes on also saves when.
    SetEnabled {
        on: bool,
    },
    SetListId {
        list_id: Option<String>,
    },
}

impl From<IntegrationChange> for integrations::IntegrationChange {
    fn from(change: IntegrationChange) -> Self {
        match change {
            IntegrationChange::SetEnabled { on } => Self::SetEnabled(on),
            IntegrationChange::SetListId { list_id } => Self::SetListId(list_id),
        }
    }
}

// ── Storage ──

/// Settings › Storage, as it shows.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct StorageSettings {
    pub data_folder: String,
    pub retention: Vec<RetentionRow>,
    /// The periods offered, in days; none is Forever.
    pub retention_days_options: Vec<u32>,
    pub database_bytes: u64,
    pub cache_bytes: u64,
    pub models_bytes: u64,
    pub total_bytes: u64,
    pub index: Vec<IndexRow>,
}

impl From<roci_api::StorageSettings> for StorageSettings {
    fn from(settings: roci_api::StorageSettings) -> Self {
        Self {
            data_folder: settings.data_folder,
            retention: settings
                .retention
                .into_iter()
                .map(|row| RetentionRow {
                    class: row.class.into(),
                    days: row.days,
                    count: row.count,
                    bytes: row.bytes,
                    shorter_days: row.shorter_days,
                })
                .collect(),
            retention_days_options: settings.retention_days_options,
            database_bytes: settings.database_bytes,
            cache_bytes: settings.cache_bytes,
            models_bytes: settings.models_bytes,
            total_bytes: settings.total_bytes,
            index: settings
                .index
                .into_iter()
                .map(|row| IndexRow {
                    meetings: row.meetings,
                    indexed: row.indexed,
                    total: row.total,
                    pieces: row.pieces,
                    synced: row.synced,
                })
                .collect(),
        }
    }
}

/// One class's keeping period (None: forever) and what it holds now.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RetentionRow {
    pub class: RetentionClass,
    pub days: Option<u32>,
    pub count: u64,
    /// The files' size, for recordings and images.
    pub bytes: Option<u64>,
    /// The offered periods that would remove items now (the app asks first).
    pub shorter_days: Vec<u32>,
}

/// What the search index holds for meetings (`meetings`) or chats.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct IndexRow {
    pub meetings: bool,
    pub indexed: u64,
    pub total: u64,
    pub pieces: u64,
    pub synced: bool,
}

/// What the user sets a keeping period for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum RetentionClass {
    Meetings,
    Recordings,
    Chats,
    Images,
    Dictations,
}

impl From<storage_settings::RetentionClass> for RetentionClass {
    fn from(class: storage_settings::RetentionClass) -> Self {
        use storage_settings::RetentionClass as C;
        match class {
            C::Meetings => Self::Meetings,
            C::Recordings => Self::Recordings,
            C::Chats => Self::Chats,
            C::Images => Self::Images,
            C::Dictations => Self::Dictations,
        }
    }
}

impl From<RetentionClass> for storage_settings::RetentionClass {
    fn from(class: RetentionClass) -> Self {
        match class {
            RetentionClass::Meetings => Self::Meetings,
            RetentionClass::Recordings => Self::Recordings,
            RetentionClass::Chats => Self::Chats,
            RetentionClass::Images => Self::Images,
            RetentionClass::Dictations => Self::Dictations,
        }
    }
}

/// One change to How Long to Keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum StorageChange {
    /// nil: forever.
    SetRetention { class: RetentionClass, days: Option<u32> },
}

impl From<StorageChange> for storage_settings::StorageChange {
    fn from(change: StorageChange) -> Self {
        match change {
            StorageChange::SetRetention { class, days } => Self::SetRetention {
                class: class.into(),
                days,
            },
        }
    }
}

/// Whether Hex is running, and its models.
#[derive(Debug, Clone, uniffi::Record)]
pub struct HexStatus {
    pub running: bool,
    pub models: Vec<HexModel>,
}

impl From<hex::HexStatus> for HexStatus {
    fn from(status: hex::HexStatus) -> Self {
        Self {
            running: status.running,
            models: convert_all(status.models),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct HexModel {
    pub id: String,
    pub name: String,
    pub installed: bool,
}

impl From<hex::HexModel> for HexModel {
    fn from(model: hex::HexModel) -> Self {
        Self {
            id: model.id,
            name: model.name,
            installed: model.installed,
        }
    }
}

/// Which features run here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct Capabilities {
    /// Apple's on-device model (FoundationModels) for chat and summaries.
    pub apple_on_device_model: bool,
    /// Apple speech (SpeechAnalyzer) for transcription.
    pub apple_speech: bool,
    /// Voice conversations: sound both ways, with Roci taken out of the microphone.
    pub voice_conversation: bool,
    /// PDFs are read for search.
    pub document_reader: bool,
    /// Calendar events.
    pub calendar: bool,
    /// System notifications.
    pub notifications: bool,
    /// Calls are detected.
    pub call_detection: bool,
    /// The app ships llama-server.
    pub llama_server: bool,
    /// Search's local embedding model is downloaded.
    pub local_embedding_model: bool,
    /// The system's audio can be recorded beside the microphone.
    pub system_audio: bool,
    /// MCP servers and coding-agent registrations.
    pub mcp: bool,
}

impl From<roci_api::Capabilities> for Capabilities {
    fn from(capabilities: roci_api::Capabilities) -> Self {
        Self {
            apple_on_device_model: capabilities.apple_on_device_model,
            apple_speech: capabilities.apple_speech,
            voice_conversation: capabilities.voice_conversation,
            document_reader: capabilities.document_reader,
            calendar: capabilities.calendar,
            notifications: capabilities.notifications,
            call_detection: capabilities.call_detection,
            llama_server: capabilities.llama_server,
            local_embedding_model: capabilities.local_embedding_model,
            system_audio: capabilities.system_audio,
            mcp: capabilities.mcp,
        }
    }
}

/// A setting's key, as `SettingChanged` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum SettingKey {
    ChatModel,
    AnalyzeModel,
    TranscriptionProvider,
    TranscriptionModel,
    ImageProvider,
    ImageModel,
    ReadAloudEngine,
    ReadAloudVoice,
    ReadAloudWordTimings,
    ChatTitles,
    FollowUps,
    RefineSearch,
    ChatTools,
    HideToolCalls,
    ShowModelAvatars,
    DefaultAudioSource,
    LiveTranscription,
    AutoTranscribe,
    JobProcessing,
    ModelIdleMinutes,
    OnDeviceEngine,
    ModelDirectory,
    AppleIntelligenceIntegration,
    CalendarIntegration,
    RemindersIntegration,
    AppleNotesIntegration,
    SpotlightIntegration,
    HexIntegration,
    Notifications,
    Personalization,
    StorageRetention,
    Onboarding,
    Haptics,
    SilenceCheckMinutes,
    Routines,
    PdfMarkup,
}

impl From<roci_core::settings::SettingKey> for SettingKey {
    fn from(key: roci_core::settings::SettingKey) -> Self {
        use roci_core::settings::SettingKey as K;
        match key {
            K::ChatModel => Self::ChatModel,
            K::AnalyzeModel => Self::AnalyzeModel,
            K::TranscriptionProvider => Self::TranscriptionProvider,
            K::TranscriptionModel => Self::TranscriptionModel,
            K::ImageProvider => Self::ImageProvider,
            K::ImageModel => Self::ImageModel,
            K::ReadAloudEngine => Self::ReadAloudEngine,
            K::ReadAloudVoice => Self::ReadAloudVoice,
            K::ReadAloudWordTimings => Self::ReadAloudWordTimings,
            K::ChatTitles => Self::ChatTitles,
            K::FollowUps => Self::FollowUps,
            K::RefineSearch => Self::RefineSearch,
            K::ChatTools => Self::ChatTools,
            K::HideToolCalls => Self::HideToolCalls,
            K::ShowModelAvatars => Self::ShowModelAvatars,
            K::DefaultAudioSource => Self::DefaultAudioSource,
            K::LiveTranscription => Self::LiveTranscription,
            K::AutoTranscribe => Self::AutoTranscribe,
            K::JobProcessing => Self::JobProcessing,
            K::ModelIdleMinutes => Self::ModelIdleMinutes,
            K::OnDeviceEngine => Self::OnDeviceEngine,
            K::ModelDirectory => Self::ModelDirectory,
            K::AppleIntelligenceIntegration => Self::AppleIntelligenceIntegration,
            K::CalendarIntegration => Self::CalendarIntegration,
            K::RemindersIntegration => Self::RemindersIntegration,
            K::AppleNotesIntegration => Self::AppleNotesIntegration,
            K::SpotlightIntegration => Self::SpotlightIntegration,
            K::HexIntegration => Self::HexIntegration,
            K::Notifications => Self::Notifications,
            K::Personalization => Self::Personalization,
            K::StorageRetention => Self::StorageRetention,
            K::Onboarding => Self::Onboarding,
            K::Haptics => Self::Haptics,
            K::SilenceCheckMinutes => Self::SilenceCheckMinutes,
            K::Routines => Self::Routines,
            K::PdfMarkup => Self::PdfMarkup,
        }
    }
}

/// Where a set's models run, in the screen's order: a cloud provider, a server running here, this Mac's own models.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum SetGroup {
    Cloud,
    Local,
    OnDevice,
}

impl From<roci_api::SetGroup> for SetGroup {
    fn from(group: roci_api::SetGroup) -> Self {
        match group {
            roci_api::SetGroup::Cloud => Self::Cloud,
            roci_api::SetGroup::Local => Self::Local,
            roci_api::SetGroup::OnDevice => Self::OnDevice,
        }
    }
}

/// A set of default models the user can apply in one step (Default Models › Set up).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DefaultSetRow {
    pub provider: String,
    /// The provider's name; this device's sets are worded by the app from `set`.
    pub title: String,
    pub set: Option<OnDeviceSet>,
    pub group: SetGroup,
    /// A cloud provider with no API key yet.
    pub needs_key: bool,
    /// The settings hold it now.
    pub in_use: bool,
    /// One of this device's models in it isn't downloaded yet.
    pub needs_download: bool,
    pub chat: Option<String>,
    pub transcription: Option<String>,
    pub read_aloud: Option<String>,
    pub images: Option<String>,
}

impl From<roci_api::DefaultSetRow> for DefaultSetRow {
    fn from(row: roci_api::DefaultSetRow) -> Self {
        Self {
            provider: row.provider,
            title: row.title,
            set: row.set.map(Into::into),
            group: row.group.into(),
            needs_key: row.needs_key,
            in_use: row.in_use,
            needs_download: row.needs_download,
            chat: row.chat,
            transcription: row.transcription,
            read_aloud: row.read_aloud,
            images: row.images,
        }
    }
}

/// A set's page: each job's model, a default gone from the provider, and the provider's own models for the job.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DefaultSetReview {
    pub jobs: Vec<JobReview>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct JobReview {
    pub job: ModelChoiceJob,
    pub model: Option<String>,
    pub name: Option<String>,
    /// The default's id when the provider no longer lists it.
    pub gone: Option<String>,
    pub options: Vec<JobOption>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct JobOption {
    pub id: String,
    pub name: String,
}

/// The user's pick for one job of a set, in place of its default.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct JobChoice {
    pub job: ModelChoiceJob,
    pub model: String,
}

impl From<roci_api::DefaultSetReview> for DefaultSetReview {
    fn from(review: roci_api::DefaultSetReview) -> Self {
        Self {
            jobs: review
                .jobs
                .into_iter()
                .map(|job| JobReview {
                    job: job.job.into(),
                    model: job.model,
                    name: job.name,
                    gone: job.gone,
                    options: job
                        .options
                        .into_iter()
                        .map(|o| JobOption { id: o.id, name: o.name })
                        .collect(),
                })
                .collect(),
        }
    }
}

impl From<JobChoice> for roci_api::JobChoice {
    fn from(choice: JobChoice) -> Self {
        Self {
            job: choice.job.into(),
            model: choice.model,
        }
    }
}

impl From<core_defaults::OnDeviceSet> for OnDeviceSet {
    fn from(set: core_defaults::OnDeviceSet) -> Self {
        match set {
            core_defaults::OnDeviceSet::Western => Self::Western,
            core_defaults::OnDeviceSet::Indic => Self::Indic,
        }
    }
}

/// What one of the app's links asks for.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum UrlAction {
    Record,
    Stop,
    Show,
    Settings,
    Ask { question: String },
    Meeting { id: String },
}

impl From<roci_core::integrations::url_actions::UrlAction> for UrlAction {
    fn from(action: roci_core::integrations::url_actions::UrlAction) -> Self {
        use roci_core::integrations::url_actions::UrlAction as A;
        match action {
            A::Record => Self::Record,
            A::Stop => Self::Stop,
            A::Show => Self::Show,
            A::Settings => Self::Settings,
            A::Ask { question } => Self::Ask { question },
            A::Meeting { id } => Self::Meeting { id },
        }
    }
}

/// What the Hex meeting watcher is doing, for the Hex row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum HexWatchState {
    /// New meetings arrive as they finish.
    Live,
    /// Hex runs, but its Labs › "Meeting finished event" is off.
    LabsOff,
    /// Hex isn't running; waiting for it.
    Waiting,
}

impl From<roci_core::integrations::hex::HexWatchState> for HexWatchState {
    fn from(state: roci_core::integrations::hex::HexWatchState) -> Self {
        use roci_core::integrations::hex::HexWatchState as S;
        match state {
            S::Live => Self::Live,
            S::LabsOff => Self::LabsOff,
            S::Waiting => Self::Waiting,
        }
    }
}

/// The Hex row's state: the meeting watcher, and the last catch-up.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct HexSyncState {
    /// None until the watcher reports (the switch is off, or it is starting).
    pub watch: Option<HexWatchState>,
    pub syncing: bool,
    pub last_synced_at: Option<i64>,
    /// Meetings the last catch-up couldn't import; the next one tries them again.
    pub failed: u32,
    /// Why the last catch-up didn't run.
    pub error: Option<String>,
}

impl From<roci_api::HexSyncState> for HexSyncState {
    fn from(state: roci_api::HexSyncState) -> Self {
        Self {
            watch: state.watch.map(Into::into),
            syncing: state.syncing,
            last_synced_at: state.last_synced_at,
            failed: state.failed,
            error: state.error,
        }
    }
}

/// A note as Apple Notes has it.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AppleNote {
    pub id: String,
    pub title: String,
    /// Its words, without formatting.
    pub text: String,
}

impl From<AppleNote> for apple_notes::Note {
    fn from(note: AppleNote) -> Self {
        Self {
            id: note.id,
            title: note.title,
            text: note.text,
        }
    }
}

/// How a meeting's note is worded, in the user's language and locale.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct NoteWording {
    pub headings: NoteHeadings,
    /// The meeting's date and time.
    pub date: String,
    /// The link back to the meeting, as Markdown.
    pub open_link: String,
}

impl From<NoteWording> for apple_notes::NoteWording {
    fn from(wording: NoteWording) -> Self {
        Self {
            headings: wording.headings.into(),
            date: wording.date,
            open_link: wording.open_link,
        }
    }
}

/// One occurrence of a saved event, when it is now (Unix ms).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Occurrence {
    pub event_id: String,
    pub start_ms: i64,
    pub end_ms: i64,
}

impl From<calendar::Occurrence> for Occurrence {
    fn from(occurrence: calendar::Occurrence) -> Self {
        Self {
            event_id: occurrence.event_id,
            start_ms: occurrence.start_ms,
            end_ms: occurrence.end_ms,
        }
    }
}

/// An event to add or change, whole: what it will be.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EventDraft {
    /// The occurrence it changes; None for a new event.
    pub original: Option<Occurrence>,
    pub title: String,
    /// Unix ms; an all-day event's are its first and last days' starts.
    pub start_ms: i64,
    pub end_ms: i64,
    pub is_all_day: bool,
    pub location: Option<String>,
    pub notes: Option<String>,
    /// The calendar a new event goes to (None: the user's default), or the one it is in.
    pub calendar_name: Option<String>,
}

impl From<calendar::EventDraft> for EventDraft {
    fn from(draft: calendar::EventDraft) -> Self {
        Self {
            original: draft.original.map(Into::into),
            title: draft.title,
            start_ms: draft.start_ms,
            end_ms: draft.end_ms,
            is_all_day: draft.is_all_day,
            location: draft.location,
            notes: draft.notes,
            calendar_name: draft.calendar_name,
        }
    }
}

/// A reminder the app found in the Reminders list.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FoundReminder {
    pub reminder_id: String,
    pub url: Option<String>,
    pub title: String,
    pub due: Option<TodoDue>,
    pub completed: bool,
}

impl From<FoundReminder> for core_reminders::FoundReminder {
    fn from(found: FoundReminder) -> Self {
        Self {
            reminder_id: found.reminder_id,
            url: found.url,
            title: found.title,
            due: found.due.map(Into::into),
            completed: found.completed,
        }
    }
}

/// When a to-do is due: its day, and its local time when one was set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct TodoDue {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub time: Option<DueTime>,
}

/// A due date's time of day, local.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct DueTime {
    pub hour: u32,
    pub minute: u32,
}

impl From<TodoDue> for core_due::TodoDue {
    fn from(due: TodoDue) -> Self {
        Self {
            year: due.year,
            month: due.month,
            day: due.day,
            time: due.time.map(|time| core_due::DueTime {
                hour: time.hour,
                minute: time.minute,
            }),
        }
    }
}

impl From<core_due::TodoDue> for TodoDue {
    fn from(due: core_due::TodoDue) -> Self {
        Self {
            year: due.year,
            month: due.month,
            day: due.day,
            time: due.time.map(|time| DueTime {
                hour: time.hour,
                minute: time.minute,
            }),
        }
    }
}

/// A reminder to create (no `reminder_id`) or update.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ReminderWrite {
    pub todo_id: String,
    pub reminder_id: Option<String>,
    pub title: String,
    /// The meeting the to-do came from; the app words the reminder's notes (on creation).
    pub meeting_title: Option<String>,
    pub url: String,
    pub due: Option<TodoDue>,
    pub completed: bool,
}

impl From<core_reminders::ReminderWrite> for ReminderWrite {
    fn from(write: core_reminders::ReminderWrite) -> Self {
        Self {
            todo_id: write.todo_id,
            reminder_id: write.reminder_id,
            title: write.title,
            meeting_title: write.meeting_title,
            url: write.url,
            due: write.due.map(Into::into),
            completed: write.completed,
        }
    }
}

impl From<ReminderWrite> for core_reminders::ReminderWrite {
    fn from(write: ReminderWrite) -> Self {
        Self {
            todo_id: write.todo_id,
            reminder_id: write.reminder_id,
            title: write.title,
            meeting_title: write.meeting_title,
            url: write.url,
            due: write.due.map(Into::into),
            completed: write.completed,
        }
    }
}

/// What the app does to the Reminders list: the writes, then the deletes (reminder ids).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RemindersPlan {
    pub list_id: String,
    pub writes: Vec<ReminderWrite>,
    pub deletes: Vec<String>,
}

impl From<core_reminders::RemindersPlan> for RemindersPlan {
    fn from(plan: core_reminders::RemindersPlan) -> Self {
        Self {
            list_id: plan.list_id,
            writes: plan.writes.into_iter().map(Into::into).collect(),
            deletes: plan.deletes,
        }
    }
}

/// Which documented link it is (Swift words each).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum UrlActionKind {
    Record,
    Stop,
    Ask,
    Meeting,
    Show,
    Settings,
}

impl From<roci_core::integrations::url_actions::UrlActionKind> for UrlActionKind {
    fn from(kind: roci_core::integrations::url_actions::UrlActionKind) -> Self {
        use roci_core::integrations::url_actions::UrlActionKind as K;
        match kind {
            K::Record => Self::Record,
            K::Stop => Self::Stop,
            K::Ask => Self::Ask,
            K::Meeting => Self::Meeting,
            K::Show => Self::Show,
            K::Settings => Self::Settings,
        }
    }
}

/// One documented link.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct UrlActionLink {
    pub kind: UrlActionKind,
    pub link: String,
}

/// A meeting's section headings (Apple Notes, Copy and Export), in the user's language.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct NoteHeadings {
    pub summary: String,
    pub key_points: String,
    pub decisions: String,
    pub action_items: String,
    pub next_steps: String,
    pub chapters: String,
    pub transcript: String,
}

impl From<NoteHeadings> for roci_core::meetings::export::NoteHeadings {
    fn from(headings: NoteHeadings) -> Self {
        Self {
            summary: headings.summary,
            key_points: headings.key_points,
            decisions: headings.decisions,
            action_items: headings.action_items,
            next_steps: headings.next_steps,
            chapters: headings.chapters,
            transcript: headings.transcript,
        }
    }
}
