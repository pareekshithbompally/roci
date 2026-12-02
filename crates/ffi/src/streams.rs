//! The API's two streams as objects Swift reads with `next()` until it returns nil, and stops with `cancel()`. Each
//! holds its API stream behind an async lock, since UniFFI objects are shared and reading one needs it exclusively.

use roci_core::transcription::pipeline::CancelToken;
use tokio::sync::{Mutex, watch};

use crate::types::{ApiEvent, ChatEvent};

/// A reply being streamed. `cancel` stops it, keeping what it wrote so far.
#[derive(uniffi::Object)]
pub struct ChatStream {
    session_id: String,
    cancel: CancelToken,
    stream: Mutex<roci_api::ChatStream>,
}

impl ChatStream {
    pub(crate) fn new(stream: roci_api::ChatStream) -> Self {
        Self {
            session_id: stream.session_id(),
            cancel: stream.get_cancel_token(),
            stream: Mutex::new(stream),
        }
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl ChatStream {
    /// The chat the reply is in (a new chat's id, for one just started).
    pub fn session_id(&self) -> String {
        self.session_id.clone()
    }

    /// The next event; nil once the reply has ended.
    pub async fn next(&self) -> Option<ChatEvent> {
        self.stream.lock().await.next_event().await.map(Into::into)
    }

    /// Stops the reply; what it wrote so far is saved, and its last events still arrive.
    pub fn cancel(&self) {
        self.cancel.cancel();
    }
}

/// Every event from the moment it was subscribed. `cancel` ends it: `next()` returns nil from then on.
#[derive(uniffi::Object)]
pub struct EventStream {
    stream: Mutex<roci_api::EventStream>,
    cancelled: watch::Sender<bool>,
}

impl EventStream {
    pub(crate) fn new(stream: roci_api::EventStream) -> Self {
        Self {
            stream: Mutex::new(stream),
            cancelled: watch::channel(false).0,
        }
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl EventStream {
    /// The next event; nil once the stream is cancelled or the backend is gone.
    pub async fn next(&self) -> Option<ApiEvent> {
        let mut cancelled = self.cancelled.subscribe();
        tokio::select! {
            biased;
            _ = cancelled.wait_for(|cancelled| *cancelled) => None,
            event = async { self.stream.lock().await.next_event().await } => event.map(Into::into),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.send_replace(true);
    }
}
