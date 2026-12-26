//! The Agenda's Overview, every list as Rust ordered it.

use serde::{Deserialize, Serialize};

use crate::{EntityHit, MeetingRow, PersonBrief, RoutineRun, TodoWithReminder, UpcomingEvent};

/// What the Overview shows.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct Overview {
    /// Routines' results with something to approve, newest first.
    pub to_approve: Vec<RoutineRun>,
    /// Their other results not opened yet, newest first.
    pub new_results: Vec<RoutineRun>,
    /// The user's open to-dos past their day, the oldest first.
    pub late: Vec<TodoWithReminder>,
    /// The user's open to-dos due today, those with a time first.
    pub due_today: Vec<TodoWithReminder>,
    /// Meetings stopped at a failed step, newest first.
    pub failed: Vec<MeetingRow>,
    /// Open to-dos others own, one group per owner, the soonest due first.
    pub waiting: Vec<WaitingOn>,
    /// What the last week's meetings discussed most.
    pub discussed: Vec<EntityHit>,
    /// Late to-dos, meetings that failed and routines that wait: the sidebar's count.
    pub needs_you: u32,
    pub calendar: CalendarReach,
    /// The next meeting that hasn't ended, and who it is with.
    pub next: Option<NextUp>,
    /// Today's meetings after the next one.
    pub later_today: Vec<UpcomingEvent>,
    /// The meetings from tomorrow to the week's end, soonest first.
    pub this_week: Vec<UpcomingEvent>,
    /// When to read the Overview again (Unix ms).
    pub next_change_at: Option<i64>,
}

/// Whether the week's meetings could be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum CalendarReach {
    Shown,
    /// The Calendar integration is off.
    Off,
    /// The calendar couldn't be read.
    Unread,
}

/// Someone's open to-dos for the user to wait on.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct WaitingOn {
    /// Who it is as Roci knows them, else the name the to-do gives.
    pub owner: String,
    /// Their page, when Roci knows them.
    pub entity_id: Option<String>,
    pub todos: Vec<TodoWithReminder>,
}

/// The next meeting and the people Roci knows in it.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct NextUp {
    pub meeting: UpcomingEvent,
    /// It starts today, or is under way.
    pub is_today: bool,
    pub briefs: Vec<PersonBrief>,
}
