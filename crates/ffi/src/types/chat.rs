//! Chat and events: a question, a reply's events, and everything the app hears without asking.

use std::collections::HashMap;

use roci_ai::agent as ai_agent;
use roci_ai::providers as ai_providers;
use roci_ai::tools as ai_tools;
use roci_ai::tools::memory::MemoryAction;
use roci_ai::tools::people::change::{self as ai_people, EntityAction};
use roci_ai::tools::routine as ai_routine;
use roci_ai::tools::settings as ai_settings;
use roci_ai::tools::skill as ai_skill;
use roci_ai::tools::todo::TodoAction;
use roci_core::events as core_events;

use super::{
    ChatMessageView, EntityProfile, EventDraft, McpApprovalRequest, MeetingRef, RoutineDraft, SentReference,
    SettingKey, ToolActivity, ToolArgument, ToolCallPart, convert_all,
};
use crate::ApiError;

/// A question to send.
#[derive(Debug, Clone, uniffi::Record)]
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
#[derive(Debug, Clone, uniffi::Record)]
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

impl From<ChatAttachment> for roci_api::ChatAttachment {
    fn from(attachment: ChatAttachment) -> Self {
        Self {
            path: attachment.path,
            media_type: attachment.media_type,
            filename: attachment.filename,
            send_whole: attachment.send_whole,
            keep: attachment.keep,
            pictures: attachment.pictures,
        }
    }
}

impl From<ChatInput> for roci_api::ChatInput {
    fn from(input: ChatInput) -> Self {
        Self {
            session_id: input.session_id,
            text: input.text,
            meeting_id: input.meeting_id,
            references: convert_all(input.references),
            reasoning_effort: input.reasoning_effort.into(),
            model_file: input.model_file,
            attachments: input.attachments.into_iter().map(Into::into).collect(),
            voice: None,
        }
    }
}

/// The chat's thinking level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, uniffi::Enum)]
pub enum ReasoningEffort {
    #[default]
    ProviderDefault,
    None,
    Low,
    Medium,
    High,
    Max,
}

impl From<ReasoningEffort> for ai_providers::ReasoningEffort {
    fn from(effort: ReasoningEffort) -> Self {
        match effort {
            ReasoningEffort::ProviderDefault => Self::ProviderDefault,
            ReasoningEffort::None => Self::None,
            ReasoningEffort::Low => Self::Low,
            ReasoningEffort::Medium => Self::Medium,
            ReasoningEffort::High => Self::High,
            ReasoningEffort::Max => Self::Max,
        }
    }
}

/// One event of a reply, in order.
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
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

impl From<roci_api::ChatEvent> for ChatEvent {
    fn from(event: roci_api::ChatEvent) -> Self {
        use roci_api::ChatEvent as Api;
        match event {
            Api::TextDelta { text } => Self::TextDelta { text },
            Api::ReasoningDelta { text } => Self::ReasoningDelta { text },
            Api::ToolCall { call } => Self::ToolCall { call: call.into() },
            Api::SourcesFound { sources } => Self::SourcesFound {
                sources: convert_all(sources),
            },
            Api::ModelLoad { load } => Self::ModelLoad { load: load.into() },
            Api::ToolCallPreparing {
                key,
                tool_name,
                activity,
            } => Self::ToolCallPreparing {
                key,
                tool_name,
                activity: activity.into(),
            },
            Api::ToolCallPrepared { key } => Self::ToolCallPrepared { key },
            Api::ApprovalNeeded { request } => Self::ApprovalNeeded {
                request: request.into(),
            },
            Api::ApprovalWithdrawn { call_id } => Self::ApprovalWithdrawn { call_id },
            Api::Finished { message } => Self::Finished {
                message: message.into(),
            },
            Api::Stopped { message } => Self::Stopped {
                message: message.into(),
            },
            Api::Failed { error, message } => Self::Failed {
                error: error.into(),
                message: message.map(Into::into),
            },
        }
    }
}

/// Where a local model's load is: its main weights, its draft model or its vision/audio projector loading, then loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum LoadStage {
    Weights,
    Draft,
    Projector,
    Loaded,
}

/// A local model's load, as far as its runtime reports it; `percent` is 0–100, none when the runtime gives no fraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ModelLoad {
    pub stage: LoadStage,
    pub percent: Option<u8>,
}

