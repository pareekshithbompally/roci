//! Calendar events as EventKit gives them. The Mac app reads them and hands them over through `CalendarSource`
//! (docs/adr/0002); reminders and call detection read them from it.

use serde::{Deserialize, Serialize};

use crate::Result;

/// Reads calendar events. The Mac app implements it with EventKit; without one, there are no calendar events.
pub trait CalendarSource: Send + Sync {
    /// Events between two Unix-ms times, across every calendar.
    fn list_events(&self, start_at: i64, end_at: i64) -> Result<Vec<CalendarEvent>>;
}

/// A calendar event from macOS EventKit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CalendarEvent {
    pub event_id: String,
    pub title: String,
    pub start_date: String,
    pub end_date: String,
    /// Wall-clock milliseconds, for schedulers.
    #[serde(default)]
    pub start_ms: f64,
    #[serde(default)]
    pub end_ms: f64,
    pub organizer_name: Option<String>,
    pub organizer_email: Option<String>,
    pub attendees: Vec<Attendee>,
    pub location: Option<String>,
    pub notes: Option<String>,
    pub url: Option<String>,
    pub calendar_name: String,
    /// The calendar's own colour as `#rrggbb` (Calendar.app tints its events with it).
    #[serde(default)]
    pub calendar_color: Option<String>,
    pub is_all_day: bool,
    #[serde(default)]
    pub is_cancelled: bool,
    /// Shown as free time.
    #[serde(default)]
    pub is_free: bool,
    /// The video call link (`meetings::call_links`), filled in Rust after reading.
    #[serde(default)]
    pub meeting_url: Option<String>,
    /// The call service behind `meeting_url` ("Zoom", "Google Meet", …).
    #[serde(default)]
    pub meeting_provider: Option<String>,
}

/// A meeting participant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Attendee {
    pub name: Option<String>,
    pub email: Option<String>,
    pub status: String,
    pub is_organizer: bool,
    pub is_current_user: Option<bool>,
}
