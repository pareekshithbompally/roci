//! Settings (each area a typed record, changed by its typed change), storage, Hex, and which features run here.

use serde::{Deserialize, Serialize};

use crate::CaptureSource;

// ── General ──

/// When a recording is transcribed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum Transcribe {
    /// While recording, then from the in-call transcript.
    Live,
    /// As soon as it stops.
    After,
    /// Only when asked.
    Manual,
}

/// Settings › General.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct GeneralSettings {
    pub hide_tool_calls: bool,
    pub show_model_avatars: bool,
    /// The new chat page has no suggestion cards; false from a computer too old to say.
    #[serde(default)]
    pub hide_start_cards: bool,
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

/// One change to Settings › General.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum GeneralChange {
    SetHideToolCalls {
        on: bool,
    },
    SetShowModelAvatars {
        on: bool,
    },
    SetHideStartCards {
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

// ── Default Models ──

/// A model by provider and id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ModelRef {
    pub provider: String,
    pub model: String,
}

/// A Default Models row: the job a model is chosen for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ModelChoiceJob {
    Chat,
    Summary,
    Transcription,
    Image,
    ReadAloud,
}

/// What reads replies aloud.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ReadAloudEngine {
    SystemVoices,
    /// A downloaded voice model, by id.
    Model {
        id: String,
    },
}

/// Read aloud's engine and voice (none: the engine's default).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ReadAloud {
    pub engine: ReadAloudEngine,
    pub voice: Option<String>,
    pub word_timings: WordTimings,
}

/// Highlight each word: whether it's on, and whether a downloaded on-device speech model can do it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct WordTimings {
    pub on: bool,
    pub available: bool,
}

/// The composer's Tools picker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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

/// One of the Tools picker's built-in switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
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

/// Settings › Default Models.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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

/// One change to Settings › Default Models.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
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
    /// A voice is its engine's, so the two are saved together; no voice: the engine's default.
    SetReadAloud {
        engine: ReadAloudEngine,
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

/// This device's default sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum OnDeviceSet {
    /// English and European languages.
    Western,
    /// Indian languages.
    Indic,
}

// ── Notifications ──

/// A kind of notification the user can switch off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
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

/// Each kind's switch, and how long before a meeting its reminder shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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

/// A kind, and whether this device sends it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct NotificationKindOffer {
    pub kind: NotificationKind,
    pub available: bool,
}

/// Settings › Notifications: the switches, the kinds in their order with availability, the lead times offered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct NotificationSettings {
    pub prefs: NotificationPrefs,
    pub kinds: Vec<NotificationKindOffer>,
    pub meeting_lead_minutes_options: Vec<u32>,
}

/// One change to Settings › Notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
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

// ── Integrations ──

/// Each integration with a switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum IntegrationKind {
    AppleIntelligence,
    Calendar,
    Reminders,
    AppleNotes,
    Spotlight,
    Hex,
}

/// An integration's switch and the fields some carry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct IntegrationSetting {
    pub enabled: bool,
    /// Apple Notes: Unix ms it was turned on.
    pub since: Option<i64>,
    /// Reminders: the list synced with.
    pub list_id: Option<String>,
}

/// One change to an integration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum IntegrationChange {
    /// Turning Apple Notes on also saves when.
    SetEnabled {
        on: bool,
    },
    SetListId {
        list_id: Option<String>,
    },
}

// ── Storage ──

/// Settings › Storage, as it shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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

/// One class's keeping period (None: forever) and what it holds now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct IndexRow {
    pub meetings: bool,
    pub indexed: u64,
    pub total: u64,
    pub pieces: u64,
    pub synced: bool,
}

/// What the user sets a keeping period for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum RetentionClass {
    Meetings,
    Recordings,
    Chats,
    Images,
    Dictations,
}

/// One change to How Long to Keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum StorageChange {
    /// nil: forever.
    SetRetention { class: RetentionClass, days: Option<u32> },
}

