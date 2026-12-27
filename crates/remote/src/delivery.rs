//! Dictations made on this device go to its computer: when it connects, and as each one is saved.

use std::sync::{Arc, Weak};

use roci_core::events::Event;
use roci_link::LinkState;
use roci_wire::ApiError;
use tokio::sync::{broadcast, watch};

use crate::calls::save_dictation;
use crate::remote::Remote;
use crate::speech::DeviceSpeech;

/// Delivers what is for `computer` until `remote` is left or let go; what can't be sent waits for the next connection or
/// dictation.
pub(crate) async fn deliver_dictations(
    remote: Weak<Remote>,
    computer: String,
    speech: Arc<DeviceSpeech>,
    mut state: watch::Receiver<LinkState>,
) {
    let mut events = speech.subscribe_core_events();
    while state.wait_for(|now| *now == LinkState::Connected).await.is_ok() {
        let _ = send_waiting(&remote, &computer, &speech).await;
        if get_open(&remote).is_none() {
            return;
        }
        tokio::select! {
            changed = state.changed() => if changed.is_err() { return },
            () = wait_until_saved(&mut events) => {}
        }
    }
}

/// The computer, unless it was left or let go.
fn get_open(remote: &Weak<Remote>) -> Option<Arc<Remote>> {
    remote.upgrade().filter(|remote| !remote.is_left())
}

/// Oldest first, one at a time; each leaves this device only once the computer has it.
async fn send_waiting(remote: &Weak<Remote>, computer: &str, speech: &DeviceSpeech) -> Result<(), ApiError> {
    loop {
        let waiting = speech.list_waiting_for(computer).await?;
        if waiting.is_empty() {
            return Ok(());
        }
        for dictation in waiting {
            // Asked after the list was read: what is said once another computer is open isn't this one's.
            let Some(remote) = get_open(remote) else { return Ok(()) };
            let id = dictation.id.clone();
            let () = remote
                .ask(save_dictation::NAME, &save_dictation::Arguments { dictation })
                .await?;
            speech.delete_waiting_dictation(id).await?;
        }
    }
}

/// Ends when a dictation was saved, or one may have been missed.
async fn wait_until_saved(events: &mut broadcast::Receiver<Event>) {
    loop {
        match events.recv().await {
            Ok(Event::DictationSaved { .. }) | Err(_) => return,
            Ok(_) => {}
        }
    }
}
