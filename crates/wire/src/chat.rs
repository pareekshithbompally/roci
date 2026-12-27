//! Chat and events: a question, a reply's events, and everything the app hears without asking.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::{
    ApiError, CalendarEvent, ChatMessageView, EntityProfile, EventDraft, McpApprovalRequest, MeetingRef, RoutineDraft,
    SentReference, SettingKey, ToolActivity, ToolArgument, ToolCallPart,
};

/// A question to send.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct ChatInput {
    /// The chat it goes into; None starts a new one.
    pub session_id: Option<String>,
    pub text: String,
    /// A new chat's meeting (a chat opened from a meeting).
    pub meeting_id: Option<String>,
    /// What the question names with "@", and what Ask put beside it.
    pub references: Vec<SentReference>,
    /// A new chat's thinking level (a chat keeps the one it started with).
    pub reasoning_effort: ReasoningEffort,
    /// Runs the reply on the GGUF chat model at this path, in this process, instead of the chosen model.
    pub model_file: Option<String>,
    /// Files sent with the question.
    pub attachments: Vec<ChatAttachment>,
}

/// A file sent with a question.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct ChatAttachment {
    /// Where the file is now; it is copied in.
    pub path: String,
    pub media_type: String,
    pub filename: String,
    /// A document goes whole instead of being looked up as needed.
    pub send_whole: bool,
    /// Kept in Knowledge; else the chat's own.
    pub keep: bool,
    /// Its pages (or the image) are also searched as pictures.
    pub pictures: bool,
}

/// The chat's thinking level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Enum)]
pub enum ReasoningEffort {
    #[default]
    ProviderDefault,
    None,
    Low,
    Medium,
    High,
    Max,
}

/// One event of a reply, in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
#[expect(
    clippy::large_enum_variant,
    reason = "a UniFFI enum's fields cross by value; one event at a time is passed"
)]
pub enum ChatEvent {
    TextDelta {
        text: String,
    },
    ReasoningDelta {
        text: String,
    },
    /// A tool call started, or its result came: the call as the chat shows it.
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
    /// An MCP tool asks to run: answer with `Backend.answer_mcp_approval`; unanswered, it is denied after the limit.
    ApprovalNeeded {
        request: McpApprovalRequest,
    },
    /// The approval `call_id` is no longer waiting: take it away.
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

/// Where a local model's load is: its main weights, its draft model or its vision/audio projector loading, then loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum LoadStage {
    Weights,
    Draft,
    Projector,
    Loaded,
}

/// A local model's load, as far as its runtime reports it; `percent` is 0–100, none when the runtime gives no fraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ModelLoad {
    pub stage: LoadStage,
    pub percent: Option<u8>,
}

/// A web page the answer drew on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct WebSource {
    pub url: String,
    pub title: Option<String>,
}

/// Tokens a reply used: every model call summed, tool steps included.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct TokenUsage {
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
    pub cache_read_tokens: Option<u64>,
    pub cache_write_tokens: Option<u64>,
    pub reasoning_tokens: Option<u64>,
}

/// What a proposal writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ProposalKind {
    Todo,
    Memory,
    /// The card of a person, organization or project.
    Entity,
    Event,
    Settings,
    Skill,
    Routine,
    /// A call a routine's run held for the user.
    Call,
}

/// What a proposal does to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ProposalAction {
    Create,
    Update,
    Delete,
}

/// What became of a proposed write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum Decision {
    /// Waiting for the user (`Backend.answer_proposal`).
    Proposed,
    Committed,
    Declined,
    /// Saved, then put back by the user.
    Undone,
}

/// A key an MCP server needs, by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct NeededKey {
    pub name: String,
    /// The user's message had it, or it is saved already: nothing to type.
    pub held: bool,
}

/// One settings change on a proposal's card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct SettingChange {
    /// The section it is in (`personalization`, `mcp_servers`, …).
    pub section: String,
    pub label: String,
    pub before: Option<String>,
    pub after: Option<String>,
    /// What an MCP server runs or connects to, in full.
    pub runs: Option<String>,
    pub needs: Vec<NeededKey>,
    pub can_undo: bool,
    pub left_out: bool,
}

/// A proposed skill's words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct SkillText {
    pub name: String,
    pub description: String,
    pub body: String,
}

/// A proposed routine, as it will be (for a delete, as it is).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct RoutineChange {
    /// Its id is set on a new one once Try It saved it, turned off.
    pub routine: RoutineDraft,
    /// It before an update or a delete.
    pub original: Option<RoutineDraft>,
    pub skill_name: Option<String>,
    /// The model it is given, by name; none: the chat model, or the one it had.
    pub model_name: Option<String>,
    /// The skill saved with it; none when it uses one there already.
    pub new_skill: Option<SkillText>,
}

/// A call a routine's run held for the user, with every value it would send.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct HeldCall {
    /// The connected app; None for a tool of this Mac's own.
    pub server: Option<String>,
    pub arguments: Vec<ToolArgument>,
    /// What it returned, once made.
    pub result: Option<String>,
}

