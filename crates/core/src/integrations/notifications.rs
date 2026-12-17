//! System notifications: what the app posts, queues and withdraws, and which kinds the user muted.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use parking_lot::Mutex;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::events::{Event, Events};
use crate::settings::notification_prefs::read_notification_prefs;
use crate::settings::values::read_setting_values;
use crate::store::Store;
use crate::{Result, now_ms};

/// Delivers notifications. The Mac app implements it with UserNotifications; without one nothing posts.
pub trait Notifier: Send + Sync {
    /// Whether the app may post notifications.
    fn get_status(&self) -> Result<NotificationStatus>;
    /// Raises the system prompt when undecided and blocks until it's answered.
    fn request_permission(&self) -> Result<PermissionAnswer>;
    /// Registers every button set (the system keeps one set per app).
    fn set_categories(&self, categories: Vec<Category>) -> Result<()>;
    /// Shows `notice` at `at_ms` (wall clock; None = now; a past time shows now), replacing one with the same id.
    fn show_notice(&self, notice: Notice, at_ms: Option<i64>) -> Result<()>;
    /// Withdraws notices by id: ones still waiting for their time, and shown ones.
    fn remove_notices(&self, ids: Vec<String>) -> Result<()>;
    /// Withdraws notices queued by an earlier run whose ids start with `prefix`.
    fn remove_pending_with_prefix(&self, prefix: String) -> Result<()>;
}

/// Whether the app may post notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationStatus {
    Authorized,
    Denied,
    NotDetermined,
    /// No app bundle: the system API can't run (it would crash), so nothing posts.
    Unsupported,
}

/// The permission prompt's outcome: the status, and the error the system gave with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PermissionAnswer {
    pub status: NotificationStatus,
    pub error: Option<String>,
}

/// One button on a notification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Action {
    pub id: String,
    pub title: String,
}

/// A set of buttons, referenced by [`Notice::category`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Category {
    pub id: String,
    pub actions: Vec<Action>,
}

/// A notification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Notice {
    /// Reusing an id replaces the earlier notification; [`Notifications::remove_notices`] takes it.
    pub id: String,
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub user_info: HashMap<String, String>,
    /// The user-facing kind (a Settings › Notifications switch); `None` is never muted.
    #[serde(default)]
    pub kind: Option<String>,
    /// Not shown while the app is in front; reminders and calls always show.
    #[serde(default)]
    pub quiet_in_front: bool,
}

/// What the user did with a notification: an action id, `open` (clicked the banner) or `dismiss`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Response {
    pub id: String,
    pub action: String,
    #[serde(default)]
    pub user_info: HashMap<String, String>,
}

type Handler = Box<dyn Fn(&Response) + Send + Sync>;
type MutedHandler = Box<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct State {
    categories: Vec<Category>,
    muted: HashSet<String>,
    /// Set by the first [`Notifications::set_muted_kinds`]: until then `muted` is only a default.
    muted_known: bool,
    timed: Vec<(i64, Notice)>,
    /// A timed notice couldn't be handed over, as macOS didn't allow notifications.
    held_back: bool,
}

/// The notification state and its delivery. Create one at startup; share it.
pub struct Notifications {
    notifier: Option<Arc<dyn Notifier>>,
    events: Events,
    state: Mutex<State>,
    /// Separate from `state`, so a handler may post or remove notices.
    handlers: Mutex<Vec<Handler>>,
    muted_handlers: Mutex<Vec<MutedHandler>>,
}

impl std::fmt::Debug for Notifications {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Notifications")
            .field("notifier", &self.notifier.is_some())
            .finish_non_exhaustive()
    }
}

impl Notifications {
    /// Delivery through `notifier` (None: nothing posts); answers go out on `events`.
    pub fn new(notifier: Option<Arc<dyn Notifier>>, events: Events) -> Self {
        Self {
            notifier,
            events,
            state: Mutex::default(),
            handlers: Mutex::default(),
            muted_handlers: Mutex::default(),
        }
    }

    // ── Permission ──

    pub fn get_status(&self) -> NotificationStatus {
        let Some(notifier) = &self.notifier else {
            return NotificationStatus::Unsupported;
        };
        notifier.get_status().unwrap_or_else(|error| {
            tracing::debug!("notification status unknown: {error}");
            NotificationStatus::NotDetermined
        })
    }

    /// Raises the system prompt when undecided; blocks until answered, so never call it on the main thread.
    pub fn request_permission(&self) -> Result<NotificationStatus> {
        let Some(notifier) = &self.notifier else {
            return Ok(NotificationStatus::Unsupported);
        };
        let answer = notifier.request_permission()?;
        if let Some(error) = answer.error {
            tracing::warn!("notification request: {error}");
        }
        if answer.status == NotificationStatus::Authorized {
            self.requeue_timed();
        }
        Ok(answer.status)
    }