/// Whether Hex is running, and its models.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct HexStatus {
    pub running: bool,
    pub models: Vec<HexModel>,
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct HexModel {
    pub id: String,
    pub name: String,
    pub installed: bool,
}

/// Which features run here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct Capabilities {
    /// Apple's on-device model (FoundationModels) for chat and summaries.
    pub apple_on_device_model: bool,
    /// Apple speech (SpeechAnalyzer) for transcription.
    pub apple_speech: bool,
    /// Voice conversations: sound both ways, with Roci taken out of the microphone.
    pub voice_conversation: bool,
    /// A paired device can talk and dictate through it. False from a computer too old to say, which must not be asked.
    #[serde(default)]
    pub device_sound: bool,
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

/// A setting's key, as `SettingChanged` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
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
    Pairing,
    MicSessionMinutes,
    HideStartCards,
}

/// Where a set's models run, in the screen's order: a cloud provider, a server running here, this Mac's own models.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum SetGroup {
    Cloud,
    Local,
    OnDevice,
}

/// A set of default models the user can apply in one step (Default Models › Set up).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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

/// A set's page: each job's model, a default gone from the provider, and the provider's own models for the job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct DefaultSetReview {
    pub jobs: Vec<JobReview>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct JobReview {
    pub job: ModelChoiceJob,
    pub model: Option<String>,
    pub name: Option<String>,
    /// The default's id when the provider no longer lists it.
    pub gone: Option<String>,
    pub options: Vec<JobOption>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct JobOption {
    pub id: String,
    pub name: String,
}

/// The user's pick for one job of a set, in place of its default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct JobChoice {
    pub job: ModelChoiceJob,
    pub model: String,
}

/// What one of the app's links asks for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum UrlAction {
    Record,
    Stop,
    Show,
    Settings,
    Ask { question: String },
    Meeting { id: String },
}

/// What the Hex meeting watcher is doing, for the Hex row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum HexWatchState {
    /// New meetings arrive as they finish.
    Live,
    /// Hex runs, but its Labs › "Meeting finished event" is off.
    LabsOff,
    /// Hex isn't running; waiting for it.
    Waiting,
}

/// The Hex row's state: the meeting watcher, and the last catch-up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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

/// A note as Apple Notes has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct AppleNote {
    pub id: String,
    pub title: String,
    /// Its words, without formatting.
    pub text: String,
}

/// How a meeting's note is worded, in the user's language and locale.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct NoteWording {
    pub headings: NoteHeadings,
    /// The meeting's date and time.
    pub date: String,
    /// The link back to the meeting, as Markdown.
    pub open_link: String,
}

/// One occurrence of a saved event, when it is now (Unix ms).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct Occurrence {
    pub event_id: String,
    pub start_ms: i64,
    pub end_ms: i64,
}

/// An event to add or change, whole: what it will be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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

/// A reminder the app found in the Reminders list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct FoundReminder {
    pub reminder_id: String,
    pub url: Option<String>,
    pub title: String,
    pub due: Option<TodoDue>,
    pub completed: bool,
}

/// When a to-do is due: its day, and its local time when one was set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct TodoDue {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub time: Option<DueTime>,
}

/// A due date's time of day, local.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct DueTime {
    pub hour: u32,
    pub minute: u32,
}

/// A reminder to create (no `reminder_id`) or update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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

/// What the app does to the Reminders list: the writes, then the deletes (reminder ids).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct RemindersPlan {
    pub list_id: String,
    pub writes: Vec<ReminderWrite>,
    pub deletes: Vec<String>,
}

/// Which documented link it is (Swift words each).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum UrlActionKind {
    Record,
    Stop,
    Ask,
    Meeting,
    Show,
    Settings,
}

/// One documented link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct UrlActionLink {
    pub kind: UrlActionKind,
    pub link: String,
}

/// A meeting's section headings (Apple Notes, Copy and Export), in the user's language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct NoteHeadings {
    pub summary: String,
    pub key_points: String,
    pub decisions: String,
    pub action_items: String,
    pub next_steps: String,
    pub chapters: String,
    pub transcript: String,
}
