//! The Upcoming screen's week: each occurrence with what Rust decided about it.

use serde::{Deserialize, Serialize};

use crate::CalendarEvent;

/// What an occurrence offers now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum RecordAction {
    Record,
    JoinAndRecord,
}

/// One occurrence as Upcoming shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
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

/// A span of the calendar as Upcoming shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct UpcomingWeek {
    /// The Calendar integration is on.
    pub enabled: bool,
    pub events: Vec<UpcomingEvent>,
    /// When an offer next opens or closes (Unix ms): read the week again then.
    pub next_change_at: Option<i64>,
}