impl From<ai_providers::ModelLoad> for ModelLoad {
    fn from(load: ai_providers::ModelLoad) -> Self {
        use ai_providers::LoadStage as Ai;
        Self {
            stage: match load.stage {
                Ai::Weights => LoadStage::Weights,
                Ai::Draft => LoadStage::Draft,
                Ai::Projector => LoadStage::Projector,
                Ai::Loaded => LoadStage::Loaded,
            },
            percent: load.percent,
        }
    }
}

/// A web page the answer drew on.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct WebSource {
    pub url: String,
    pub title: Option<String>,
}

impl From<ai_agent::WebSource> for WebSource {
    fn from(source: ai_agent::WebSource) -> Self {
        Self {
            url: source.url,
            title: source.title,
        }
    }
}

/// Tokens a reply used: every model call summed, tool steps included.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, uniffi::Record)]
pub struct TokenUsage {
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
    pub cache_read_tokens: Option<u64>,
    pub cache_write_tokens: Option<u64>,
    pub reasoning_tokens: Option<u64>,
}

impl From<ai_agent::TokenUsage> for TokenUsage {
    fn from(usage: ai_agent::TokenUsage) -> Self {
        Self {
            input_tokens: usage.input_tokens,
            output_tokens: usage.output_tokens,
            total_tokens: usage.total_tokens,
            cache_read_tokens: usage.cache_read_tokens,
            cache_write_tokens: usage.cache_write_tokens,
            reasoning_tokens: usage.reasoning_tokens,
        }
    }
}

/// What a proposal writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ProposalAction {
    Create,
    Update,
    Delete,
}

/// What became of a proposed write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Decision {
    /// Waiting for the user (`Backend.answer_proposal`).
    Proposed,
    Committed,
    Declined,
    /// Saved, then put back by the user.
    Undone,
}

impl From<ai_tools::Decision> for Decision {
    fn from(decision: ai_tools::Decision) -> Self {
        match decision {
            ai_tools::Decision::Proposed => Self::Proposed,
            ai_tools::Decision::Committed => Self::Committed,
            ai_tools::Decision::Declined => Self::Declined,
            ai_tools::Decision::Undone => Self::Undone,
        }
    }
}

/// A key an MCP server needs, by name.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct NeededKey {
    pub name: String,
    /// The user's message had it, or it is saved already: nothing to type.
    pub held: bool,
}

/// One settings change on a proposal's card.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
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

impl From<ai_settings::SettingChange> for SettingChange {
    fn from(change: ai_settings::SettingChange) -> Self {
        Self {
            section: change.section,
            label: change.label,
            before: change.before,
            after: change.after,
            runs: change.runs,
            needs: change
                .needs
                .into_iter()
                .map(|key| NeededKey {
                    name: key.name,
                    held: key.held,
                })
                .collect(),
            can_undo: change.undo.is_some(),
            left_out: change.left_out,
        }
    }
}

/// A proposed skill's words.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SkillText {
    pub name: String,
    pub description: String,
    pub body: String,
}

impl From<ai_skill::SkillText> for SkillText {
    fn from(text: ai_skill::SkillText) -> Self {
        Self {
            name: text.name,
            description: text.description,
            body: text.body,
        }
    }
}

/// A proposed routine, as it will be (for a delete, as it is).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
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
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct HeldCall {
    /// The connected app; None for a tool of this Mac's own.
    pub server: Option<String>,
    pub arguments: Vec<ToolArgument>,
    /// What it returned, once made.
    pub result: Option<String>,
}

/// What the user changed on a proposal's card before approving it.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ProposalEdits {
    /// The words they gave it.
    pub text: Option<String>,
    /// The changes they left out of a card with several, by place.
    pub left_out: Vec<u32>,
    /// The keys they typed for an MCP server, by name.
    pub keys: HashMap<String, String>,
}

impl From<ProposalEdits> for roci_api::ProposalEdits {
    fn from(edits: ProposalEdits) -> Self {
        Self {
            text: edits.text,
            left_out: edits.left_out,
            keys: edits.keys,
        }
    }
}

/// What an update can take away from a to-do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum TodoField {
    DueDate,
    ReminderAt,
    Owner,
}

impl From<ai_tools::todo::TodoField> for TodoField {
    fn from(field: ai_tools::todo::TodoField) -> Self {
        match field {
            ai_tools::todo::TodoField::DueDate => Self::DueDate,
            ai_tools::todo::TodoField::ReminderAt => Self::ReminderAt,
            ai_tools::todo::TodoField::Owner => Self::Owner,
        }
    }
}

