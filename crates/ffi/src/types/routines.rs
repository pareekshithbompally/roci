//! Routines: what starts one, what it may use, its runs and what it lacks.

use std::collections::HashMap;

use roci_api::types as api;
use roci_core::routines::runs as core_runs;
use roci_core::settings::routines::{DAILY_COST_OPTIONS, MINUTE_OPTIONS, TOOL_CALL_OPTIONS};

use super::{ItemCursor, McpServerTools, convert_all};

/// What starts a routine.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum RoutineTrigger {
    /// On `days` (1 is Monday), at a local time.
    Schedule {
        days: Vec<u32>,
        hour: u32,
        minute: u32,
    },
    /// This long before each calendar meeting.
    BeforeMeeting {
        minutes: u32,
    },
    /// When a meeting's first summary is ready.
    SummaryReady,
    ByHand,
}

impl From<api::Trigger> for RoutineTrigger {
    fn from(trigger: api::Trigger) -> Self {
        match trigger {
            api::Trigger::Schedule { days, hour, minute } => Self::Schedule {
                days: convert_all(days),
                hour: hour.into(),
                minute: minute.into(),
            },
            api::Trigger::BeforeMeeting { minutes } => Self::BeforeMeeting { minutes },
            api::Trigger::SummaryReady => Self::SummaryReady,
            api::Trigger::ByHand => Self::ByHand,
        }
    }
}

impl From<RoutineTrigger> for api::Trigger {
    fn from(trigger: RoutineTrigger) -> Self {
        // Out of range stays out of range: the core refuses it.
        let narrow = |value: u32| u8::try_from(value).unwrap_or(u8::MAX);
        match trigger {
            RoutineTrigger::Schedule { days, hour, minute } => Self::Schedule {
                days: days.into_iter().map(narrow).collect(),
                hour: narrow(hour),
                minute: narrow(minute),
            },
            RoutineTrigger::BeforeMeeting { minutes } => Self::BeforeMeeting { minutes },
            RoutineTrigger::SummaryReady => Self::SummaryReady,
            RoutineTrigger::ByHand => Self::ByHand,
        }
    }
}

/// What a routine may do with a tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ToolGrant {
    /// It runs by itself.
    Allow,
    /// Its call waits on a card.
    Ask,
}

impl From<api::ToolGrant> for ToolGrant {
    fn from(grant: api::ToolGrant) -> Self {
        match grant {
            api::ToolGrant::Allow => Self::Allow,
            api::ToolGrant::Ask => Self::Ask,
        }
    }
}

impl From<ToolGrant> for api::ToolGrant {
    fn from(grant: ToolGrant) -> Self {
        match grant {
            ToolGrant::Allow => Self::Allow,
            ToolGrant::Ask => Self::Ask,
        }
    }
}

/// When a run's end is told in a notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum RoutineNotify {
    Result,
    NeedsYou,
    Never,
}

impl From<api::Notify> for RoutineNotify {
    fn from(notify: api::Notify) -> Self {
        match notify {
            api::Notify::Result => Self::Result,
            api::Notify::NeedsYou => Self::NeedsYou,
            api::Notify::Never => Self::Never,
        }
    }
}

impl From<RoutineNotify> for api::Notify {
    fn from(notify: RoutineNotify) -> Self {
        match notify {
            RoutineNotify::Result => Self::Result,
            RoutineNotify::NeedsYou => Self::NeedsYou,
            RoutineNotify::Never => Self::Never,
        }
    }
}

/// A routine to save: a new one (nil id) or an edit.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RoutineDraft {
    pub id: Option<String>,
    pub name: String,
    /// Nil: `request` says it all.
    pub skill_id: Option<String>,
    pub request: Option<String>,
    pub trigger: RoutineTrigger,
    /// A model key; nil runs on the chat model.
    pub model: Option<String>,
    /// A built-in tool by name, a connected app's as `app/tool`; one not here isn't offered.
    pub tools: HashMap<String, ToolGrant>,
    pub notify: RoutineNotify,
    pub enabled: bool,
}