    /// Hands over the timed notices held back while notifications weren't allowed, once they are.
    pub fn send_held_back(&self) {
        let held_back = self.state.lock().held_back;
        if held_back && self.get_status() == NotificationStatus::Authorized {
            self.requeue_timed();
        }
    }

    // ── Posting ──

    /// Adds button sets; the system keeps one set per app, so all callers' categories are merged and registered together.
    pub fn add_categories(&self, categories: &[Category]) {
        let all = {
            let mut state = self.state.lock();
            state
                .categories
                .retain(|known| !categories.iter().any(|new| new.id == known.id));
            state.categories.extend_from_slice(categories);
            state.categories.clone()
        };
        let Some(notifier) = &self.notifier else { return };
        if let Err(error) = notifier.set_categories(all) {
            tracing::info!("notification categories not registered: {error}");
        }
    }

    /// Kinds the user switched off in Settings › Notifications.
    pub fn set_muted_kinds(&self, kinds: impl IntoIterator<Item = String>) {
        {
            let mut state = self.state.lock();
            state.muted = kinds.into_iter().collect();
            state.muted_known = true;
        }
        self.requeue_timed();
        for handler in self.muted_handlers.lock().iter() {
            handler();
        }
    }

    /// Reads the muted kinds from Settings › Notifications and applies them.
    pub fn load_muted_kinds(&self, conn: &Connection) -> Result<()> {
        let kinds = read_muted_kinds(conn)?;
        self.set_muted_kinds(kinds);
        Ok(())
    }

    /// `load_muted_kinds` off the async runtime.
    pub async fn reload_muted_kinds(&self, store: &Store) -> Result<()> {
        let kinds = store.read_blocking(read_muted_kinds).await?;
        self.set_muted_kinds(kinds);
        Ok(())
    }

    /// Call `handler` after every mute change, so a watcher reacts to the switch instead of polling it.
    pub fn on_muted_changed(&self, handler: impl Fn() + Send + Sync + 'static) {
        self.muted_handlers.lock().push(Box::new(handler));
    }

    /// Whether Settings has given the muted kinds yet; before that every kind reads unmuted.
    pub fn is_muted_known(&self) -> bool {
        self.state.lock().muted_known
    }

    /// Whether the user switched `kind` off in Settings › Notifications.
    pub fn is_muted(&self, kind: &str) -> bool {
        self.state.lock().muted.contains(kind)
    }

    /// Show `notice` now: skipped when its kind is muted or notifications aren't allowed (posting never asks).
    pub fn post_notice(&self, notice: &Notice) {
        self.deliver_notice(notice, None);
    }

    /// Hands `notice` to the system for `at_ms`, replacing a timed notice with the same id; a past time shows now.
    pub fn schedule_notice(&self, notice: Notice, at_ms: i64) {
        {
            let mut state = self.state.lock();
            state.timed.retain(|(_, timed)| timed.id != notice.id);
            state.timed.push((at_ms, notice.clone()));
        }
        self.deliver_notice(&notice, Some(at_ms));
    }

    /// Withdraw notices by id: ones the system still holds for later, and shown ones.
    pub fn remove_notices(&self, ids: &[String]) {
        self.state.lock().timed.retain(|(_, timed)| !ids.contains(&timed.id));
        let Some(notifier) = &self.notifier else { return };
        if let Err(error) = notifier.remove_notices(ids.to_vec()) {
            tracing::debug!("notification remove skipped: {error}");
        }
    }

    /// Withdraws notices queued with the system by an earlier run under `prefix`.
    pub fn remove_pending_with_prefix(&self, prefix: &str) {
        let Some(notifier) = &self.notifier else { return };
        if let Err(error) = notifier.remove_pending_with_prefix(prefix.to_string()) {
            tracing::debug!("pending notifications {prefix}* not removed: {error}");
        }
    }

    /// One path for every notice: skipped when its kind is muted or notifications aren't allowed (posting never asks).
    fn deliver_notice(&self, notice: &Notice, at_ms: Option<i64>) {
        if notice.kind.as_deref().is_some_and(|kind| self.is_muted(kind)) {
            return;
        }
        let Some(notifier) = &self.notifier else {
            tracing::info!("{} not shown: no notifier", notice.id);
            return;
        };
        match self.get_status() {
            NotificationStatus::Authorized => {
                if let Err(error) = notifier.show_notice(notice.clone(), at_ms) {
                    tracing::warn!("{} not shown: {error}", notice.id);
                }
            }
            status => {
                if at_ms.is_some() {
                    self.state.lock().held_back = true;
                }
                tracing::info!("{} not shown: {status:?}", notice.id);
            }
        }
    }