/// One change to a card, as a proposal shows it.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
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

impl From<ai_people::EntityChange> for EntityChange {
    fn from(change: ai_people::EntityChange) -> Self {
        let (heard_name, heard_in) = change.heard.map(|heard| (heard.name, heard.meeting.into())).unzip();
        Self {
            action: match change.action {
                EntityAction::Create => ProposalAction::Create,
                EntityAction::Update | EntityAction::Combine | EntityAction::Link => ProposalAction::Update,
                EntityAction::Remove => ProposalAction::Delete,
            },
            id: change.edit.id.map(|id| id.0),
            entity_type: change.edit.entity_type,
            profile: change.edit.profile.into(),
            original: change.original.map(Into::into),
            is_self: change.edit.is_self,
            combined: change.other.map(|other| other.name),
            heard_name,
            heard_in,
            memory_count: change.memory_count,
            reason: change.reason,
            left_out: change.left_out,
            problem: change.problem,
        }
    }
}

/// A write a chat tool proposed and what became of it, flat for its card.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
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

impl ProposedWrite {
    /// What every kind has; the rest is empty.
    fn new(kind: ProposalKind, action: ProposalAction, decision: Decision, text: String) -> Self {
        Self {
            kind,
            action,
            decision,
            text,
            original_text: None,
            due_date: None,
            reminder_at: None,
            owner: None,
            done: None,
            cleared: Vec::new(),
            meeting_title: None,
            about_name: None,
            about_kind: None,
            entities: Vec::new(),
            event: None,
            settings: Vec::new(),
            skill: None,
            original_skill: None,
            routine: None,
            call: None,
            problem: None,
        }
    }
}

impl From<ai_tools::ProposedWrite> for ProposedWrite {
    fn from(write: ai_tools::ProposedWrite) -> Self {
        let decision = write.decision.into();
        match write.proposal {
            ai_tools::Proposal::Todo(change) => {
                let action = match change.action {
                    TodoAction::Create => ProposalAction::Create,
                    TodoAction::Update => ProposalAction::Update,
                    TodoAction::Delete => ProposalAction::Delete,
                };
                Self {
                    original_text: change.original_text,
                    due_date: change.due_date,
                    reminder_at: change
                        .reminder_date_time
                        .as_deref()
                        .and_then(ai_tools::parse_local_date_time)
                        .and_then(ai_tools::local_ms),
                    owner: change.owner,
                    done: change.done,
                    cleared: change.cleared.into_iter().map(Into::into).collect(),
                    meeting_title: change.meeting_title,
                    ..Self::new(ProposalKind::Todo, action, decision, change.text)
                }
            }
            ai_tools::Proposal::Memory(change) => {
                let action = match change.action {
                    MemoryAction::Create => ProposalAction::Create,
                    MemoryAction::Update => ProposalAction::Update,
                    MemoryAction::Delete => ProposalAction::Delete,
                };
                let (about_name, about_kind) = change.about.unzip();
                Self {
                    original_text: change.original_text,
                    about_name,
                    about_kind,
                    ..Self::new(ProposalKind::Memory, action, decision, change.text)
                }
            }
            ai_tools::Proposal::Entity(change) => {
                let change = EntityChange::from(*change);
                let (action, name) = (change.action, change.profile.name.clone());
                Self {
                    entities: vec![change],
                    ..Self::new(ProposalKind::Entity, action, decision, name)
                }
            }
            ai_tools::Proposal::Entities { changes } => Self {
                entities: convert_all(changes),
                ..Self::new(ProposalKind::Entity, ProposalAction::Update, decision, String::new())
            },
            ai_tools::Proposal::Event(draft) => {
                let action = match draft.original {
                    Some(_) => ProposalAction::Update,
                    None => ProposalAction::Create,
                };
                Self {
                    event: Some(draft.clone().into()),
                    ..Self::new(ProposalKind::Event, action, decision, draft.title)
                }
            }
            ai_tools::Proposal::Settings(change) => Self {
                settings: convert_all(change.changes),
                problem: change.problem,
                ..Self::new(ProposalKind::Settings, ProposalAction::Update, decision, String::new())
            },
            ai_tools::Proposal::Skill(change) => {
                let action = match change.action {
                    ai_skill::SkillAction::Create => ProposalAction::Create,
                    ai_skill::SkillAction::Update => ProposalAction::Update,
                    ai_skill::SkillAction::Delete => ProposalAction::Delete,
                };
                let name = change.skill.name.clone();
                Self {
                    skill: Some(change.skill.into()),
                    original_skill: change.original.map(Into::into),
                    ..Self::new(ProposalKind::Skill, action, decision, name)
                }
            }
            ai_tools::Proposal::Routine(change) => {
                let action = match change.action {
                    ai_routine::RoutineAction::Create => ProposalAction::Create,
                    ai_routine::RoutineAction::Update => ProposalAction::Update,
                    ai_routine::RoutineAction::Delete => ProposalAction::Delete,
                };
                let name = change.routine.name.clone();
                Self {
                    routine: Some(RoutineChange {
                        routine: change.routine.into(),
                        original: change.original.map(Into::into),
                        skill_name: change.skill_name,
                        model_name: change.model_name,
                        new_skill: change.new_skill.map(Into::into),
                    }),
                    ..Self::new(ProposalKind::Routine, action, decision, name)
                }
            }
            ai_tools::Proposal::Call(call) => Self {
                call: Some(HeldCall {
                    server: call.server,
                    arguments: convert_all(roci_api::list_arguments(&call.arguments)),
                    result: call.result,
                }),
                ..Self::new(ProposalKind::Call, ProposalAction::Create, decision, call.tool)
            },
        }
    }
}

