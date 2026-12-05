//! The notifications Roci posts at its own events (Settings › Notifications), each under its kind so the user's switch
//! for it mutes it (`Notifications::is_muted`): a recording ready, a Hex meeting imported, a model downloaded, a chat
//! reply finished, a to-do's reminder. Meeting reminders are `meeting_reminders`'s; detected calls are call detection's.

use std::collections::HashMap;
use std::sync::Arc;

use tokio::sync::broadcast::error::RecvError;

use roci_core::events::Event;
use roci_core::integrations::notifications::{Notice, Notifications};
use roci_core::models::catalog;
use roci_core::settings::notification_prefs::NotificationKind;
use roci_core::store::Store;

/// A reply's or summary's first words, as a notice's body shows them.
const BODY_CHARS: usize = 140;

/// A notice of `kind`, opening `link` (`meeting:<id>`, `chat:<id>`) when clicked.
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

/// `text`'s first words, on one line.
pub(crate) fn make_excerpt(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= BODY_CHARS {
        return line;
    }
    let cut: String = line.chars().take(BODY_CHARS).collect();
    format!("{}…", cut.trim_end())
}

/// Posts the notices that follow the backend's own events: models downloaded, Hex meetings imported.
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
                Some(error) => (format!("{name} didn’t download"), make_excerpt(error)),
            };
            Some(make_notice(
                NotificationKind::ModelDownloads,
                format!("model-download:{model_id}"),
                title,
                body,
                None,
            ))
        }
        Event::HexMeetingFinished { hex_meeting_id } => Some(make_notice(
            NotificationKind::HexImports,
            format!("hex-import:{hex_meeting_id}"),
            "Hex meeting imported".into(),
            "Its transcript is in Roci, and the summary is on its way.".into(),
            None,
        )),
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
        let hex = make_event_notice(&Event::HexMeetingFinished {
            hex_meeting_id: "h".into(),
        })
        .unwrap();
        assert_eq!(hex.kind.as_deref(), Some("hexImports"));
        assert!(make_event_notice(&Event::IndexRebuilt).is_none());
        assert_eq!(make_excerpt("a  b\nc"), "a b c");
    }
}
