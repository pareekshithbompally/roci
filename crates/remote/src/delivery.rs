//! Dictations made on this device go to its computer: when it connects, and as each one is saved.

use std::sync::{Arc, Weak};

use roci_core::events::Event;
use roci_link::LinkState;
use roci_wire::ApiError;
use tokio::sync::{broadcast, watch};

use crate::calls::save_dictation;
use crate::remote::Remote;
use crate::speech::DeviceSpeech;

/// Delivers for as long as `remote` is held; what can't be sent waits for the next connection or dictation.
pub(crate) async fn deliver_dictations(
    remote: Weak<Remote>,
    speech: Arc<DeviceSpeech>,
    mut state: watch::Receiver<LinkState>,
) {
    let mut events = speech.subscribe_core_events();
    while state.wait_for(|now| *now == LinkState::Connected).await.is_ok() {
        let _ = send_waiting(&remote, &speech).await;
        if remote.strong_count() == 0 {
            return;
        }
        tokio::select! {
            changed = state.changed() => if changed.is_err() { return },
            () = wait_until_saved(&mut events) => {}
        }
    }
}

/// Oldest first, one at a time; each leaves this device only once the computer has it. Stops once the computer is let go.
async fn send_waiting(remote: &Weak<Remote>, speech: &DeviceSpeech) -> Result<(), ApiError> {
    loop {
        let waiting = speech.list_oldest_waiting().await?;
        if waiting.is_empty() {
            return Ok(());
        }
        for dictation in waiting {
            let Some(remote) = remote.upgrade() else { return Ok(()) };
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
