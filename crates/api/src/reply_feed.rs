//! Who hears a reply as it is written: the one who asked, and the other windows and devices that joined since.

use std::sync::{Arc, Weak};

use parking_lot::Mutex;
use roci_ai::mcp::McpApprovalRequest;
use serde_json::Value;
use tokio::sync::mpsc;

use crate::chat::ChatEvent;
use crate::chat_parts::{MessagePart, read_parts};

/// How far one that joined may fall behind; past it, it is let go and reads the reply once that is saved.
const JOINED_CAPACITY: usize = 1024;

/// A reply's events on their way out.
#[derive(Clone)]
pub(crate) struct ReplyFeed {
    asker: mpsc::Sender<ChatEvent>,
    joined: Arc<Mutex<Joined>>,
}

/// Where others join a reply. Holds none of its senders, so the reply's streams end with the reply, however it ends.
pub(crate) struct ReplyDoor(Weak<Mutex<Joined>>);

#[derive(Default)]
struct Joined {
    readers: Vec<mpsc::Sender<ChatEvent>>,
    /// The approvals still waiting, for whoever joins now.
    approvals: Vec<McpApprovalRequest>,
    /// The reply is being saved: its chat has it from there.
    is_closed: bool,
}

impl ReplyFeed {
    pub(crate) fn new(asker: mpsc::Sender<ChatEvent>) -> Self {
        Self {
            asker,
            joined: Arc::default(),
        }
    }

    pub(crate) fn open_door(&self) -> ReplyDoor {
        ReplyDoor(Arc::downgrade(&self.joined))
    }

    /// Tells everyone; one who asked and stopped reading holds nothing up.
    pub(crate) async fn send(&self, event: ChatEvent) {
        self.share(&event);
        self.answer(event).await;
    }

    /// `send` from where nothing can wait.
    pub(crate) fn try_send(&self, event: ChatEvent) {
        self.share(&event);
        let _ = self.asker.try_send(event);
    }

    /// Tells the one who asked alone.
    pub(crate) async fn answer(&self, event: ChatEvent) {
        let _ = self.asker.send(event).await;
    }

    /// Tells those who joined alone. What changes the reply's parts is shared under their lock, so `join` misses nothing.
    pub(crate) fn share(&self, event: &ChatEvent) {
        let mut joined = self.joined.lock();
        match event {
            ChatEvent::ApprovalNeeded { request } => joined.approvals.push(request.clone()),
            ChatEvent::ApprovalWithdrawn { call_id } => joined.approvals.retain(|waiting| waiting.call_id != *call_id),
            _ => {}
        }
        joined.readers.retain(|reader| reader.try_send(event.clone()).is_ok());
    }

    /// Nobody joins from here on; those who did still hear how it ends.
    pub(crate) fn close(&self) {
        self.joined.lock().is_closed = true;
    }
}

impl ReplyDoor {
    /// What `parts`, held locked by the caller, have so far as events, and every event from here on; None once closed.
    pub(crate) fn join(&self, parts: &[Value]) -> Option<(Vec<ChatEvent>, mpsc::Receiver<ChatEvent>)> {
        let joined = self.0.upgrade()?;
        let mut joined = joined.lock();
        if joined.is_closed {
            return None;
        }
        let (reader, events) = mpsc::channel(JOINED_CAPACITY);
        joined.readers.push(reader);
        let waiting = joined.approvals.iter().cloned();
        let approvals = waiting.map(|request| ChatEvent::ApprovalNeeded { request });
        Some((list_written(parts).chain(approvals).collect(), events))
    }
}

/// The events that make `parts`, one for each.
fn list_written(parts: &[Value]) -> impl Iterator<Item = ChatEvent> {
    read_parts(parts).into_iter().filter_map(|part| match part {
        MessagePart::Text { text } => Some(ChatEvent::TextDelta { text }),
        MessagePart::Reasoning { text } => Some(ChatEvent::ReasoningDelta { text }),
        MessagePart::Tool { call } => Some(ChatEvent::ToolCall { call: *call }),
        MessagePart::Source { source } => Some(ChatEvent::SourcesFound { sources: vec![source] }),
        // A question's own.
        MessagePart::File { .. } | MessagePart::References { .. } => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn write(text: &str) -> ChatEvent {
        ChatEvent::TextDelta { text: text.into() }
    }

    // One that joins late has what was written and then the rest, once each, and hears no more after it is let go.
    #[tokio::test]
    async fn one_that_joins_late_misses_and_repeats_nothing() {
        let (asker, mut asked) = mpsc::channel(8);
        let feed = ReplyFeed::new(asker);
        let door = feed.open_door();
        feed.send(write("Hel")).await;
        let (written, mut events) = door.join(&[json!({"type": "text", "text": "Hel"})]).unwrap();
        feed.send(write("lo")).await;
        assert_eq!(written, [write("Hel")]);
        assert_eq!(events.recv().await, Some(write("lo")));
        assert_eq!(asked.recv().await, Some(write("Hel")));
        assert_eq!(asked.recv().await, Some(write("lo")));

        feed.close();
        assert!(door.join(&[]).is_none());
        feed.send(write("!")).await;
        assert_eq!(events.recv().await, Some(write("!")));
        assert_eq!(asked.recv().await, Some(write("!")));
        // The reply is over: so is every stream of it, though it is still listed.
        drop(feed);
        assert_eq!((asked.recv().await, events.recv().await), (None, None));
        assert!(door.join(&[]).is_none());
    }
}