fn convert_grants(grants: api::ToolGrants) -> HashMap<String, ToolGrant> {
    grants.into_iter().map(|(key, grant)| (key, grant.into())).collect()
}

impl From<api::RoutineDraft> for RoutineDraft {
    fn from(draft: api::RoutineDraft) -> Self {
        Self {
            id: draft.id.map(|id| id.0),
            name: draft.name,
            skill_id: draft.skill_id.map(|id| id.0),
            request: draft.request,
            trigger: draft.trigger.into(),
            model: draft.model,
            tools: convert_grants(draft.tools),
            notify: draft.notify.into(),
            enabled: draft.enabled,
        }
    }
}

impl From<RoutineDraft> for api::RoutineDraft {
    fn from(draft: RoutineDraft) -> Self {
        Self {
            id: draft.id.map(api::RoutineId),
            name: draft.name,
            skill_id: draft.skill_id.map(roci_core::skills::SkillId),
            request: draft.request,
            trigger: draft.trigger.into(),
            model: draft.model,
            tools: draft
                .tools
                .into_iter()
                .map(|(key, grant)| (key, grant.into()))
                .collect(),
            notify: draft.notify.into(),
            enabled: draft.enabled,
        }
    }
}

/// A routine's one state, worked out here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum RoutineStatus {
    Running,
    /// Something it needs is missing (`RoutineRow.missing`).
    CantRun,
    NeedsApproval,
    Failed,
    /// On, while all routines are paused.
    Paused,
    On,
    Off,
}

impl From<roci_api::RoutineStatus> for RoutineStatus {
    fn from(status: roci_api::RoutineStatus) -> Self {
        use roci_api::RoutineStatus as Api;
        match status {
            Api::Running => Self::Running,
            Api::CantRun => Self::CantRun,
            Api::NeedsApproval => Self::NeedsApproval,
            Api::Failed => Self::Failed,
            Api::Paused => Self::Paused,
            Api::On => Self::On,
            Api::Off => Self::Off,
        }
    }
}

/// Where a routine sits in the list, in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum RoutineSection {
    NeedsYou,
    On,
    Off,
}

impl From<roci_api::RoutineSection> for RoutineSection {
    fn from(section: roci_api::RoutineSection) -> Self {
        use roci_api::RoutineSection as Api;
        match section {
            Api::NeedsYou => Self::NeedsYou,
            Api::On => Self::On,
            Api::Off => Self::Off,
        }
    }
}

/// Something a routine needs that isn't there.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum RoutineMissing {
    /// Its skill is turned off.
    Skill { name: String },
    /// A connected app that is off, failed or was removed.
    App { name: String },
    /// A tool its app no longer has, or one of this Mac's own (no app) that is off here.
    Tool { app: Option<String>, name: String },
    /// What it was saved with can't be read: it needs editing.
    Unreadable,
}

impl From<roci_api::Missing> for RoutineMissing {
    fn from(missing: roci_api::Missing) -> Self {
        use roci_api::Missing as Api;
        match missing {
            Api::Skill { name } => Self::Skill { name },
            Api::App { name } => Self::App { name },
            Api::Tool { app, name } => Self::Tool { app, name },
            Api::Unreadable => Self::Unreadable,
        }
    }
}

/// The list's Show filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum RoutinesShow {
    All,
    NeedsYou,
    On,
    Off,
}

impl From<RoutinesShow> for roci_api::RoutinesShow {
    fn from(show: RoutinesShow) -> Self {
        match show {
            RoutinesShow::All => Self::All,
            RoutinesShow::NeedsYou => Self::NeedsYou,
            RoutinesShow::On => Self::On,
            RoutinesShow::Off => Self::Off,
        }
    }
}

