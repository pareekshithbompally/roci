//! Calendar meeting reminders, as the old app gave them: on each calendar, settings or recording change, macOS is handed
//! the reminders to deliver as scheduled notifications (so they arrive while Roci is idle), each with Record, Join &
//! record (when the invitation has a call link) and Not now. The schedule itself is core's `ReminderScheduler`; this
//! runs it and answers the buttons.

use std::collections::HashMap;
use std::sync::{Arc, Weak};

use parking_lot::Mutex;
use serde::Deserialize;
use tokio::sync::Notify;
use tokio::sync::broadcast::error::RecvError;

use roci_core::events::Event;
use roci_core::integrations::calendar::{CalendarEvent, CalendarSource};
use roci_core::integrations::notifications::{Action, Category, Notice, Notifications, Response};
use roci_core::meetings::call_detection;
use roci_core::meetings::reminder_schedule::{
    CalendarMeeting, LATE_GRACE_MS, ReminderScheduler, ReminderUpdate, list_calendar_meetings, minutes_until,
};
use roci_core::settings::values;
use roci_core::store::Store;

use crate::events::{ApiEvent, OwnEvents};

/// Events read behind now: meetings still in progress (late reminders).
const READ_BEHIND_MS: i64 = 60 * 60 * 1_000;
/// Events read ahead: past a day, so the next midnight's reread always has tomorrow covered.
const READ_AHEAD_MS: i64 = 36 * 60 * 60 * 1_000;

const ID_PREFIX: &str = "meeting:";
const CATEGORY: &str = "meeting";
const CATEGORY_WITH_LINK: &str = "meeting_link";
const ACTION_RECORD: &str = "record";
const ACTION_JOIN_RECORD: &str = "join_record";
const ACTION_NOT_NOW: &str = "not_now";

const CALENDAR_SETTING: &str = "calendarIntegration";
const NOTIFICATIONS_SETTING: &str = "notifications";
/// The old app's default lead, when Settings › Notifications was never saved.
const DEFAULT_LEAD_MINUTES: i64 = 2;
const MINUTE_MS: i64 = 60_000;

/// Settings › Integrations › Calendar's switch.
#[derive(Deserialize, Default)]
struct CalendarSetting {
    #[serde(default)]
    enabled: bool,
}

/// The parts of Settings › Notifications reminders follow.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReminderSetting {
    #[serde(default = "default_on")]
    meeting_reminders: bool,
    #[serde(default = "default_lead")]
    meeting_lead_minutes: i64,
}

impl Default for ReminderSetting {
    fn default() -> Self {
        Self {
            meeting_reminders: true,
            meeting_lead_minutes: DEFAULT_LEAD_MINUTES,
        }
    }
}

fn default_on() -> bool {
    true
}

fn default_lead() -> i64 {
    DEFAULT_LEAD_MINUTES
}

#[derive(Default)]
struct State {
    /// Reminders are on: the calendar integration and the Notifications switch both.
    enabled: bool,
    lead_ms: i64,
    recording: bool,
    scheduler: ReminderScheduler,
    meetings: Vec<CalendarMeeting>,
    /// The events behind `meetings`, by id: what Record hands the app.
    events: HashMap<String, CalendarEvent>,
}

/// The running reminders. Created once at startup; wakes on every change that could move a reminder.
pub(crate) struct MeetingReminders {
    state: Mutex<State>,
    /// Holds a permit when woken mid-refresh, so no change is missed.
    wake: Arc<Notify>,
    store: Store,
    calendar: Arc<dyn CalendarSource>,
    notifications: Arc<Notifications>,
    own_events: OwnEvents,
}

