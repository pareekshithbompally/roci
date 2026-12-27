//! The API's streams as objects Swift reads with `next()` until it returns nil, and stops with `cancel()`.

use roci_core::transcription::pipeline::CancelToken;
use tokio::sync::{Mutex, watch};

use crate::types::{ApiEvent, ChatEvent, ConversationEvent, DictationLevels};

/// A reply being streamed. `cancel` stops it, keeping what it wrote so far.
#[derive(uniffi::Object)]
pub struct ChatStream {
    session_id: String,
    question_id: String,
    reply_id: String,
    written: Vec<ChatEvent>,
    cancel: CancelToken,
    stream: Mutex<roci_api::ChatStream>,
}

impl ChatStream {
    pub(crate) fn new(mut stream: roci_api::ChatStream) -> Self {
        Self {
            written: stream.take_written().into_iter().map(Into::into).collect(),
            session_id: stream.session_id(),
            question_id: stream.question_id(),
            reply_id: stream.reply_id(),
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

    /// The question's id in the chat, as it is saved.
    pub fn question_id(&self) -> String {
        self.question_id.clone()
    }

    /// The reply's id, from its first event to its saved message.
    pub fn reply_id(&self) -> String {
        self.reply_id.clone()
    }

    /// What it had written when it was joined, before its next event.
    pub fn written(&self) -> Vec<ChatEvent> {
        self.written.clone()
    }

    /// The next event; nil once the reply has ended.
    pub async fn next(&self) -> Option<ChatEvent> {
        self.stream.lock().await.next_event().await.map(Into::into)
    }

    /// Stops the reply; what it wrote so far is saved, and its last events (ending with `Stopped`) still arrive.
    pub fn cancel(&self) {
        self.cancel.cancel();
    }
}

/// An open voice conversation. Letting go of it ends it.
#[derive(uniffi::Object)]
pub struct ConversationStream {
    id: String,
    control: roci_api::ConversationControl,
    levels: std::sync::Arc<DictationLevelsStream>,
    stream: Mutex<roci_api::ConversationStream>,
}

impl ConversationStream {
    pub(crate) fn new(stream: roci_api::ConversationStream) -> Self {
        Self {
            id: stream.id(),
            control: stream.get_control(),
            levels: std::sync::Arc::new(DictationLevelsStream::new(stream.subscribe_levels())),
            stream: Mutex::new(stream),
        }
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl ConversationStream {
    /// What its messages are marked with in the chat.
    pub fn id(&self) -> String {
        self.id.clone()
    }

    /// The next event; nil after `Ended`.
    pub async fn next(&self) -> Option<ConversationEvent> {
        self.stream.lock().await.next_event().await.map(Into::into)
    }

    /// How loud whoever is speaking is, newest only.
    pub fn levels(&self) -> std::sync::Arc<DictationLevelsStream> {
        self.levels.clone()
    }

    /// Ends the user's turn now.
    pub fn send_now(&self) {
        self.control.send_now();
    }

    pub fn set_muted(&self, muted: bool) {
        self.control.set_muted(muted);
    }

    /// Ends it; what was heard is saved, then `Ended` arrives.
    pub fn end(&self) {
        self.control.end();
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

/// A dictation's band levels, newest only: a reader that falls behind gets the latest reading. `cancel` ends it.
#[derive(uniffi::Object)]
pub struct DictationLevelsStream {
    stream: Mutex<roci_api::DictationLevelsStream>,
    cancelled: watch::Sender<bool>,
}

impl DictationLevelsStream {
    pub(crate) fn new(stream: roci_api::DictationLevelsStream) -> Self {
        Self {
            stream: Mutex::new(stream),
            cancelled: watch::channel(false).0,
        }
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl DictationLevelsStream {
    /// The next reading newer than the last; nil once the stream is cancelled or the backend is gone.
    pub async fn next(&self) -> Option<DictationLevels> {
        let mut cancelled = self.cancelled.subscribe();
        tokio::select! {
            biased;
            _ = cancelled.wait_for(|cancelled| *cancelled) => None,
            levels = async { self.stream.lock().await.next_levels().await } => levels.map(Into::into),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.send_replace(true);
    }
}
