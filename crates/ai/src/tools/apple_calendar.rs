//! apple_calendar: finds and reads the user's calendar events, and suggests new ones or changes, which the user confirms
//! on a card before they are saved ([`Proposal::Event`]).

use std::sync::Arc;
use std::time::Duration;

use futures::future::BoxFuture;
use roci_core::integrations::calendar::{
    CalendarEvent, CalendarSource, EventDraft, Occurrence, list_invitees, read_occurrence_start,
};
use roci_core::meetings::call_links::fill_call_links;
use serde_json::{Value, json};

use super::apple_notes::PERMISSION_TIMEOUT;
use super::{
    AgentTool, AppleApp, AppleResult, Args, Proposal, ToolContext, ToolResult, access_off, core_error, fail,
    format_local_date_time, format_tool_date, local_ms, ok_apple, parse_day, parse_local_date_time, rank_by_words,
    start_of_day_ms, submit_proposal,
};
use crate::Result;

pub const APPLE_CALENDAR_TOOL: &str = "apple_calendar";

const ACTIONS: [&str; 4] = ["find", "read", "create", "update"];
/// The days a find covers when it gives none: a week, or longer to look for something by name.
const DEFAULT_DAYS: i64 = 7;
const DEFAULT_SEARCH_DAYS: i64 = 90;
/// Most events a find returns.
const MAX_EVENTS: usize = 50;
/// How long a new event lasts when no end is given.
const DEFAULT_EVENT_MS: i64 = 60 * 60 * 1000;
/// Wide enough to hold the start of the occurrence being read.
const OCCURRENCE_WINDOW_MS: i64 = 60 * 1000;

const TIME_HELP: &str = "local time YYYY-MM-DDTHH:MM, or YYYY-MM-DD for all day";

pub struct AppleCalendarTool {
    calendar: Arc<dyn CalendarSource>,
    app_name: String,
}

impl AppleCalendarTool {
    pub fn new(calendar: Arc<dyn CalendarSource>, app_name: String) -> Self {
        Self { calendar, app_name }
    }
}

/// When an event starts or ends, as the call gave it.
#[derive(Clone, Copy)]
struct When {
    ms: i64,
    is_day: bool,
}

/// The call, checked.
struct Input {
    query: Option<String>,
    from_date: Option<String>,
    to_date: Option<String>,
    event_id: Option<String>,
    title: Option<String>,
    start: Option<When>,
    end: Option<When>,
    location: Option<String>,
    notes: Option<String>,
    calendar: Option<String>,
}

impl AgentTool for AppleCalendarTool {
    fn name(&self) -> &str {
        APPLE_CALENDAR_TOOL
    }

    fn description(&self) -> String {
        format!(
            "Apple Calendar on the user's Mac. find: events by day or words (no dates: the next {DEFAULT_DAYS} days); the chat lists them, so answer without repeating the list. read: one event with its notes and people. create: suggest a new event. update: suggest a change to one, giving only what changes (a repeating event changes that one time only). Inviting people and deleting aren't possible: say so. {}",
            crate::prompts::tool_results::make_confirmed_on_a_card(&self.app_name)
        )
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "action": { "type": "string", "enum": ACTIONS },
                "from_date": { "type": "string", "description": "find: first day, YYYY-MM-DD." },
                "to_date": { "type": "string", "description": "find: last day, YYYY-MM-DD; left out, only from_date." },
                "query": { "type": "string", "minLength": 1, "description": "find: words in the title, place or people." },
                "event_id": { "type": "string", "minLength": 1, "description": "read / update: copied exactly from find." },
                "title": { "type": "string", "minLength": 1 },
                "start": { "type": "string", "description": format!("create / update: {TIME_HELP}.") },
                "end": { "type": "string", "description": format!("create / update: {TIME_HELP} (its last day). Left out: an hour, or as long as it was.") },
                "location": { "type": "string", "minLength": 1 },
                "notes": { "type": "string", "minLength": 1 },
                "calendar": { "type": "string", "minLength": 1, "description": "create: a calendar's name, only when the user names one." }
            },
            "required": ["action"]
        })
    }

    fn writes(&self) -> bool {
        true
    }

    fn timeout(&self) -> Option<Duration> {
        Some(PERMISSION_TIMEOUT)
    }

    fn deferred(&self) -> bool {
        true
    }

    fn execute<'a>(&'a self, args: Value, context: &'a ToolContext) -> BoxFuture<'a, Result<ToolResult>> {
        Box::pin(async move {
            let mut args = Args::new(args);
            let action = args.require_choice("action", &ACTIONS);
            let input = Input {
                query: args.read_text("query", false),
                from_date: args.read_day("from_date"),
                to_date: args.read_day("to_date"),
                event_id: args.read_text("event_id", matches!(action, Some("read" | "update"))),
                title: args.read_text("title", action == Some("create")),
                start: read_when(&mut args, "start", action == Some("create")),
                end: read_when(&mut args, "end", false),
                location: args.read_text("location", false),
                notes: args.read_text("notes", false),
                calendar: args.read_text("calendar", false),
            };
            if let Some(bad) = args.finish_args(APPLE_CALENDAR_TOOL) {
                return Ok(bad);
            }
            if !self.call(|calendar| calendar.request_access()).await? {
                return Ok(access_off(AppleApp::Calendar));
            }
            match action {
                Some("find") => self.find(input).await,
                Some("read") => self.read(&input.event_id.unwrap_or_default()).await,
                Some("update") => self.update(input, context).await,
                _ => suggest_new(input, context).await,
            }
        })
    }
}

