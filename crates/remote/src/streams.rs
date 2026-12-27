//! The computer's streams as objects an app reads with `next()` until it returns nil.

use std::sync::Arc;

use roci_link::Subscription;
use roci_wire::{ApiError, ApiEvent, ChatEvent, ReplyStart};

use crate::error::{convert_error, make_error};
use crate::remote::read_value;

/// A reply being streamed from the computer. If the connection goes, the reply goes on there and is saved.
#[derive(uniffi::Object)]
pub struct RemoteChatStream {
    start: ReplyStart,
    events: Subscription,
}

impl RemoteChatStream {
    /// Waits until the computer took the question.
    pub(crate) async fn open(events: Subscription) -> Result<Arc<Self>, ApiError> {
        let reply = Self::join(events).await?;
        reply.ok_or_else(|| make_error("internal", "the reply never started"))
    }

    /// Waits for the reply being written; None when there is none.
    pub(crate) async fn join(events: Subscription) -> Result<Option<Arc<Self>>, ApiError> {
        let Some(first) = events.next_event().await.map_err(convert_error)? else {
            return Ok(None);
        };
        let start: Option<ReplyStart> = read_value(first)?;
        Ok(start.map(|start| Arc::new(Self { start, events })))
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl RemoteChatStream {
    /// The chat the reply is in (a new chat's id, for one just started).
    pub fn session_id(&self) -> String {
        self.start.session_id.clone()
    }

    /// The question's id in the chat, as it is saved.
    pub fn question_id(&self) -> String {
        self.start.question_id.clone()
    }

    /// The reply's id, from its first event to its saved message.
    pub fn reply_id(&self) -> String {
        self.start.reply_id.clone()
    }

    /// What it had written when it was joined, before its next event.
    pub fn written(&self) -> Vec<ChatEvent> {
        self.start.written.clone()
    }

    /// The next event; nil once the reply has ended.
    pub async fn next(&self) -> Result<Option<ChatEvent>, ApiError> {
        let event = self.events.next_event().await.map_err(convert_error)?;
        event.map(read_value).transpose()
    }

    /// Stops the reply; its last events (ending with `Stopped`) still arrive.
    pub fn cancel(&self) {
        self.events.cancel();
    }
}

/// Every event of the computer's backend while the connection lasts.
#[derive(uniffi::Object)]
pub struct RemoteEventStream {
    events: Subscription,
}

impl RemoteEventStream {
    pub(crate) fn new(events: Subscription) -> Self {
        Self { events }
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl RemoteEventStream {
    /// The next event; nil once the connection ended: subscribe again and read what is on screen again.
    pub async fn next(&self) -> Option<ApiEvent> {
        loop {
            let event = self.events.next_event().await.ok()??;
            // One this app doesn't know comes from a newer computer.
            if let Ok(event) = read_value(event) {
                return Some(event);
            }
        }
    }

    pub fn cancel(&self) {
        self.events.cancel();
    }
}
