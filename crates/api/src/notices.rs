//! The notifications Roci posts at its own events, each under its kind so the user's switch mutes it.

use std::collections::HashMap;
use std::sync::Arc;

use tokio::sync::broadcast::error::RecvError;

use roci_core::events::Event;
use roci_core::integrations::notifications::{Notice, Notifications};
use roci_core::meetings::{MeetingId, TodoId};
use roci_core::models::catalog;
use roci_core::routines::Notify;
use roci_core::routines::runs::{Run, RunStatus};
use roci_core::settings::notification_prefs::NotificationKind;
use roci_core::store::Store;

use crate::excerpt::{NOTICE_CHARS, make_excerpt};

/// A notice of `kind`, opening `link` (`meeting:<id>`, `chat:<id>`, `dictation:<id>`, `todo:<id>`) when clicked.
pub(crate) fn make_notice(
    kind: NotificationKind,
    id: String,
    title: String,
    body: String,
    link: Option<String>,
) -> Notice {
    Notice {
        id,
        title,
        body,
        category: None,
        user_info: link
            .map(|link| HashMap::from([("open".to_string(), link)]))
            .unwrap_or_default(),
        kind: Some(kind.as_str().to_string()),
        // The old app kept these quiet while it was in front (the work shows on screen).
        quiet_in_front: true,
    }
}

/// A run's end, when its routine tells of it: its headline, and how much waits for the user; its click opens the result.
pub(crate) fn make_run_notice(run: &Run, notify: Notify) -> Option<Notice> {
    let has_failed = run.status == RunStatus::Failed;
    let told = match notify {
        Notify::Never => false,
        Notify::NeedsYou => has_failed || run.waiting > 0,
        Notify::Result => has_failed || run.waiting > 0 || run.headline.is_some(),
    };
    let chat = run.chat_id.as_ref().filter(|_| told)?;
    let waiting = (run.waiting > 0).then(|| format!("{} to approve", run.waiting));
    let words = if has_failed {
        Some("It couldn’t finish. Open it to see why.".to_owned())
    } else {
        run.headline.clone()
    };
    let body: Vec<String> = words.into_iter().chain(waiting).collect();
    Some(make_notice(
        NotificationKind::RoutineResults,
        format!("run:{}", run.id),
        run.routine_name.clone(),
        make_excerpt(&body.join(" · "), NOTICE_CHARS),
        Some(format!("result:{chat}")),
    ))
}

/// Meetings that arrived from Hex, one notice however many came at once.
pub(crate) fn make_hex_imported_notice(count: u32, app_name: &str) -> Notice {
    let title = if count == 1 {
        "1 meeting imported from Hex".to_string()
    } else {
        format!("{count} meetings imported from Hex")
    };
    make_notice(
        NotificationKind::HexImports,
        "hex-imports".into(),
        title,
        format!("Open {app_name} to see them."),
        None,
    )
}

/// A dictation made outside the app whose words couldn't be pasted: they're kept in Dictations, which its click opens.
pub(crate) fn make_unpasted_dictation_notice(id: &str, text: &str) -> Notice {
    Notice {
        quiet_in_front: false,
        ..make_notice(
            NotificationKind::Dictations,
            format!("dictation-unpasted:{id}"),
            "Couldn’t paste your dictation".into(),
            make_excerpt(text, NOTICE_CHARS),
            Some(format!("dictation:{id}")),
        )
    }
}

/// A to-do's reminder, shown with the app in front too; its click opens the to-do's meeting, else To-dos.
pub(crate) fn make_todo_reminder_notice(
    id: &TodoId,
    text: &str,
    meeting_title: Option<&str>,
    meeting_id: Option<&MeetingId>,
) -> Notice {
    let link = meeting_id.map_or_else(|| format!("todo:{}", id.0), |meeting| format!("meeting:{}", meeting.0));
    Notice {
        quiet_in_front: false,
        ..make_notice(
            NotificationKind::TodoReminders,
            make_todo_reminder_id(id),
            meeting_title.unwrap_or("To-do").into(),
            text.into(),
            Some(link),
        )
    }
}

/// Every to-do reminder's notice id starts with this.
pub(crate) const TODO_REMINDER_PREFIX: &str = "todo-reminder:";

/// A to-do reminder's notice id.
pub(crate) fn make_todo_reminder_id(id: &TodoId) -> String {
    format!("{TODO_REMINDER_PREFIX}{}", id.0)
}

/// Posts the notices that follow the backend's own events: models downloaded.
pub(crate) fn follow_notices(store: &Store, notifications: &Arc<Notifications>) {
    let mut events = store.events().subscribe_events();
    let notifications = Arc::downgrade(notifications);
    tokio::spawn(async move {
        loop {
            let event = match events.recv().await {
                Ok(event) => event,
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => return,
            };
            let Some(notifications) = notifications.upgrade() else {
                return;
            };
            if let Some(notice) = make_event_notice(&event) {
                notifications.post_notice(&notice);
            }
        }
    });
}

/// The notice an event calls for, if any.
fn make_event_notice(event: &Event) -> Option<Notice> {
    match event {
        Event::ModelDownloadFinished { cancelled: true, .. } => None,
        Event::ModelDownloadFinished { model_id, error, .. } => {
            let name = catalog::find_model(model_id).map_or(model_id.as_str(), |m| m.name);
            let (title, body) = match error {
                None => (
                    format!("{name} is ready"),
                    "It finished downloading and runs on this Mac.".to_string(),
                ),
                Some(error) => (format!("{name} didn’t download"), make_excerpt(error, NOTICE_CHARS)),
            };
            Some(make_notice(
                NotificationKind::ModelDownloads,
                format!("model-download:{model_id}"),
                title,
                body,
                None,
            ))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // T1: each event's notice carries its kind, so the user's switch for that kind mutes it.
    #[test]
    fn event_notices_carry_their_kind() {
        let done = make_event_notice(&Event::ModelDownloadFinished {
            model_id: "x".into(),
            error: None,
            cancelled: false,
        })
        .unwrap();
        let cancelled = Event::ModelDownloadFinished {
            model_id: "x".into(),
            error: None,
            cancelled: true,
        };
        assert!(make_event_notice(&cancelled).is_none());
        assert_eq!(done.kind.as_deref(), Some("modelDownloads"));
        // Hex finishing a meeting isn't an import: nothing is posted until the import runs.
        let hex = Event::HexMeetingFinished {
            hex_meeting_id: "h".into(),
        };
        assert!(make_event_notice(&hex).is_none());
        // The import posts it, under the Hex switch's kind.
        let imported = make_hex_imported_notice(2, "Roci");
        assert_eq!(imported.kind.as_deref(), Some("hexImports"));
        assert_eq!(imported.title, "2 meetings imported from Hex");
        assert!(make_event_notice(&Event::IndexRebuilt).is_none());
        // A dictation that couldn't be pasted opens its row in Dictations, under its own switch.
        let unpasted = make_unpasted_dictation_notice("d1", "Hello there");
        assert_eq!(unpasted.kind.as_deref(), Some("dictations"));
        assert_eq!(unpasted.user_info.get("open").map(String::as_str), Some("dictation:d1"));
    }
}
