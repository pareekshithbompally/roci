//! Routines: what starts one, what it may use, its runs and what it lacks.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::{ItemCursor, McpServerTools};

/// What starts a routine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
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

/// What a routine may do with a tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ToolGrant {
    /// It runs by itself.
    Allow,
    /// Its call waits on a card.
    Ask,
}

/// When a run's end is told in a notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum RoutineNotify {
    Result,
    NeedsYou,
    Never,
}

/// A routine to save: a new one (nil id) or an edit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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

/// A routine's one state, worked out here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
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

/// Where a routine sits in the list, in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum RoutineSection {
    NeedsYou,
    On,
    Off,
}

/// Something a routine needs that isn't there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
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

/// The list's Show filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum RoutinesShow {
    All,
    NeedsYou,
    On,
    Off,
}

/// A routine as its row and page show it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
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

/// A page of routines, and the id the next page starts after.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct RoutinePage {
    pub rows: Vec<RoutineRow>,
    pub next: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum RunStatus {
    Queued,
    Running,
    Done,
    Failed,
    Stopped,
}

/// One time a routine ran, or waits to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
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

/// A page of a routine's runs, newest first, and where the next resumes.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct RunPage {
    pub runs: Vec<RoutineRun>,
    pub next: Option<ItemCursor>,
    pub total: u32,
}

/// The routine that runs next by itself, and when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct NextRoutineRun {
    pub name: String,
    pub at: i64,
}

/// What goes with a routine, for its confirmation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct RoutineContents {
    pub runs: u32,
    pub results: u32,
    pub files: u32,
    /// Results the user replied in: they stay, as chats.
    pub kept_chats: u32,
}

/// One of the app's own tools a routine can use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct RoutineBuiltIn {
    pub key: String,
    pub available: bool,
    /// Its changes always wait for the user.
    pub always_asks: bool,
}

/// The tools a routine's form offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct RoutineTools {
    pub built_in: Vec<RoutineBuiltIn>,
    pub servers: Vec<McpServerTools>,
    /// How long before a meeting one can start, in minutes.
    pub lead_minutes: Vec<u32>,
}

/// What every routine keeps to, with the choices for each limit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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

/// One change to what every routine keeps to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum RoutineSettingsChange {
    SetPaused { on: bool },
    SetMaxToolCalls { calls: u32 },
    SetMaxMinutes { minutes: u32 },
    SetDailyCost { dollars: u32 },
}
