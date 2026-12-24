//! The Agenda's Overview, every list as Rust ordered it.

use roci_core::knowledge;

use super::{EntityHit, MeetingRow, PersonBrief, RoutineRun, TodoWithReminder, UpcomingEvent, convert_all};

/// What the Overview shows.
#[derive(Debug, Clone, uniffi::Record)]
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

impl From<roci_api::Overview> for Overview {
    fn from(overview: roci_api::Overview) -> Self {
        let lists = overview.lists;
        Self {
            to_approve: convert_all(overview.to_approve),
            new_results: convert_all(overview.new_results),
            late: convert_all(lists.late),
            due_today: convert_all(lists.due_today),
            failed: convert_all(lists.failed),
            waiting: convert_all(lists.waiting),
            discussed: convert_all(lists.discussed),
            needs_you: overview.needs_you,
            calendar: overview.calendar.into(),
            next: overview.next.map(Into::into),
            later_today: convert_all(overview.later_today),
            this_week: convert_all(overview.this_week),
            next_change_at: overview.next_change_at,
        }
    }
}

/// Whether the week's meetings could be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum CalendarReach {
    Shown,
    /// The Calendar integration is off.
    Off,
    /// The calendar couldn't be read.
    Unread,
}

impl From<roci_api::CalendarReach> for CalendarReach {
    fn from(reach: roci_api::CalendarReach) -> Self {
        match reach {
            roci_api::CalendarReach::Shown => Self::Shown,
            roci_api::CalendarReach::Off => Self::Off,
            roci_api::CalendarReach::Unread => Self::Unread,
        }
    }
}

/// Someone's open to-dos for the user to wait on.
#[derive(Debug, Clone, uniffi::Record)]
pub struct WaitingOn {
    /// Who it is as Roci knows them, else the name the to-do gives.
    pub owner: String,
    /// Their page, when Roci knows them.
    pub entity_id: Option<String>,
    pub todos: Vec<TodoWithReminder>,
}

impl From<knowledge::WaitingOn> for WaitingOn {
    fn from(waiting: knowledge::WaitingOn) -> Self {
        Self {
            owner: waiting.owner,
            entity_id: waiting.entity_id.map(|id| id.0),
            todos: convert_all(waiting.todos),
        }
    }
}

/// The next meeting and the people Roci knows in it.
#[derive(Debug, Clone, uniffi::Record)]
pub struct NextUp {
    pub meeting: UpcomingEvent,
    /// It starts today, or is under way.
    pub is_today: bool,
    pub briefs: Vec<PersonBrief>,
}

impl From<roci_api::NextUp> for NextUp {
    fn from(next: roci_api::NextUp) -> Self {
        Self {
            meeting: next.meeting.into(),
            is_today: next.is_today,
            briefs: convert_all(next.briefs),
        }
    }
}
