//! The Upcoming screen's week: the calendar's events with every rule applied here, so the app only lays them out.

use roci_core::integrations::calendar::{
    CalendarEvent, RecordAction, clean_event_notes, find_next_change_at, find_recorded_meetings, list_invitees,
    read_record_action,
};
use roci_core::recording::is_recording;
use roci_core::settings::integrations::{IntegrationKind, is_integration_on};
use roci_core::settings::notification_prefs::read_notification_prefs;
use roci_core::settings::read_settings;

use crate::{ApiResult, Backend};

const MINUTE_MS: i64 = 60_000;

/// One occurrence as Upcoming shows it.
#[derive(Debug, Clone)]
pub struct UpcomingEvent {
    pub event: CalendarEvent,
    /// `id@start`: one occurrence of a recurring event.
    pub occurrence_key: String,
    /// The meeting recorded from this occurrence (the newest, if twice).
    pub meeting_id: Option<String>,
    /// Who's invited and hasn't declined: the first few, and how many more.
    pub invitees: Vec<String>,
    pub more_invitees: u32,
    /// The notes as a person reads them.
    pub notes: Option<String>,
    /// What it offers now: Record, Join & Record, or nothing.
    pub action: Option<RecordAction>,
}

/// A span of the calendar as Upcoming shows it.
#[derive(Debug, Clone, Default)]
pub struct UpcomingWeek {
    /// The Calendar integration is on; off, there are no events and the screen says so.
    pub enabled: bool,
    /// By start, cancelled ones left out.
    pub events: Vec<UpcomingEvent>,
    /// When an offer next opens or closes: read the week again then.
    pub next_change_at: Option<i64>,
}

impl Backend {
    /// The events between two Unix-ms times, each with its recorded meeting, invitees, notes and what it offers now.
    pub async fn list_upcoming(&self, start_at: i64, end_at: i64) -> ApiResult<UpcomingWeek> {
        let settings = read_settings(self.store()).await?;
        if !is_integration_on(&settings, IntegrationKind::Calendar) {
            return Ok(UpcomingWeek::default());
        }
        let lead_ms = i64::from(read_notification_prefs(&settings).meeting_lead_minutes) * MINUTE_MS;
        let mut events: Vec<CalendarEvent> = self
            .list_calendar_events(start_at, end_at)
            .await?
            .into_iter()
            .filter(|event| !event.is_cancelled)
            .collect();
        events.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
        let lookup = events.clone();
        let recorded = self
            .store()
            .read_blocking(move |conn| find_recorded_meetings(conn, &lookup))
            .await?;
        let now = roci_core::now_ms();
        let recording = is_recording();
        let next_change_at = find_next_change_at(&events, now, lead_ms);
        let events = events
            .into_iter()
            .map(|event| {
                let occurrence_key = event.occurrence_key();
                let meeting_id = recorded.get(&occurrence_key).cloned();
                let (invitees, more_invitees) = list_invitees(&event);
                UpcomingEvent {
                    notes: event
                        .notes
                        .as_deref()
                        .and_then(|notes| clean_event_notes(notes, event.meeting_url.as_deref())),
                    action: read_record_action(&event, now, lead_ms, recording, meeting_id.is_some()),
                    occurrence_key,
                    meeting_id,
                    invitees,
                    more_invitees,
                    event,
                }
            })
            .collect();
        Ok(UpcomingWeek {
            enabled: true,
            events,
            next_change_at,
        })
    }
}