/// One event on the API's stream.
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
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
    MeetingRecordRequested {
        event: crate::types::platform::CalendarEvent,
        join: bool,
    },
    /// A detected call's Record was pressed and no calendar meeting matches it: record it under `title`.
    CallRecordRequested { title: String },
    /// The recording check asked in the app (notifications off): `minutes` with nothing heard, or withdrawn (None).
    RecordingCheck { meeting_id: String, asking: Option<u8> },
    /// The Hex row's state changed: read `get_hex_sync` again.
    HexSyncChanged,
    /// The live work changed: read `get_activity` again.
    ActivityChanged,
}

impl From<roci_api::ApiEvent> for ApiEvent {
    fn from(event: roci_api::ApiEvent) -> Self {
        use roci_api::ApiEvent as Api;
        match event {
            Api::Core { event } => Self::Core { event: event.into() },
            Api::Lagged { missed } => Self::Lagged { missed },
            Api::CalendarChanged => Self::CalendarChanged,
            Api::CallRecordRequested { title } => Self::CallRecordRequested { title },
            Api::RecordingCheck { meeting_id, asking } => Self::RecordingCheck { meeting_id, asking },
            Api::MeetingRecordRequested { event, join } => Self::MeetingRecordRequested {
                event: (*event).into(),
                join,
            },
            Api::HexSyncChanged => Self::HexSyncChanged,
            Api::ActivityChanged => Self::ActivityChanged,
        }
    }
}

/// Every event core sends (`core::events::Event`), named in the past tense.
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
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