impl AppleCalendarTool {
    async fn call<T: Send + 'static>(
        &self,
        work: impl FnOnce(&dyn CalendarSource) -> roci_core::Result<T> + Send + 'static,
    ) -> Result<T> {
        call_calendar(&self.calendar, work)
            .await
            .map_err(|e| core_error(APPLE_CALENDAR_TOOL, e))
    }

    async fn find(&self, input: Input) -> Result<ToolResult> {
        let Some((start_at, end_at)) = read_range(&input) else {
            return Ok(fail("to_date is before from_date."));
        };
        let mut events = fill_call_links(
            self.call(move |calendar| calendar.list_events(start_at, end_at))
                .await?,
        );
        events.retain(|event| !event.is_cancelled);
        if let Some(query) = &input.query {
            let texts = events
                .into_iter()
                .map(|event| (make_search_text(&event), event))
                .collect();
            events = rank_by_words(texts, query, |(text, _)| text)
                .into_iter()
                .map(|(_, event)| event)
                .collect();
        }
        events.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
        let total = events.len();
        events.truncate(MAX_EVENTS);
        let mut lines = vec![format!(
            "{total} event(s), {} to {}{}.",
            format_tool_date(start_at),
            format_tool_date(end_at - 1),
            if total > MAX_EVENTS {
                format!(" (the first {MAX_EVENTS})")
            } else {
                String::new()
            }
        )];
        lines.extend(events.iter().map(format_event));
        // The card needs when, what and which calendar; what is private to an event stays out of the saved chat.
        for event in &mut events {
            event.notes = None;
            event.attendees.clear();
        }
        Ok(ok_apple(
            lines.join("\n"),
            AppleResult::Events {
                start_at,
                end_at,
                events,
            },
        ))
    }

    async fn find_occurrence(&self, key: &str) -> Result<Option<CalendarEvent>> {
        let Some(start) = read_occurrence_start(key) else {
            return Ok(None);
        };
        let events = self
            .call(move |calendar| calendar.list_events(start, start + OCCURRENCE_WINDOW_MS))
            .await?;
        Ok(fill_call_links(events)
            .into_iter()
            .find(|event| event.occurrence_key() == key))
    }

    async fn read(&self, key: &str) -> Result<ToolResult> {
        let Some(event) = self.find_occurrence(key).await? else {
            return Ok(event_not_found(key));
        };
        let mut lines = vec![format_event(&event)];
        lines.extend(event.meeting_url.as_ref().map(|url| format!("Call: {url}")));
        lines.extend(event.notes.as_ref().map(|notes| format!("Notes:\n{notes}")));
        Ok(super::ok(lines.join("\n"), super::ToolResultMeta::default()))
    }

    async fn update(&self, input: Input, context: &ToolContext) -> Result<ToolResult> {
        let key = input.event_id.clone().unwrap_or_default();
        let Some(event) = self.find_occurrence(&key).await? else {
            return Ok(event_not_found(&key));
        };
        // EventKit's times are whole milliseconds.
        #[allow(clippy::cast_possible_truncation)]
        let (old_start, old_end) = (event.start_ms as i64, event.end_ms as i64);
        let start = input.start.unwrap_or(When {
            ms: old_start,
            is_day: event.is_all_day,
        });
        let end = match input.end {
            Some(end) => end.ms,
            None if start.is_day == event.is_all_day => start.ms + (old_end - old_start),
            None => default_end(start),
        };
        let draft = EventDraft {
            original: Some(Occurrence {
                event_id: event.event_id,
                start_ms: old_start,
                end_ms: old_end,
            }),
            title: input.title.unwrap_or(event.title),
            start_ms: start.ms,
            end_ms: end,
            is_all_day: start.is_day,
            location: input.location.or(event.location),
            notes: input.notes.or(event.notes),
            calendar_name: Some(event.calendar_name),
        };
        submit_event(draft, context).await
    }
}