impl MeetingReminders {
    /// Starts reminders when there is a calendar to read; None without one.
    pub(crate) fn start(
        store: &Store,
        calendar: Option<Arc<dyn CalendarSource>>,
        notifications: &Arc<Notifications>,
        own_events: &OwnEvents,
    ) -> Option<Arc<Self>> {
        let reminders = Arc::new(Self {
            state: Mutex::default(),
            wake: Arc::new(Notify::new()),
            store: store.clone(),
            calendar: calendar?,
            notifications: notifications.clone(),
            own_events: own_events.clone(),
        });
        notifications.add_categories(&categories());
        // macOS keeps reminders queued by an earlier run; this run's first pass queues what still applies.
        notifications.remove_pending_with_prefix(ID_PREFIX);
        let answering = Arc::downgrade(&reminders);
        notifications.on_response_received(move |response| {
            if let Some(reminders) = answering.upgrade() {
                reminders.answer(response);
            }
        });
        follow_changes(Arc::downgrade(&reminders), store, own_events);
        tokio::spawn(run(Arc::downgrade(&reminders)));
        Some(reminders)
    }

    /// Something that may move a reminder changed: the worker rereads and reconciles.
    pub(crate) fn changed(&self) {
        self.wake.notify_one();
    }

    fn set_recording(&self, recording: bool) {
        self.state.lock().recording = recording;
        self.changed();
    }

    /// Rereads the settings and the calendar, then hands macOS what changed.
    async fn refresh(&self) {
        let calendar = self.read_setting::<CalendarSetting>(CALENDAR_SETTING).await.enabled;
        let setting = self.read_setting::<ReminderSetting>(NOTIFICATIONS_SETTING).await;
        let events = if calendar { self.read_events().await } else { Vec::new() };
        let now = now_ms();
        let updates = {
            let mut state = self.state.lock();
            state.enabled = calendar && setting.meeting_reminders;
            state.lead_ms = setting.meeting_lead_minutes.max(0) * MINUTE_MS;
            state.meetings = list_calendar_meetings(&events);
            state.events = events
                .into_iter()
                .map(|event| (event.event_id.clone(), event))
                .collect();
            let meetings = if state.enabled {
                state.meetings.clone()
            } else {
                Vec::new()
            };
            let (lead_ms, recording) = (state.lead_ms, state.recording);
            state.scheduler.reconcile(&meetings, now, lead_ms, recording)
        };
        for update in updates {
            self.apply(update);
        }
    }

    async fn read_setting<T: for<'de> Deserialize<'de> + Default>(&self, key: &'static str) -> T {
        let text = self
            .store
            .run_blocking(move |conn| values::get_setting(conn, key))
            .await;
        match text {
            Ok(Some(text)) => serde_json::from_str(&text).unwrap_or_default(),
            Ok(None) => T::default(),
            Err(error) => {
                tracing::warn!("meeting reminders: {key} not read: {error}");
                T::default()
            }
        }
    }

    async fn read_events(&self) -> Vec<CalendarEvent> {
        let calendar = self.calendar.clone();
        let now = now_ms();
        let read = tokio::task::spawn_blocking(move || calendar.list_events(now - READ_BEHIND_MS, now + READ_AHEAD_MS));
        match read.await {
            Ok(Ok(events)) => events,
            Ok(Err(error)) => {
                tracing::info!("meeting reminders: calendar not read: {error}");
                Vec::new()
            }
            Err(error) => {
                tracing::warn!("meeting reminders: calendar read stopped: {error}");
                Vec::new()
            }
        }
    }

    fn apply(&self, update: ReminderUpdate) {
        match update {
            ReminderUpdate::Schedule(meeting, at_ms) => {
                self.notifications.schedule_notice(notice(&meeting, at_ms), at_ms);
            }
            ReminderUpdate::Withdraw(occurrence) => {
                self.notifications.remove_notices(&[format!("{ID_PREFIX}{occurrence}")]);
            }
        }
    }

    /// A reminder's button: Record or Join & record asks the app to record the meeting; any button stops the meeting's
    /// call from being offered again (call detection).
    fn answer(&self, response: &Response) {
        let Some(occurrence) = response.id.strip_prefix(ID_PREFIX) else {
            return;
        };
        let join = match response.action.as_str() {
            ACTION_RECORD => false,
            ACTION_JOIN_RECORD => true,
            ACTION_NOT_NOW => {
                self.answered(occurrence);
                return;
            }
            _ => return,
        };
        let Some(event) = self.answered(occurrence) else {
            return;
        };
        if self.state.lock().recording {
            tracing::info!("meeting reminders: already recording; Record ignored");
            return;
        }
        self.own_events
            .send_event(ApiEvent::MeetingRecordRequested { event, join });
    }