impl From<core_events::Event> for Event {
    fn from(event: core_events::Event) -> Self {
        use core_events::Event as Core;
        match event {
            Core::StoreOpened => Self::StoreOpened,
            Core::MeetingUpdated { meeting_id } => Self::MeetingUpdated { meeting_id },
            Core::MeetingDeleted { meeting_id } => Self::MeetingDeleted { meeting_id },
            Core::CallDetected { app_name, bundle_id } => Self::CallDetected { app_name, bundle_id },
            Core::TodosChanged { todo_ids } => Self::TodosChanged { todo_ids },
            Core::EntitiesChanged => Self::EntitiesChanged,
            Core::SkillsChanged => Self::SkillsChanged,
            Core::RoutinesChanged => Self::RoutinesChanged,
            Core::RunChanged { run_id, routine_id } => Self::RunChanged { run_id, routine_id },
            Core::SummaryReady { meeting_id } => Self::SummaryReady { meeting_id },
            Core::ChatSaved { session_id } => Self::ChatSaved { session_id },
            Core::ChatDeleted { session_id } => Self::ChatDeleted { session_id },
            Core::DictationSaved { id } => Self::DictationSaved { id },
            Core::DictationDeleted { id } => Self::DictationDeleted { id },
            Core::FileAdded { asset_id } => Self::FileAdded { asset_id },
            Core::FileMarked { asset_id } => Self::FileMarked { asset_id },
            Core::AssetsChanged { kind } => Self::AssetsChanged { kind },
            Core::IndexProgressed { done, total } => Self::IndexProgressed { done, total },
            Core::SourceProgressed {
                owner_kind,
                owner_id,
                done,
                total,
            } => Self::SourceProgressed {
                owner_kind,
                owner_id,
                done,
                total,
            },
            Core::SourceIndexed {
                owner_kind,
                owner_id,
                state,
            } => Self::SourceIndexed {
                owner_kind,
                owner_id,
                state,
            },
            Core::IndexRebuilt => Self::IndexRebuilt,
            Core::ProvidersChanged { provider } => Self::ProvidersChanged { provider },
            Core::ModelDownloadProgressed {
                model_id,
                downloaded_bytes,
                total_bytes,
            } => Self::ModelDownloadProgressed {
                model_id,
                downloaded_bytes,
                total_bytes,
            },
            Core::ModelDownloadFinished {
                model_id,
                error,
                cancelled,
            } => Self::ModelDownloadFinished {
                model_id,
                error,
                cancelled,
            },
            Core::ModelLoadChanged { model_id, loaded } => Self::ModelLoadChanged { model_id, loaded },
            Core::ModelLoadStarted { model_id } => Self::ModelLoadStarted { model_id },
            Core::ModelFactsUpdated => Self::ModelFactsUpdated,
            Core::RecordingStarted { meeting_id } => Self::RecordingStarted { meeting_id },
            Core::RecordingStopped { meeting_id } => Self::RecordingStopped { meeting_id },
            Core::RecordingPauseChanged { meeting_id, paused } => Self::RecordingPauseChanged { meeting_id, paused },
            Core::LevelFrameMeasured {
                levels,
                level,
                peak,
                speaking,
            } => Self::LevelFrameMeasured {
                levels,
                level,
                peak,
                speaking,
            },
            Core::RecordingSourceChanged {
                meeting_id,
                source,
                state,
            } => Self::RecordingSourceChanged {
                meeting_id,
                source: source.into(),
                state: state.into(),
            },
            Core::CallOfferWithdrawn { bundle_id } => Self::CallOfferWithdrawn { bundle_id },
            Core::LiveTextUpdated {
                meeting_id,
                committed,
                tentative,
            } => Self::LiveTextUpdated {
                meeting_id,
                committed,
                tentative,
            },
            Core::TranscriptionProgressed {
                meeting_id,
                current,
                total,
            } => Self::TranscriptionProgressed {
                meeting_id,
                current,
                total,
            },
            Core::DictationStateChanged { id, state, changed_at } => Self::DictationStateChanged {
                id,
                state: state.into(),
                changed_at,
            },
            Core::DictationTextChanged {
                id,
                committed,
                tentative,
            } => Self::DictationTextChanged {
                id,
                committed,
                tentative,
            },
            Core::DictationLiveLost { id } => Self::DictationLiveLost { id },
            Core::DictationEnded {
                id,
                ending,
                failure,
                text,
            } => Self::DictationEnded {
                id,
                ending: ending.into(),
                failure: failure.map(Into::into),
                text,
            },
            Core::SpeechChunkStarted {
                request_id,
                index,
                text,
            } => Self::SpeechChunkStarted {
                request_id,
                index,
                text,
            },
            Core::SpeechMarkStarted {
                request_id,
                chunk,
                mark,
            } => Self::SpeechMarkStarted {
                request_id,
                chunk,
                mark: mark.into(),
            },
            Core::SpeechFinished { request_id } => Self::SpeechFinished { request_id },
            Core::HexMeetingFinished { hex_meeting_id } => Self::HexMeetingFinished { hex_meeting_id },
            Core::HexWatchChanged { state } => Self::HexWatchChanged { state: state.into() },
            Core::NotificationAnswered {
                notice_id,
                action,
                user_info,
            } => Self::NotificationAnswered {
                notice_id,
                action,
                user_info: user_info.into_iter().collect(),
            },
            Core::SettingChanged { key } => Self::SettingChanged { key: key.into() },
            Core::PermissionsChanged => Self::PermissionsChanged,
            Core::McpServerUpdated { server } => Self::McpServerUpdated { server },
            Core::McpHostChanged => Self::McpHostChanged,
        }
    }
}