async fn suggest_new(input: Input, context: &ToolContext) -> Result<ToolResult> {
    let (Some(title), Some(start)) = (input.title, input.start) else {
        return Ok(fail("create needs title and start."));
    };
    let draft = EventDraft {
        original: None,
        title,
        start_ms: start.ms,
        end_ms: input.end.map_or_else(|| default_end(start), |end| end.ms),
        is_all_day: start.is_day,
        location: input.location,
        notes: input.notes,
        calendar_name: input.calendar,
    };
    submit_event(draft, context).await
}

async fn submit_event(draft: EventDraft, context: &ToolContext) -> Result<ToolResult> {
    if draft.end_ms < draft.start_ms {
        return Ok(fail("end is before start."));
    }
    submit_proposal(Proposal::Event(draft), context).await
}

/// An event to add or change in one line, as the model reads it.
pub(super) fn describe_event_draft(draft: &EventDraft) -> String {
    let verb = if draft.original.is_some() { "change" } else { "add" };
    format!(
        "{verb} event \"{}\", {} to {}{}",
        draft.title,
        format_local_date_time(draft.start_ms),
        format_local_date_time(draft.end_ms),
        if draft.is_all_day { ", all day" } else { "" }
    )
}

/// Saves a change the user approved.
pub async fn commit_event(calendar: &Arc<dyn CalendarSource>, draft: &EventDraft) -> Result<()> {
    let draft = draft.clone();
    Ok(call_calendar(calendar, move |calendar| calendar.save_event(&draft)).await?)
}

/// Runs `work` where it may block.
async fn call_calendar<T: Send + 'static>(
    calendar: &Arc<dyn CalendarSource>,
    work: impl FnOnce(&dyn CalendarSource) -> roci_core::Result<T> + Send + 'static,
) -> roci_core::Result<T> {
    let calendar = Arc::clone(calendar);
    tokio::task::spawn_blocking(move || work(calendar.as_ref())).await?
}

fn default_end(start: When) -> i64 {
    if start.is_day {
        start.ms
    } else {
        start.ms + DEFAULT_EVENT_MS
    }
}

fn read_when(args: &mut Args, field: &str, required: bool) -> Option<When> {
    let text = args.read_text(field, required)?;
    let when = if parse_day(&text).is_some() {
        start_of_day_ms(&text, 0).map(|ms| When { ms, is_day: true })
    } else {
        parse_local_date_time(&text)
            .and_then(local_ms)
            .map(|ms| When { ms, is_day: false })
    };
    if when.is_none() {
        args.add_problem(field, format!("Use {TIME_HELP}."));
    }
    when
}

/// The times a find covers; None when they end before they start.
fn read_range(input: &Input) -> Option<(i64, i64)> {
    let today = format_local_date_time(roci_core::now_ms());
    let from = input.from_date.as_deref().unwrap_or(&today[..10]);
    let start = start_of_day_ms(from, 0)?;
    let end = match (&input.to_date, &input.from_date, &input.query) {
        (Some(to), ..) => start_of_day_ms(to, 1)?,
        (None, Some(_), _) => start_of_day_ms(from, 1)?,
        (None, None, Some(_)) => start_of_day_ms(from, DEFAULT_SEARCH_DAYS)?,
        (None, None, None) => start_of_day_ms(from, DEFAULT_DAYS)?,
    };
    (end > start).then_some((start, end))
}

fn make_search_text(event: &CalendarEvent) -> String {
    let people = event
        .attendees
        .iter()
        .flat_map(|a| [a.name.as_deref(), a.email.as_deref()]);
    [Some(event.title.as_str()), event.location.as_deref()]
        .into_iter()
        .chain(people)
        .flatten()
        .collect::<Vec<_>>()
        .join(" ")
}

/// One event as the model reads it.
#[allow(clippy::cast_possible_truncation)]
fn format_event(event: &CalendarEvent) -> String {
    let start = event.start_ms as i64;
    let time = if event.is_all_day {
        "all day".to_owned()
    } else {
        format!(
            "{} to {}",
            format_local_date_time(start),
            format_local_date_time(event.end_ms as i64)
        )
    };
    let (people, more) = list_invitees(event);
    let mut facts = vec![format!("calendar {}", event.calendar_name)];
    facts.extend(event.location.as_ref().map(|place| format!("at {place}")));
    if !people.is_empty() {
        let rest = if more > 0 {
            format!(" and {more} more")
        } else {
            String::new()
        };
        facts.push(format!("with {}{rest}", people.join(", ")));
    }
    format!(
        "- {}, {time}: \"{}\" ({}). Event ID: {}",
        format_tool_date(start),
        event.title,
        facts.join("; "),
        event.occurrence_key()
    )
}