/// A routine as its row and page show it.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct RoutineRow {
    pub id: String,
    pub name: String,
    /// Nil, with its name: `request` says it all.
    pub skill_id: Option<String>,
    pub skill_name: Option<String>,
    pub request: Option<String>,
    /// Nil when what is stored can't be read.
    pub trigger: Option<RoutineTrigger>,
    pub model: Option<String>,
    /// Nil when what is stored can't be read.
    pub tools: Option<HashMap<String, ToolGrant>>,
    pub notify: RoutineNotify,
    pub enabled: bool,
    /// When its schedule next comes due (Unix ms), on or off.
    pub next_run_at: Option<i64>,
    pub status: RoutineStatus,
    pub section: RoutineSection,
    pub missing: Vec<RoutineMissing>,
    pub last_run: Option<RoutineRun>,
}

impl From<roci_api::RoutineRow> for RoutineRow {
    fn from(row: roci_api::RoutineRow) -> Self {
        let routine = row.routine;
        let (skill_id, skill_name) = routine.skill.map(|skill| (skill.id.0, skill.name)).unzip();
        Self {
            id: routine.id.0,
            name: routine.name,
            skill_id,
            skill_name,
            request: routine.request,
            trigger: routine.trigger.map(Into::into),
            model: routine.model,
            tools: routine.tools.map(convert_grants),
            notify: routine.notify.into(),
            enabled: routine.enabled,
            next_run_at: routine.next_run_at,
            status: row.status.into(),
            section: row.section.into(),
            missing: convert_all(row.missing),
            last_run: row.last_run.map(Into::into),
        }
    }
}

/// A page of routines, and the id the next page starts after.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct RoutinePage {
    pub rows: Vec<RoutineRow>,
    pub next: Option<String>,
}

impl From<roci_api::RoutinePage> for RoutinePage {
    fn from(page: roci_api::RoutinePage) -> Self {
        Self {
            rows: convert_all(page.rows),
            next: page.next,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum RunStatus {
    Queued,
    Running,
    Done,
    Failed,
    Stopped,
}

impl From<core_runs::RunStatus> for RunStatus {
    fn from(status: core_runs::RunStatus) -> Self {
        match status {
            core_runs::RunStatus::Queued => Self::Queued,
            core_runs::RunStatus::Running => Self::Running,
            core_runs::RunStatus::Done => Self::Done,
            core_runs::RunStatus::Failed => Self::Failed,
            core_runs::RunStatus::Stopped => Self::Stopped,
        }
    }
}

/// One time a routine ran, or waits to.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct RoutineRun {
    pub id: String,
    pub routine_id: String,
    pub routine_name: String,
    pub meeting_title: Option<String>,
    pub status: RunStatus,
    /// Nil on a done run: there was nothing to report.
    pub headline: Option<String>,
    /// Why it failed, as a stable code.
    pub error: Option<String>,
    pub created_at: i64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
    pub seen: bool,
    /// Its result's chat; nil before it starts, or once that was deleted.
    pub chat_id: Option<String>,
    /// The proposals in it nobody has answered.
    pub waiting: u32,
    /// In USD; nil when no price is known.
    pub cost: Option<f64>,
}

impl From<core_runs::Run> for RoutineRun {
    fn from(run: core_runs::Run) -> Self {
        Self {
            id: run.id.0,
            routine_id: run.routine_id.0,
            routine_name: run.routine_name,
            meeting_title: run.meeting_title,
            status: run.status.into(),
            headline: run.headline,
            error: run.error,
            created_at: run.created_at,
            started_at: run.started_at,
            finished_at: run.finished_at,
            seen: run.seen_at.is_some(),
            chat_id: run.chat_id.map(|id| id.0),
            waiting: run.waiting,
            cost: run.cost,
        }
    }
}

/// A page of a routine's runs, newest first, and where the next resumes.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RunPage {
    pub runs: Vec<RoutineRun>,
    pub next: Option<ItemCursor>,
    pub total: u32,
}

impl From<roci_api::RunPage> for RunPage {
    fn from(page: roci_api::RunPage) -> Self {
        Self {
            runs: convert_all(page.runs),
            next: page.next.map(|cursor| ItemCursor {
                at: cursor.at,
                id: cursor.id,
            }),
            total: page.total,
        }
    }
}

/// The routine that runs next by itself, and when.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct NextRoutineRun {
    pub name: String,
    pub at: i64,
}

