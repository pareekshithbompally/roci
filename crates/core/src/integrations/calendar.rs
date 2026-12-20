//! Calendar events as EventKit gives them, and the rules every screen and reminder shares.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::Result;
use crate::meetings::calendar_meta::CalendarMeta;

/// How many invitees an event lists before "+N".
pub const INVITEES_SHOWN: usize = 5;

/// Reads and writes calendar events. The Mac app implements it with EventKit; without one, there are no calendar events.
pub trait CalendarSource: Send + Sync {
    /// Whether the calendar may be used, asking the user while undecided.
    fn request_access(&self) -> Result<bool>;
    /// Events between two Unix-ms times, across every calendar.
    fn list_events(&self, start_at: i64, end_at: i64) -> Result<Vec<CalendarEvent>>;
    /// Adds an event, or changes the one occurrence `draft.original` names.
    fn save_event(&self, draft: &EventDraft) -> Result<()>;
}

/// An event to add or change, whole: what it will be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct EventDraft {
    /// The occurrence it changes; None for a new event.
    pub original: Option<Occurrence>,
    pub title: String,
    /// Unix ms; an all-day event's are its first and last days' starts.
    pub start_ms: i64,
    pub end_ms: i64,
    pub is_all_day: bool,
    pub location: Option<String>,
    pub notes: Option<String>,
    /// The calendar a new event goes to (None: the user's default), or the one it is in.
    pub calendar_name: Option<String>,
}

/// One occurrence of a saved event, when it is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Occurrence {
    pub event_id: String,
    pub start_ms: i64,
    pub end_ms: i64,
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

/// How a person invited is shown: their name, else their address; None when both are blank.
pub fn pick_label<'a>(name: Option<&'a str>, email: Option<&'a str>) -> Option<&'a str> {
    [name, email]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|text| !text.is_empty())
}

impl Attendee {
    pub fn label(&self) -> Option<&str> {
        pick_label(self.name.as_deref(), self.email.as_deref())
    }

    pub fn is_declined(&self) -> bool {
        self.status == "declined"
    }
}

/// One occurrence of an event (a recurring event's share its id): `id@start`, as reminders and recordings key it.
pub fn occurrence_key(event_id: &str, start_at: i64) -> String {
    format!("{event_id}@{start_at}")
}

/// The start in an occurrence's key.
pub fn read_occurrence_start(key: &str) -> Option<i64> {
    key.rsplit_once('@')?.1.parse().ok()
}

impl CalendarEvent {
    pub fn occurrence_key(&self) -> String {
        occurrence_key(&self.event_id, self.start_ms as i64)
    }
}

/// What an event offers to do now: record it, or open its call and record it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordAction {
    Record,
    JoinAndRecord,
}

/// Record from `lead_ms` before the start until the end.
pub fn read_record_action(
    event: &CalendarEvent,
    now: i64,
    lead_ms: i64,
    recording: bool,
    recorded: bool,
) -> Option<RecordAction> {
    let open = now >= event.start_ms as i64 - lead_ms && now < event.end_ms as i64;
    (open && !recording && !recorded && !event.is_all_day).then_some(match event.meeting_url {
        Some(_) => RecordAction::JoinAndRecord,
        None => RecordAction::Record,
    })
}

/// The next moment any event's offer opens or closes, so a screen re-reads then rather than on a clock.
pub fn find_next_change_at(events: &[CalendarEvent], now: i64, lead_ms: i64) -> Option<i64> {
    events
        .iter()
        .filter(|event| !event.is_all_day)
        .flat_map(|event| [event.start_ms as i64 - lead_ms, event.end_ms as i64])
        .filter(|at| *at > now)
        .min()
}

/// Today's start, tomorrow's, and the end of `days` days from today, on this Mac's clock, as Unix ms.
#[derive(Debug, Clone, Copy)]
pub struct LocalDays {
    pub today: i64,
    pub tomorrow: i64,
    pub end: i64,
}

/// The days from today on this Mac's clock, `days` of them.
pub fn read_local_days(days: i64) -> Result<LocalDays> {
    let failed = |error: jiff::Error| crate::Error::Internal(error.to_string());
    let today = jiff::ZonedDateTime::now().start_of_day().map_err(failed)?;
    let tomorrow = today.tomorrow().and_then(|day| day.start_of_day()).map_err(failed)?;
    let end = today.checked_add(jiff::Span::new().days(days)).map_err(failed)?;
    Ok(LocalDays {
        today: today.timestamp().as_millisecond(),
        tomorrow: tomorrow.timestamp().as_millisecond(),
        end: end.timestamp().as_millisecond(),
    })
}

/// The people invited who haven't declined, by name (else address): the first `INVITEES_SHOWN`, and how many more.
pub fn list_invitees(event: &CalendarEvent) -> (Vec<String>, u32) {
    let people: Vec<String> = event
        .attendees
        .iter()
        .filter(|attendee| !attendee.is_declined())
        .filter_map(Attendee::label)
        .map(str::to_string)
        .collect();
    let more = people.len().saturating_sub(INVITEES_SHOWN);
    (
        people.into_iter().take(INVITEES_SHOWN).collect(),
        u32::try_from(more).unwrap_or(u32::MAX),
    )
}

/// What is stripped from an event's notes: HTML tags, separator rules, Google Meet's and Teams' boilerplate.
static NOTES_NOISE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"<[^>]*>|[-─~:_=]{4,}|(?i:join with google meet|(?:get|learn) more info(?:rmation)? about meet at:?|learn more about meet at:?|please do not edit this section\.?)",
    )
    .ok()
});
static URLS: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"https?://[^\s)>]+").ok());
static BLANK_RUNS: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\n{3,}").ok());

