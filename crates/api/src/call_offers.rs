//! Detected calls as notifications (from Hex, as the old app had them): Record or Not now, gone when the call ends.

use std::collections::HashMap;
use std::sync::Arc;

use roci_core::events::Event;
use roci_core::integrations::notifications::{Action, Category, Notice, Notifications, Response};
use roci_core::meetings::call_detection::{
    ACTION_NOT_NOW, ACTION_RECORD, CallAnswer, decide_call_answer, get_offer_title,
};
use roci_core::recording::is_recording;
use roci_core::settings::notification_prefs::NotificationKind;
use roci_core::store::Store;
use tokio::sync::broadcast::error::RecvError;

use crate::events::{ApiEvent, OwnEvents};
use crate::meeting_reminders::MeetingReminders;

const ID_PREFIX: &str = "call:";
const CATEGORY: &str = "detected-call";
/// The offer's own title, for an app detection offers but `get_offer_title` can't name.
const FALLBACK_TITLE: &str = "Call detected";
/// The offer's `user_info` keys: what Record needs back.
const TITLE: &str = "title";
const BUNDLE_ID: &str = "bundleId";

/// Shows core's call offers (Settings › Notifications › Detected calls mutes them) and answers their buttons.
pub(crate) fn follow_call_offers(
    store: &Store,
    notifications: &Arc<Notifications>,
    own_events: &OwnEvents,
    reminders: Option<Arc<MeetingReminders>>,
    app_name: &str,
) {
    notifications.add_categories(&[Category {
        id: CATEGORY.into(),
        actions: vec![
            Action {
                id: ACTION_RECORD.into(),
                title: "Record".into(),
            },
            Action {
                id: ACTION_NOT_NOW.into(),
                title: "Not now".into(),
            },
        ],
    }]);
    let answering = own_events.clone();
    let clearing = Arc::downgrade(notifications);
    notifications.on_response_received(move |response| {
        if let Some(notifications) = clearing.upgrade() {
            answer(response, &notifications, &answering, reminders.as_deref());
        }
    });
    let mut events = store.events().subscribe_events();
    let notifications = Arc::downgrade(notifications);
    let body = format!("Record it with {app_name}?");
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
            match event {
                Event::CallDetected { app_name, bundle_id } => {
                    notifications.post_notice(&offer(&bundle_id, &app_name, &body));
                }
                Event::CallOfferWithdrawn { bundle_id } => notifications.remove_notices(&[offer_id(&bundle_id)]),
                _ => {}
            }
        }
    });
}

fn offer_id(bundle_id: &str) -> String {
    format!("{ID_PREFIX}{bundle_id}")
}

/// The offer for a call in `app_name`: always shown, even with the app in front (a call is happening now).
fn offer(bundle_id: &str, app_name: &str, body: &str) -> Notice {
    let title = get_offer_title(bundle_id, app_name).unwrap_or_else(|| FALLBACK_TITLE.into());
    Notice {
        id: offer_id(bundle_id),
        user_info: HashMap::from([(TITLE.into(), title.clone()), (BUNDLE_ID.into(), bundle_id.into())]),
        title,
        body: body.into(),
        category: Some(CATEGORY.into()),
        kind: Some(NotificationKind::DetectedCalls.as_str().into()),
        quiet_in_front: false,
    }
}

/// A button: Record records the call's calendar meeting, else the call under the offer's title; any button clears it.
fn answer(
    response: &Response,
    notifications: &Notifications,
    own_events: &OwnEvents,
    reminders: Option<&MeetingReminders>,
) {
    if !response.id.starts_with(ID_PREFIX) {
        return;
    }
    notifications.remove_notices(std::slice::from_ref(&response.id));
    let info = |key: &str| response.user_info.get(key).cloned().unwrap_or_default();
    match decide_call_answer(&response.action, is_recording()) {
        Some(CallAnswer::Record) => own_events.send_event(
            match reminders.and_then(|reminders| reminders.find_event_for_call(&info(BUNDLE_ID))) {
                Some(event) => ApiEvent::MeetingRecordRequested {
                    event: Box::new(event),
                    join: false,
                },
                None => ApiEvent::CallRecordRequested { title: info(TITLE) },
            },
        ),
        Some(CallAnswer::AlreadyRecording) => tracing::info!("detected call: already recording; Record ignored"),
        None => {}
    }
}