impl From<roci_api::NextRoutineRun> for NextRoutineRun {
    fn from(next: roci_api::NextRoutineRun) -> Self {
        Self {
            name: next.name,
            at: next.at,
        }
    }
}

/// What goes with a routine, for its confirmation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct RoutineContents {
    pub runs: u32,
    pub results: u32,
    pub files: u32,
    /// Results the user replied in: they stay, as chats.
    pub kept_chats: u32,
}

impl From<api::RoutineContents> for RoutineContents {
    fn from(contents: api::RoutineContents) -> Self {
        Self {
            runs: contents.runs,
            results: contents.results,
            files: contents.files,
            kept_chats: contents.kept_chats,
        }
    }
}

/// One of the app's own tools a routine can use.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RoutineBuiltIn {
    pub key: String,
    pub available: bool,
    /// Its changes always wait for the user.
    pub always_asks: bool,
}

impl From<roci_api::RoutineBuiltIn> for RoutineBuiltIn {
    fn from(tool: roci_api::RoutineBuiltIn) -> Self {
        Self {
            key: tool.key,
            available: tool.available,
            always_asks: tool.always_asks,
        }
    }
}

/// The tools a routine's form offers.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RoutineTools {
    pub built_in: Vec<RoutineBuiltIn>,
    pub servers: Vec<McpServerTools>,
    /// How long before a meeting one can start, in minutes.
    pub lead_minutes: Vec<u32>,
}

impl From<roci_api::RoutineTools> for RoutineTools {
    fn from(tools: roci_api::RoutineTools) -> Self {
        Self {
            built_in: convert_all(tools.built_in),
            servers: convert_all(tools.servers),
            lead_minutes: tools.lead_minutes,
        }
    }
}

/// What every routine keeps to, with the choices for each limit.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RoutineSettings {
    pub paused: bool,
    pub max_tool_calls: u32,
    pub max_minutes: u32,
    /// What all runs may cost in a day, in dollars.
    pub daily_cost: u32,
    pub tool_call_options: Vec<u32>,
    pub minute_options: Vec<u32>,
    pub daily_cost_options: Vec<u32>,
}

impl From<api::RoutineSettings> for RoutineSettings {
    fn from(settings: api::RoutineSettings) -> Self {
        Self {
            paused: settings.paused,
            max_tool_calls: settings.max_tool_calls,
            max_minutes: settings.max_minutes,
            daily_cost: settings.daily_cost,
            tool_call_options: TOOL_CALL_OPTIONS.to_vec(),
            minute_options: MINUTE_OPTIONS.to_vec(),
            daily_cost_options: DAILY_COST_OPTIONS.to_vec(),
        }
    }
}

/// One change to what every routine keeps to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum RoutineSettingsChange {
    SetPaused { on: bool },
    SetMaxToolCalls { calls: u32 },
    SetMaxMinutes { minutes: u32 },
    SetDailyCost { dollars: u32 },
}

impl From<RoutineSettingsChange> for api::RoutineSettingsChange {
    fn from(change: RoutineSettingsChange) -> Self {
        match change {
            RoutineSettingsChange::SetPaused { on } => Self::SetPaused(on),
            RoutineSettingsChange::SetMaxToolCalls { calls } => Self::SetMaxToolCalls(calls),
            RoutineSettingsChange::SetMaxMinutes { minutes } => Self::SetMaxMinutes(minutes),
            RoutineSettingsChange::SetDailyCost { dollars } => Self::SetDailyCost(dollars),
        }
    }
}
