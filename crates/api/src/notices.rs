//! The notifications Roci posts at its own events (Settings › Notifications), each under its kind so the user's switch
//! for it mutes it (`Notifications::is_muted`): a recording ready, a model downloaded, a chat reply finished, a to-do's
//! reminder. Meeting reminders are `meeting_reminders`'s; detected calls are call detection's. Hex imports post from the
//! Hex import once it has imported, with the count (Phase 3), not on Hex's own finished event.

use std::collections::HashMap;
use std::sync::Arc;

use tokio::sync::broadcast::error::RecvError;

use roci_core::events::Event;
use roci_core::integrations::notifications::{Notice, Notifications};
use roci_core::models::catalog;
use roci_core::settings::notification_prefs::NotificationKind;
use roci_core::store::Store;

/// A notice's body is one line: about what macOS shows on a notification's first line.
const BODY_CHARS: usize = 40;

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
/// Shown even while the app is in front, since nothing else on screen says where the words went.
pub(crate) fn make_unpasted_dictation_notice(id: &str, text: &str) -> Notice {
    Notice {
        quiet_in_front: false,
        ..make_notice(
            NotificationKind::Dictations,
            format!("dictation-unpasted:{id}"),
            "Couldn’t paste your dictation".into(),
            make_excerpt(text),
            Some(format!("dictation:{id}")),
        )
    }
}

/// `text`'s first words as plain text on one line: its Markdown read as words (`to_speakable_text`), cut at a word.
pub(crate) fn make_excerpt(text: &str) -> String {
    let line = roci_core::speech::text::to_speakable_text(text).replace('\n', " ");
    if line.chars().count() <= BODY_CHARS {
        return line;
    }
    let cut: String = line.chars().take(BODY_CHARS).collect();
    let whole_words = cut.rsplit_once(' ').map_or(cut.as_str(), |(words, _)| words);
    format!("{}…", whole_words.trim_end())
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
        assert_eq!(make_excerpt("a  b\nc"), "a b c");
        // A dictation that couldn't be pasted opens its row in Dictations, under its own switch.
        let unpasted = make_unpasted_dictation_notice("d1", "Hello there");
        assert_eq!(unpasted.kind.as_deref(), Some("dictations"));
        assert_eq!(unpasted.user_info.get("open").map(String::as_str), Some("dictation:d1"));
        assert_eq!(
            make_excerpt("**FFI (Foreign Function Interface)** is a mechanism that lets code call"),
            "FFI (Foreign Function Interface) is a…"
        );
    }
}
