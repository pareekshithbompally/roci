//! The Upcoming screen's week: each occurrence with what Rust decided about it.

use roci_api::types::RecordAction as Action;

use super::{CalendarEvent, convert_all};

/// What an occurrence offers now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum RecordAction {
    Record,
    JoinAndRecord,
}

impl From<Action> for RecordAction {
    fn from(action: Action) -> Self {
        match action {
            Action::Record => Self::Record,
            Action::JoinAndRecord => Self::JoinAndRecord,
        }
    }
}

/// One occurrence as Upcoming shows it.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct UpcomingEvent {
    pub event: CalendarEvent,
    /// `id@start`: one occurrence of a recurring event.
    pub occurrence_key: String,
    /// The meeting recorded from this occurrence.
    pub meeting_id: Option<String>,
    /// Who's invited and hasn't declined: the first few, and how many more.
    pub invitees: Vec<String>,
    pub more_invitees: u32,
    /// The notes as a person reads them.
    pub notes: Option<String>,
    pub action: Option<RecordAction>,
}

impl From<roci_api::UpcomingEvent> for UpcomingEvent {
    fn from(upcoming: roci_api::UpcomingEvent) -> Self {
        Self {
            event: upcoming.event.into(),
            occurrence_key: upcoming.occurrence_key,
            meeting_id: upcoming.meeting_id,
            invitees: upcoming.invitees,
            more_invitees: upcoming.more_invitees,
            notes: upcoming.notes,
            action: upcoming.action.map(Into::into),
        }
    }
}

/// A span of the calendar as Upcoming shows it.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct UpcomingWeek {
    /// The Calendar integration is on.
    pub enabled: bool,
    pub events: Vec<UpcomingEvent>,
    /// When an offer next opens or closes (Unix ms): read the week again then.
    pub next_change_at: Option<i64>,
}

impl From<roci_api::UpcomingWeek> for UpcomingWeek {
    fn from(week: roci_api::UpcomingWeek) -> Self {
        Self {
            enabled: week.enabled,
            events: convert_all(week.events),
            next_change_at: week.next_change_at,
        }
    }
}