/// What the user changed on a proposal's card before approving it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ProposalEdits {
    /// The words they gave it.
    pub text: Option<String>,
    /// The changes they left out of a card with several, by place.
    pub left_out: Vec<u32>,
    /// The keys they typed for an MCP server, by name.
    pub keys: HashMap<String, String>,
}

/// What an update can take away from a to-do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum TodoField {
    DueDate,
    ReminderAt,
    Owner,
}

/// One change to a card, as a proposal shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct EntityChange {
    pub action: ProposalAction,
    /// Its page; none for one not there yet.
    pub id: Option<String>,
    pub entity_type: String,
    pub profile: EntityProfile,
    /// The card before an update.
    pub original: Option<EntityProfile>,
    pub is_self: bool,
    /// The one combined into it.
    pub combined: Option<String>,
    /// The name in a meeting that is this card, when that is the change.
    pub heard_name: Option<String>,
    pub heard_in: Option<MeetingRef>,
    /// How many memories a removal takes along.
    pub memory_count: i64,
    /// Why, in the model's words.
    pub reason: Option<String>,
    pub left_out: bool,
    /// Why it couldn't be saved once approved.
    pub problem: Option<String>,
}

/// A write a chat tool proposed and what became of it, flat for its card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ProposedWrite {
    pub kind: ProposalKind,
    pub action: ProposalAction,
    pub decision: Decision,
    pub text: String,
    pub original_text: Option<String>,
    pub due_date: Option<String>,
    /// When its reminder fires (Unix ms).
    pub reminder_at: Option<i64>,
    pub owner: Option<String>,
    pub done: Option<bool>,
    /// What a to-do's update takes away.
    pub cleared: Vec<TodoField>,
    pub meeting_title: Option<String>,
    /// A memory's subject: its name.
    pub about_name: Option<String>,
    /// A memory's subject: its kind (`person`, `project`, …).
    pub about_kind: Option<String>,
    /// The changes to cards; one alone has its name as `text`.
    pub entities: Vec<EntityChange>,
    /// The calendar event as it will be (its title is `text`).
    pub event: Option<EventDraft>,
    /// The settings it changes.
    pub settings: Vec<SettingChange>,
    /// The skill as it will be (its name is `text`), and as it was before an update or a delete.
    pub skill: Option<SkillText>,
    pub original_skill: Option<SkillText>,
    pub routine: Option<RoutineChange>,
    /// The held call (its tool's name is `text`).
    pub call: Option<HeldCall>,
    /// What couldn't be applied once approved.
    pub problem: Option<String>,
}

/// One event on the API's stream.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
#[expect(
    clippy::large_enum_variant,
    reason = "a UniFFI enum's fields cross by value; one event at a time is passed"
)]
pub enum ApiEvent {
    /// Something core announced.
    Core { event: Event },
    /// This subscriber fell behind and `missed` events were dropped; read what it shows again.
    Lagged { missed: u64 },
    /// The calendar's events changed: read them again.
    CalendarChanged,
    /// A meeting reminder's Record or Join & record was pressed: record this event.
    MeetingRecordRequested { event: CalendarEvent, join: bool },
    /// A detected call's Record was pressed and no calendar meeting matches it: record it under `title`.
    CallRecordRequested { title: String },
    /// The recording check asked in the app (notifications off): `minutes` with nothing heard, or withdrawn (None).
    RecordingCheck { meeting_id: String, asking: Option<u8> },
    /// The Hex row's state changed: read `get_hex_sync` again.
    HexSyncChanged,
    /// The live work changed: read `get_activity` again.
    ActivityChanged,
}

/// Every event core sends (`core::events::Event`), named in the past tense.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
pub enum Event {
    // store
    /// The database opened and is ready.
    StoreOpened,

    // meetings
    /// A meeting was created or changed; read it again.
    MeetingUpdated {
        meeting_id: String,
    },
    MeetingDeleted {
        meeting_id: String,
    },
    /// A call app started using the microphone and looks like a call.
    CallDetected {
        app_name: String,
        bundle_id: String,
    },
    /// To-dos were added, changed or deleted (any source); read them again.
    TodosChanged {
        todo_ids: Vec<String>,
    },
    /// People, organizations, projects or the memories about them changed other than with a meeting; read them again.
    EntitiesChanged,
    /// Skills were added, changed or deleted; read them again.
    SkillsChanged,
    /// Routines were added, changed or deleted; read them again.
    RoutinesChanged,
    /// A routine's run was queued, moved on or ended; read it again.
    RunChanged {
        run_id: String,
        routine_id: String,
    },
    /// A meeting's first summary is ready.
    SummaryReady {
        meeting_id: String,
    },

    // sessions
    ChatSaved {
        session_id: String,
    },
    /// A reply began in the chat: whoever shows it can join it.
    ReplyStarted {
        session_id: String,
    },
    ChatDeleted {
        session_id: String,
    },

    // dictations
    /// A dictation was kept for the Dictations list.
    DictationSaved {
        id: String,
    },
    DictationDeleted {
        id: String,
    },

