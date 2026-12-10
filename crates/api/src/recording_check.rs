//! An hourly "Still recording?" notification (Keep Recording or Stop); no answer in five minutes stops and saves it.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use roci_core::events::Event;
use roci_core::integrations::notifications::{Action, Category, Notice, NotificationStatus, Notifications};
use roci_core::recording::is_recording;
use roci_core::store::Store;
use tokio::sync::Mutex;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::mpsc::{self, UnboundedReceiver};

use crate::events::{ApiEvent, OwnEvents};

/// How long a recording runs between checks.
const CHECK_EVERY: Duration = Duration::from_secs(60 * 60);
/// How long a check waits for an answer before it stops the recording.
const ANSWER_WITHIN: Duration = Duration::from_secs(5 * 60);
const NOTICE_ID: &str = "recording-check";
const CATEGORY: &str = "recording-check";
const ACTION_KEEP: &str = "keep";
const ACTION_STOP: &str = "stop";

/// Starts the checks: one timer per recording, ended by its stop (a newer start or stop moves `generation` on).
pub(crate) fn follow_recording_checks(store: &Store, notifications: &Arc<Notifications>, own_events: &OwnEvents) {
    notifications.add_categories(&[Category {
        id: CATEGORY.into(),
        actions: vec![
            Action {
                id: ACTION_KEEP.into(),
                title: "Keep Recording".into(),
            },
            Action {
                id: ACTION_STOP.into(),
                title: "Stop".into(),
            },
        ],
    }]);
    let (answers, received) = mpsc::unbounded_channel();
    notifications.on_response_received(move |response| {
        if response.id == NOTICE_ID {
            let _ = answers.send(response.action.clone());
        }
    });
    let received = Arc::new(Mutex::new(received));
    let generation = Arc::new(AtomicU64::new(0));
    let mut events = store.events().subscribe_events();
    let notifications = Arc::downgrade(notifications);
    let own_events = own_events.clone();
    tokio::spawn(async move {
        loop {
            let event = match events.recv().await {
                Ok(event) => event,
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => return,
            };
            let started = matches!(event, Event::RecordingStarted { .. });
            if !started && !matches!(event, Event::RecordingStopped { .. }) {
                continue;
            }
            let current = generation.fetch_add(1, Ordering::SeqCst) + 1;
            let Some(notifications) = notifications.upgrade() else {
                return;
            };
            notifications.remove_notices(&[NOTICE_ID.into()]);
            if started {
                let check = Check {
                    generation: generation.clone(),
                    current,
                    notifications,
                    own_events: own_events.clone(),
                };
                tokio::spawn(check.run(received.clone()));
            }
        }
    });
}

/// One recording's checks, alive while `generation` stays at `current`.
struct Check {
    generation: Arc<AtomicU64>,
    current: u64,
    notifications: Arc<Notifications>,
    own_events: OwnEvents,
}

impl Check {
    fn is_live(&self) -> bool {
        self.generation.load(Ordering::SeqCst) == self.current && is_recording()
    }

    async fn run(self, received: Arc<Mutex<UnboundedReceiver<String>>>) {
        for hours in 1u64.. {
            tokio::time::sleep(CHECK_EVERY).await;
            if !self.is_live() {
                return;
            }
            // A question nobody can see never stops a recording.
            if self.notifications.get_status() != NotificationStatus::Authorized {
                continue;
            }
            let mut answers = received.lock().await;
            // Answers to an earlier check don't count for this one.
            while answers.try_recv().is_ok() {}
            self.notifications.post_notice(&ask(hours));
            let answer = tokio::time::timeout(ANSWER_WITHIN, answers.recv()).await;
            drop(answers);
            self.notifications.remove_notices(&[NOTICE_ID.into()]);
            // Only Stop, or no answer at all, stops it; Keep, a click on the banner or a dismissal keeps it going.
            let stop = matches!(answer, Ok(Some(ref action)) if action == ACTION_STOP) || answer.is_err();
            if stop {
                if self.is_live() {
                    self.own_events.send_event(ApiEvent::RecordingStopRequested);
                }
                return;
            }
        }
    }
}

/// The question, shown even with the app in front and never muted (it guards the recording).
fn ask(hours: u64) -> Notice {
    let length = if hours == 1 {
        "an hour".to_string()
    } else {
        format!("{hours} hours")
    };
    Notice {
        id: NOTICE_ID.into(),
        title: "Still recording?".into(),
        body: format!("This meeting has been recording for {length}. It stops in 5 minutes unless you keep it going."),
        category: Some(CATEGORY.into()),
        user_info: HashMap::new(),
        kind: None,
        quiet_in_front: false,
    }
}
