//! A voice conversation's hold on this Mac's models: while it lasts, every other model and background job waits.

use std::sync::LazyLock;

use tokio::sync::watch;

use crate::{Error, Result};

/// Why other work is refused while a conversation holds the models.
const RESERVED: &str = "Available after the voice conversation ends";

/// Whether a conversation holds the models; every wait is on this one value.
static HELD: LazyLock<watch::Sender<bool>> = LazyLock::new(|| watch::Sender::new(false));

/// The hold itself: dropping it, however the conversation ended, lets everything else go on.
#[derive(Debug)]
pub struct Reservation(());

impl Drop for Reservation {
    fn drop(&mut self) {
        HELD.send_replace(false);
    }
}

/// Holds the models for one conversation; refused while another has them.
pub fn reserve_models() -> Result<Reservation> {
    let taken = HELD.send_if_modified(|held| !std::mem::replace(held, true));
    taken.then_some(Reservation(())).ok_or_else(refuse)
}

pub fn is_reserved() -> bool {
    *HELD.borrow()
}

/// Refuses work that would load another model; what it was for waits or does without.
pub fn check_unreserved() -> Result<()> {
    if is_reserved() { Err(refuse()) } else { Ok(()) }
}

/// Waits until no conversation holds the models (at once when none does).
pub async fn wait_until_released() {
    // The sender lives as long as the app, so this ends only on the value.
    let _ = HELD.subscribe().wait_for(|held| !held).await;
}

/// Waits until a conversation takes the models (at once while one has them).
pub async fn wait_until_reserved() {
    let _ = HELD.subscribe().wait_for(|held| *held).await;
}

/// Follows the hold: a receiver told each time it is taken or let go.
pub fn follow_reservation() -> watch::Receiver<bool> {
    HELD.subscribe()
}

fn refuse() -> Error {
    Error::Unavailable(RESERVED.into())
}