/// `text` with every match of `pattern` replaced (unchanged when the pattern didn't build).
fn replace_all(text: &str, pattern: &LazyLock<Option<Regex>>, with: &str) -> String {
    pattern
        .as_ref()
        .map_or_else(|| text.to_string(), |regex| regex.replace_all(text, with).into_owned())
}

/// An event's notes as a person reads them: without HTML, separators and call boilerplate.
pub fn clean_event_notes(notes: &str, meeting_url: Option<&str>) -> Option<String> {
    let mut text = notes.to_string();
    if meeting_url.is_some() {
        text = replace_all(&text, &URLS, "");
    }
    let text = replace_all(&replace_all(&text, &NOTES_NOISE, ""), &BLANK_RUNS, "\n\n");
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// The meeting recorded from each of `events`' occurrences, by occurrence key (the newest when one was recorded twice).
pub fn find_recorded_meetings(conn: &Connection, events: &[CalendarEvent]) -> Result<HashMap<String, String>> {
    let ids: Vec<&str> = events.iter().map(|event| event.event_id.as_str()).collect();
    let ids = serde_json::to_string(&ids)?;
    let mut found: HashMap<String, (i64, String)> = HashMap::new();
    let mut statement = conn.prepare(
        "SELECT id, calendar_event_id, calendar_meta, created_at FROM meetings
         WHERE calendar_event_id IN (SELECT value FROM json_each(?1))",
    )?;
    let rows = statement.query_map([ids], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Option<String>>(2)?,
            row.get::<_, i64>(3)?,
        ))
    })?;
    for row in rows {
        let (meeting_id, event_id, meta, created_at) = row?;
        let Some(start) = CalendarMeta::read(meta.as_deref())
            .and_then(|meta| meta.scheduled_start)
            .and_then(|start| start.parse::<jiff::Timestamp>().ok())
        else {
            continue;
        };
        let key = occurrence_key(&event_id, start.as_millisecond());
        if found.get(&key).is_none_or(|(at, _)| created_at > *at) {
            found.insert(key, (created_at, meeting_id));
        }
    }
    Ok(found.into_iter().map(|(key, (_, id))| (key, id)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meetings::open_test_db;

    fn event(start: i64, end: i64, url: Option<&str>) -> CalendarEvent {
        CalendarEvent {
            event_id: "e".into(),
            title: "Sync".into(),
            start_date: jiff::Timestamp::from_millisecond(start).unwrap().to_string(),
            end_date: jiff::Timestamp::from_millisecond(end).unwrap().to_string(),
            start_ms: start as f64,
            end_ms: end as f64,
            organizer_name: None,
            organizer_email: None,
            attendees: Vec::new(),
            location: None,
            notes: None,
            url: None,
            calendar_name: "Work".into(),
            calendar_color: None,
            is_all_day: false,
            is_cancelled: false,
            is_free: false,
            meeting_url: url.map(str::to_string),
            meeting_provider: None,
        }
    }

    /// The record window, as the old app had it: lead time before the start until the end.
    #[test]
    fn record_is_offered_from_the_lead_time_until_the_end() {
        let lead = 120_000;
        let plain = event(1_000_000, 2_000_000, None);
        let call = event(1_000_000, 2_000_000, Some("https://zoom.us/j/1"));
        let cases = [
            (&plain, 1_000_000 - lead - 1, false, false, None),
            (&plain, 1_000_000 - lead, false, false, Some(RecordAction::Record)),
            (&call, 1_500_000, false, false, Some(RecordAction::JoinAndRecord)),
            (&plain, 2_000_000, false, false, None),
            (&plain, 1_500_000, true, false, None),
            (&plain, 1_500_000, false, true, None),
        ];
        for (event, now, recording, recorded, want) in cases {
            assert_eq!(
                read_record_action(event, now, lead, recording, recorded),
                want,
                "at {now}"
            );
        }
        assert_eq!(
            find_next_change_at(std::slice::from_ref(&plain), 0, lead),
            Some(1_000_000 - lead)
        );
        assert_eq!(find_next_change_at(&[plain], 1_500_000, lead), Some(2_000_000));
    }

    #[test]
    fn notes_lose_html_separators_and_call_boilerplate() {
        let notes = "<p>Agenda: pricing</p>\n\n\n\n-::~:~::~:~:~::-\nJoin with Google Meet https://meet.google.com/abc\nPlease do not edit this section.";
        assert_eq!(
            clean_event_notes(notes, Some("https://meet.google.com/abc")).as_deref(),
            Some("Agenda: pricing")
        );
        assert_eq!(
            clean_event_notes("See https://x.com/doc", None).as_deref(),
            Some("See https://x.com/doc")
        );
        assert_eq!(clean_event_notes("<br>", None), None);
    }

    /// A recorded meeting marks only its own occurrence of a recurring event; recorded twice, the newest wins.
    #[test]
    fn a_recording_matches_its_occurrence_newest_first() {
        let conn = open_test_db();
        let monday = event(1_765_180_800_000, 1_765_182_600_000, None);
        let tuesday = event(1_765_267_200_000, 1_765_269_000_000, None);
        let meta = |e: &CalendarEvent| format!(r#"{{"scheduledStart":"{}"}}"#, e.start_date);
        conn.execute(
            "INSERT INTO meetings (id, title, calendar_event_id, calendar_meta, created_at, updated_at)
             VALUES ('m1', 'a', 'e', ?1, 1, 1), ('m2', 'b', 'e', ?1, 2, 2)",
            [meta(&monday)],
        )
        .unwrap();
        let found = find_recorded_meetings(&conn, &[monday.clone(), tuesday.clone()]).unwrap();
        assert_eq!(found.get(&monday.occurrence_key()).map(String::as_str), Some("m2"));
        assert!(!found.contains_key(&tuesday.occurrence_key()));
    }
}