    // library
    /// A file was added to the library or to a chat.
    FileAdded {
        asset_id: String,
    },
    /// A kept PDF was marked up.
    FileMarked {
        asset_id: String,
    },
    /// A kept file of `kind` was added or deleted.
    AssetsChanged {
        kind: String,
    },

    // search
    /// The indexer moved on: `done` of `total` sources indexed.
    IndexProgressed {
        done: u64,
        total: u64,
    },
    /// One source's vectors came on: `done` of `total` passages.
    SourceProgressed {
        owner_kind: String,
        owner_id: String,
        done: u64,
        total: u64,
    },
    /// One source's index state changed.
    SourceIndexed {
        owner_kind: String,
        owner_id: String,
        state: String,
    },
    /// A rebuild finished.
    IndexRebuilt,

    // models
    ModelDownloadProgressed {
        model_id: String,
        downloaded_bytes: u64,
        total_bytes: u64,
    },
    /// A model download finished, failed or was cancelled.
    ModelDownloadFinished {
        model_id: String,
        error: Option<String>,
        /// The user cancelled it: not a failure.
        cancelled: bool,
    },
    ModelLoadChanged {
        model_id: String,
        loaded: bool,
    },
    /// The in-process engine started loading a local model; `ModelLoadChanged` follows.
    ModelLoadStarted {
        model_id: String,
    },
    /// Model facts and prices may have changed; read them again.
    ModelFactsUpdated,

    // recording
    RecordingStarted {
        meeting_id: String,
    },
    RecordingStopped {
        meeting_id: String,
    },
    RecordingPauseChanged {
        meeting_id: String,
        paused: bool,
    },
    /// One level-meter frame, about every 80 ms: 48 bars (0–255), the RMS, the peak (0.0–1.0), and whether it's speech.
    LevelFrameMeasured {
        levels: Vec<u8>,
        level: f32,
        peak: f32,
        speaking: bool,
    },
    /// A recording's capture source dropped (the other keeps recording) or came back.
    RecordingSourceChanged {
        meeting_id: String,
        source: super::MeetingSource,
        state: super::CaptureState,
    },
    /// The call offered by `CallDetected` (same `bundle_id`) ended, was muted or its snooze ran out.
    CallOfferWithdrawn {
        bundle_id: String,
    },

    // transcription
    LiveTextUpdated {
        meeting_id: Option<String>,
        committed: String,
        tentative: String,
    },
    /// A meeting's transcription moved on to its `current`th of `total` parts.
    TranscriptionProgressed {
        meeting_id: String,
        current: u64,
        total: u64,
    },
    /// A dictation moved to `state` at `changed_at` (Unix ms).
    DictationStateChanged {
        id: String,
        state: super::DictationState,
        changed_at: i64,
    },
    /// A dictation's live text moved on.
    DictationTextChanged {
        id: String,
        committed: String,
        tentative: String,
    },
    /// A dictation's live text stopped; its recording will be transcribed whole at Stop.
    DictationLiveLost {
        id: String,
    },
    /// The other device asked to write dictation `id` can't: this one writes it.
    DictationTakenOver {
        id: String,
        /// After some of it was written there.
        is_midway: bool,
    },
    /// A dictation ended: how, why when it `Failed` (only then), and its text (empty unless it ended `Box` or `Send`).
    DictationEnded {
        id: String,
        ending: super::DictationEnding,
        failure: Option<super::DictationFailure>,
        text: String,
    },

    // speech
    /// Read-aloud started the `index`th chunk of reply `request_id`.
    SpeechChunkStarted {
        request_id: u64,
        index: u32,
        text: String,
    },
    /// Read-aloud reached a mark of chunk `chunk` of reply `request_id`: what to highlight now.
    SpeechMarkStarted {
        request_id: u64,
        chunk: u32,
        mark: super::SpeechMark,
    },
    /// The chosen voice failed while reading reply `request_id`: a system voice reads the rest.
    SpeechVoiceChanged {
        request_id: u64,
    },
    /// Read-aloud of reply `request_id` finished, was stopped or failed.
    SpeechFinished {
        request_id: u64,
    },

    // integrations
    HexMeetingFinished {
        hex_meeting_id: String,
    },
    HexWatchChanged {
        state: super::HexWatchState,
    },
    /// The user answered a notification: an action id, `open` or `dismiss`.
    NotificationAnswered {
        notice_id: String,
        action: String,
        user_info: HashMap<String, String>,
    },

    // providers
    /// A provider's saved row changed: read the providers again.
    ProvidersChanged {
        provider: String,
    },

    // settings
    /// A setting changed (its stored name, `chatModel` …): read its area again.
    SettingChanged {
        key: SettingKey,
    },
    /// Permissions changed (a prompt was answered).
    PermissionsChanged,

    // mcp
    /// A connected MCP server changed: read its status and tools again.
    McpServerUpdated {
        server: String,
    },
    /// The app's own MCP server changed: read its status again.
    McpHostChanged,
}