    /// A switch or the permission changed: notices still waiting for their time follow it.
    fn requeue_timed(&self) {
        let now = now_ms();
        let waiting: Vec<(i64, Notice)> = {
            let mut state = self.state.lock();
            state.held_back = false;
            state.timed.retain(|(at_ms, _)| *at_ms > now);
            state.timed.clone()
        };
        for (at_ms, notice) in waiting {
            if notice.kind.as_deref().is_some_and(|kind| self.is_muted(kind)) {
                let Some(notifier) = &self.notifier else { continue };
                if let Err(error) = notifier.remove_notices(vec![notice.id.clone()]) {
                    tracing::debug!("notification remove skipped: {error}");
                }
            } else {
                self.deliver_notice(&notice, Some(at_ms));
            }
        }
    }

    // ── Answers ──

    /// Call `handler` for every response; each handler ignores ids it doesn't own.
    pub fn on_response_received(&self, handler: impl Fn(&Response) + Send + Sync + 'static) {
        self.handlers.lock().push(Box::new(handler));
    }

    /// The user answered a notification (the Mac app calls this): every handler sees it, then the event goes out.
    pub fn receive_response(&self, response: &Response) {
        for handler in self.handlers.lock().iter() {
            handler(response);
        }
        self.events.send_event(Event::NotificationAnswered {
            notice_id: response.id.clone(),
            action: response.action.clone(),
            user_info: response
                .user_info
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect(),
        });
    }
}

/// The kinds switched off in Settings › Notifications (none while it was never saved or can't be read).
pub fn read_muted_kinds(conn: &Connection) -> Result<Vec<String>> {
    let prefs = read_notification_prefs(&read_setting_values(conn)?);
    Ok(prefs
        .list_muted()
        .into_iter()
        .map(|kind| kind.as_str().to_string())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Records what reaches the system.
    #[derive(Default)]
    struct FakeNotifier {
        shown: Mutex<Vec<(String, Option<i64>)>>,
        denied: Mutex<bool>,
    }

    impl Notifier for FakeNotifier {
        fn get_status(&self) -> Result<NotificationStatus> {
            Ok(if *self.denied.lock() {
                NotificationStatus::Denied
            } else {
                NotificationStatus::Authorized
            })
        }
        fn request_permission(&self) -> Result<PermissionAnswer> {
            Ok(PermissionAnswer {
                status: NotificationStatus::Authorized,
                error: None,
            })
        }
        fn set_categories(&self, _categories: Vec<Category>) -> Result<()> {
            Ok(())
        }
        fn show_notice(&self, notice: Notice, at_ms: Option<i64>) -> Result<()> {
            self.shown.lock().push((notice.id, at_ms));
            Ok(())
        }
        fn remove_notices(&self, _ids: Vec<String>) -> Result<()> {
            Ok(())
        }
        fn remove_pending_with_prefix(&self, _prefix: String) -> Result<()> {
            Ok(())
        }
    }

    fn make_test_notice() -> Notice {
        Notice {
            id: "todo:1".into(),
            title: "Call Ana".into(),
            body: String::new(),
            category: None,
            user_info: HashMap::new(),
            kind: None,
            quiet_in_front: false,
        }
    }

    // A reminder set while macOS refused notifications goes out once they are allowed in System Settings, and only once.
    #[test]
    fn a_held_back_notice_goes_out_once_allowed() {
        let notifier = Arc::new(FakeNotifier::default());
        let notifications = Notifications::new(Some(notifier.clone()), Events::new());
        let at_ms = now_ms() + 60_000;
        *notifier.denied.lock() = true;
        notifications.schedule_notice(make_test_notice(), at_ms);
        notifications.send_held_back();
        assert!(notifier.shown.lock().is_empty());
        *notifier.denied.lock() = false;
        notifications.send_held_back();
        notifications.send_held_back();
        assert_eq!(*notifier.shown.lock(), [("todo:1".to_string(), Some(at_ms))]);
    }

    #[test]
    fn a_timed_notice_reaches_the_notifier_with_its_time() {
        let notice = make_test_notice();
        let notifier = Arc::new(FakeNotifier::default());
        let notifications = Notifications::new(Some(notifier.clone()), Events::new());
        notifications.schedule_notice(notice.clone(), 42);
        notifications.post_notice(&notice);
        assert_eq!(
            *notifier.shown.lock(),
            [("todo:1".to_string(), Some(42)), ("todo:1".to_string(), None)]
        );
    }

    #[test]
    fn muted_kind_reports_muted() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL, updated_at INTEGER NOT NULL);
             INSERT INTO settings VALUES
                 ('notifications', '{\"detectedCalls\":false,\"chatReplies\":true,\"meetingLeadMinutes\":2}', 0);",
        )
        .unwrap();
        let notifications = Notifications::new(None, Events::new());
        notifications.load_muted_kinds(&conn).unwrap();
        assert!(notifications.is_muted("detectedCalls"));
        assert!(!notifications.is_muted("chatReplies"));
        assert!(notifications.is_muted_known());
    }
}