    /// Marks the occurrence answered and snoozes its call; returns its event.
    fn answered(&self, occurrence: &str) -> Option<CalendarEvent> {
        let mut state = self.state.lock();
        state.scheduler.mark_answered(occurrence);
        let meeting = state
            .meetings
            .iter()
            .find(|meeting| meeting.occurrence() == occurrence)?
            .clone();
        let (keys, until_ms) = call_snooze(&meeting);
        call_detection::snooze_calendar_call(keys, until_ms);
        state.events.get(&meeting.id).cloned()
    }

    fn next_deadline_at(&self) -> Option<i64> {
        self.state.lock().scheduler.next_deadline_at()
    }
}

/// Rereads on each wake, and at the next deadline (a shown reminder to withdraw).
async fn run(reminders: Weak<MeetingReminders>) {
    loop {
        let Some(this) = reminders.upgrade() else { return };
        this.refresh().await;
        let wait = this
            .next_deadline_at()
            .map(|at| u64::try_from(at - now_ms()).unwrap_or(0));
        let wake = this.wake.clone();
        // Not holding the reminders while asleep, so they end with the backend.
        drop(this);
        match wait {
            Some(ms) => {
                let _ = tokio::time::timeout(std::time::Duration::from_millis(ms), wake.notified()).await;
            }
            None => wake.notified().await,
        }
    }
}

/// Wakes the worker on the settings it follows, recording starting or stopping, and the calendar changing.
fn follow_changes(reminders: Weak<MeetingReminders>, store: &Store, own_events: &OwnEvents) {
    let mut core = store.events().subscribe_events();
    let watching = reminders.clone();
    tokio::spawn(async move {
        loop {
            let event = core.recv().await;
            let Some(reminders) = watching.upgrade() else { return };
            match event {
                Ok(Event::SettingChanged { key }) if key == CALENDAR_SETTING || key == NOTIFICATIONS_SETTING => {
                    reminders.changed();
                }
                Ok(Event::RecordingStarted { .. }) => reminders.set_recording(true),
                Ok(Event::RecordingStopped { .. }) => reminders.set_recording(false),
                Ok(_) => {}
                Err(RecvError::Lagged(_)) => reminders.changed(),
                Err(RecvError::Closed) => return,
            }
        }
    });
    let mut own = own_events.subscribe_events();
    tokio::spawn(async move {
        loop {
            let event = own.recv().await;
            let Some(reminders) = reminders.upgrade() else { return };
            match event {
                Ok(ApiEvent::CalendarChanged) | Err(RecvError::Lagged(_)) => reminders.changed(),
                Ok(_) => {}
                Err(RecvError::Closed) => return,
            }
        }
    });
}

fn categories() -> [Category; 2] {
    let action = |id: &str, title: &str| Action {
        id: id.into(),
        title: title.into(),
    };
    [
        Category {
            id: CATEGORY.into(),
            actions: vec![action(ACTION_RECORD, "Record"), action(ACTION_NOT_NOW, "Not now")],
        },
        Category {
            id: CATEGORY_WITH_LINK.into(),
            actions: vec![
                action(ACTION_RECORD, "Record"),
                action(ACTION_JOIN_RECORD, "Join & record"),
                action(ACTION_NOT_NOW, "Not now"),
            ],
        },
    ]
}

fn notice(meeting: &CalendarMeeting, at_ms: i64) -> Notice {
    Notice {
        id: format!("{ID_PREFIX}{}", meeting.occurrence()),
        title: meeting.display_title(),
        body: body(meeting, at_ms),
        category: Some(
            if meeting.link.is_some() {
                CATEGORY_WITH_LINK
            } else {
                CATEGORY
            }
            .into(),
        ),
        user_info: HashMap::new(),
        // On and off is this watcher's own switch (Settings › Notifications › Meeting reminders).
        kind: None,
    }
}