fn event_not_found(key: &str) -> ToolResult {
    fail(format!(
        "No event has the ID \"{key}\" (moved or deleted?). Get event IDs from find."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::testing::chat_context;

    /// One meeting, at 15:00 for half an hour, private notes on it.
    struct FakeCalendar {
        allowed: bool,
    }

    fn at(text: &str) -> i64 {
        parse_local_date_time(text).and_then(local_ms).unwrap()
    }

    impl CalendarSource for FakeCalendar {
        fn request_access(&self) -> roci_core::Result<bool> {
            Ok(self.allowed)
        }
        #[allow(clippy::cast_precision_loss)]
        fn list_events(&self, start_at: i64, end_at: i64) -> roci_core::Result<Vec<CalendarEvent>> {
            let (start, end) = (at("2030-01-04T15:00"), at("2030-01-04T15:30"));
            if start >= end_at || end <= start_at {
                return Ok(Vec::new());
            }
            Ok(vec![CalendarEvent {
                event_id: "e1".into(),
                title: "Pricing review".into(),
                start_date: String::new(),
                end_date: String::new(),
                start_ms: start as f64,
                end_ms: end as f64,
                organizer_name: None,
                organizer_email: None,
                attendees: Vec::new(),
                location: Some("Room 2".into()),
                notes: Some("salary talk".into()),
                url: None,
                calendar_name: "Work".into(),
                calendar_color: None,
                is_all_day: false,
                is_cancelled: false,
                is_free: false,
                meeting_url: None,
                meeting_provider: None,
            }])
        }
        fn save_event(&self, _draft: &EventDraft) -> roci_core::Result<()> {
            panic!("saved without the user")
        }
    }

    fn tool(allowed: bool) -> AppleCalendarTool {
        AppleCalendarTool::new(Arc::new(FakeCalendar { allowed }), "TestApp".into())
    }

    #[tokio::test]
    async fn a_found_event_moves_only_once_the_user_agrees_and_keeps_its_length_and_place() {
        let (context, approval) = chat_context();
        let found = tool(true)
            .execute(json!({"action": "find", "from_date": "2030-01-04"}), &context)
            .await
            .unwrap();
        let id = found.content.split("Event ID: ").nth(1).unwrap().trim().to_owned();
        let Some(AppleResult::Events { events, .. }) = found.meta.apple else {
            panic!("no events card");
        };
        assert_eq!((events.len(), events[0].notes.as_deref()), (1, None));

        let change = json!({"action": "update", "event_id": id, "start": "2030-01-04T16:00"});
        let result = tool(true).execute(change, &context).await.unwrap();
        assert!(result.content.starts_with("Proposed"), "{}", result.content);
        let expected = EventDraft {
            original: Some(Occurrence {
                event_id: "e1".into(),
                start_ms: at("2030-01-04T15:00"),
                end_ms: at("2030-01-04T15:30"),
            }),
            title: "Pricing review".into(),
            start_ms: at("2030-01-04T16:00"),
            end_ms: at("2030-01-04T16:30"),
            is_all_day: false,
            location: Some("Room 2".into()),
            notes: Some("salary talk".into()),
            calendar_name: Some("Work".into()),
        };
        assert_eq!(approval.asked.lock().as_slice(), [Proposal::Event(expected)]);
    }

    #[tokio::test]
    async fn access_off_and_bad_times_change_nothing() {
        let (context, approval) = chat_context();
        let new = json!({"action": "create", "title": "Lunch", "start": "2030-01-04T13:00"});
        let off = tool(false).execute(new, &context).await.unwrap();
        let app = AppleApp::Calendar;
        assert_eq!(
            (off.is_error, off.meta.apple),
            (true, Some(AppleResult::AccessOff { app }))
        );
        for bad in [
            json!({"action": "create", "title": "Lunch", "start": "tomorrow"}),
            json!({"action": "create", "title": "Lunch", "start": "2030-01-04T13:00", "end": "2030-01-04T12:00"}),
            json!({"action": "update", "event_id": "gone@1", "title": "Lunch"}),
        ] {
            assert!(tool(true).execute(bad, &context).await.unwrap().is_error);
        }
        assert!(approval.asked.lock().is_empty());
    }
}
