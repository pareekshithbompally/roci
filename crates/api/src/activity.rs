//! The activity list kept from the event stream; the apps hear `ActivityChanged` at most once per `COALESCE`.

use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use roci_core::activity::{ActivityItem, ActivityList, ActivityView, Subject};
use roci_core::events::Event;
use roci_core::meetings::MeetingId;
use roci_core::meetings::records::find_meeting_status;
use roci_core::models::catalog::find_model;
use roci_core::search::sources::get_source_title;
use roci_core::sessions::items::ItemKind;
use tokio::sync::broadcast::error::RecvError;

use crate::error::ApiResult;
use crate::events::ApiEvent;
use crate::recording_check::sleep_until;
use crate::{Backend, Inner};

/// The longest the apps wait to hear that the list changed.
const COALESCE: Duration = Duration::from_millis(250);

/// The live rows, held by the backend.
pub(crate) type ActivityState = Mutex<ActivityList>;

/// Follows core's events into the list; one `ActivityChanged` per burst of changes.
pub(crate) fn follow_activity(backend: &Backend) {
    let mut events = backend.store().events().subscribe_events();
    let weak: Weak<Inner> = Arc::downgrade(&backend.inner);
    tokio::spawn(async move {
        let mut due: Option<Instant> = None;
        loop {
            let event = tokio::select! {
                event = events.recv() => match event {
                    Ok(event) => Some(event),
                    Err(RecvError::Lagged(_)) => continue,
                    Err(RecvError::Closed) => return,
                },
                () = sleep_until(due) => None,
            };
            let Some(backend) = Backend::upgrade(&weak) else {
                return;
            };
            match event {
                Some(event) => {
                    if backend.apply_activity(&event).await && due.is_none() {
                        due = Some(Instant::now() + COALESCE);
                    }
                }
                None => {
                    due = None;
                    backend.inner.own_events.send_event(ApiEvent::ActivityChanged);
                }
            }
        }
    });
}

impl Backend {
    /// The live rows in the order the apps show them, with their summary.
    pub fn get_activity(&self) -> ActivityView {
        self.inner.activity.lock().view()
    }

    /// The rows not yet finished (the menu bar's).
    pub(crate) fn list_live_activity(&self) -> Vec<ActivityItem> {
        self.inner
            .activity
            .lock()
            .list()
            .into_iter()
            .filter(|item| !item.status.is_settled())
            .collect()
    }

    /// Clear Finished: done, failed and cancelled rows go.
    pub fn clear_finished_activity(&self) {
        if self.inner.activity.lock().clear_finished() {
            self.inner.own_events.send_event(ApiEvent::ActivityChanged);
        }
    }

    /// One event into the list, its row's title looked up first when it starts one. Whether the list changed.
    async fn apply_activity(&self, event: &Event) -> bool {
        if let Event::MeetingUpdated { meeting_id } = event {
            return match self.read_meeting_status(meeting_id).await {
                Ok(Some((title, phase))) => self.inner.activity.lock().apply_meeting(meeting_id, &title, &phase),
                Ok(None) => false,
                Err(error) => {
                    tracing::warn!("activity: meeting {meeting_id} not read: {error}");
                    false
                }
            };
        }
        if let Event::RunChanged { run_id, .. } = event {
            return match self.get_run(run_id.clone()).await {
                Ok(run) => self.inner.activity.lock().apply_run(&run),
                Err(error) => {
                    tracing::warn!("activity: run {run_id} not read: {}", error.message);
                    false
                }
            };
        }
        let untitled = self.inner.activity.lock().untitled(event);
        let title = match untitled {
            Some(subject) => self.find_activity_title(&subject).await,
            None => String::new(),
        };
        self.inner.activity.lock().apply(event, &title)
    }

    async fn read_meeting_status(
        &self,
        meeting_id: &str,
    ) -> ApiResult<Option<(String, roci_core::meetings::records::MeetingPhase)>> {
        let id = MeetingId(meeting_id.into());
        let found = self
            .store()
            .read_blocking(move |conn| find_meeting_status(conn, &id))
            .await?;
        Ok(found.map(|(title, status)| (title, status.phase())))
    }

    /// A meeting's title, a model's name or a file's name; empty when it can't be read (the app names it then).
    async fn find_activity_title(&self, subject: &Subject) -> String {
        let (kind, id) = match subject {
            Subject::Model(id) => return find_model(id).map(|model| model.name.to_string()).unwrap_or_default(),
            // A run's row is named from the run itself (`apply_run`).
            Subject::Index | Subject::Run(_) => return String::new(),
            Subject::Meeting(id) => (ItemKind::Meeting, id.clone()),
            Subject::File(id) => (ItemKind::File, id.clone()),
        };
        let title = self
            .store()
            .read_blocking(move |conn| get_source_title(conn, kind, &id))
            .await;
        match title {
            Ok(found) => found.map(|(title, _)| title).unwrap_or_default(),
            Err(error) => {
                tracing::warn!("activity: title not read: {error}");
                String::new()
            }
        }
    }
}