/// "Starts in 2 min · Zoom", as of when macOS shows it.
fn body(meeting: &CalendarMeeting, at_ms: i64) -> String {
    let when = match minutes_until(meeting.start_at, at_ms) {
        0 => "Starting now".to_string(),
        minutes => format!("Starts in {minutes} min"),
    };
    match &meeting.link {
        Some(link) => format!("{when} · {}", link.provider.label()),
        None => when,
    }
}

/// An answered reminder's snooze: its service's calls until the meeting ends, else any call near the start.
fn call_snooze(meeting: &CalendarMeeting) -> (Vec<String>, i64) {
    match &meeting.link {
        Some(link) => (
            link.provider
                .detection_keys()
                .iter()
                .map(|key| key.to_string())
                .collect(),
            meeting.end_at,
        ),
        None => (Vec::new(), (meeting.start_at + LATE_GRACE_MS).min(meeting.end_at)),
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;
    use roci_core::meetings::call_links::{CallLink, CallProvider};

    fn meeting(start_minute: i64, minutes: i64) -> CalendarMeeting {
        CalendarMeeting {
            id: "m".into(),
            title: "Sync".into(),
            start_at: start_minute * MINUTE_MS,
            end_at: (start_minute + minutes) * MINUTE_MS,
            attendees: vec!["Ana Ruiz".into()],
            link: None,
        }
    }

    #[test]
    fn body_counts_down_and_names_the_call_service() {
        let mut sync = meeting(100, 30);
        assert_eq!(body(&sync, 98 * MINUTE_MS), "Starts in 2 min");
        assert_eq!(body(&sync, 100 * MINUTE_MS), "Starting now");
        sync.link = Some(CallLink {
            provider: CallProvider::Zoom,
            url: "https://zoom.us/j/1".into(),
        });
        assert_eq!(body(&sync, 98 * MINUTE_MS), "Starts in 2 min · Zoom");
    }

    #[test]
    fn a_reminder_with_a_link_offers_join() {
        let mut sync = meeting(100, 30);
        assert_eq!(notice(&sync, 0).category.as_deref(), Some(CATEGORY));
        sync.link = Some(CallLink {
            provider: CallProvider::Zoom,
            url: "https://zoom.us/j/1".into(),
        });
        assert_eq!(notice(&sync, 0).category.as_deref(), Some(CATEGORY_WITH_LINK));
    }

    #[test]
    fn call_snooze_without_link_lapses_after_grace() {
        assert_eq!(
            call_snooze(&meeting(100, 240)),
            (Vec::new(), 100 * MINUTE_MS + LATE_GRACE_MS)
        );
        assert_eq!(call_snooze(&meeting(100, 3)), (Vec::new(), 103 * MINUTE_MS));
    }

    #[test]
    fn call_snooze_with_link_covers_its_service_until_the_end() {
        let mut zoom = meeting(100, 240);
        zoom.link = Some(CallLink {
            provider: CallProvider::Zoom,
            url: "https://zoom.us/j/1".into(),
        });
        let (keys, until_ms) = call_snooze(&zoom);
        assert!(keys.iter().any(|key| key == "us.zoom.xos"), "{keys:?}");
        assert_eq!(until_ms, zoom.end_at);
    }

    #[test]
    fn settings_default_to_the_old_app() {
        let setting: ReminderSetting = serde_json::from_str("{}").unwrap();
        assert!(setting.meeting_reminders);
        assert_eq!(setting.meeting_lead_minutes, DEFAULT_LEAD_MINUTES);
        let setting: ReminderSetting =
            serde_json::from_str(r#"{"meetingReminders": false, "meetingLeadMinutes": 5}"#).unwrap();
        assert!(!setting.meeting_reminders);
        assert_eq!(setting.meeting_lead_minutes, 5);
    }
}
