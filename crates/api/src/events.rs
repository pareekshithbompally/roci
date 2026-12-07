//! What the apps hear without asking: every core event, plus the API's own (a write a chat tool proposes, the calendar
//! changing), on one stream. A subscriber that falls behind is told how much it missed instead of losing it silently.

use serde::Serialize;
use tokio::sync::broadcast;
use tokio::sync::broadcast::error::RecvError;

use roci_core::events::Event;

/// How many API events a slow subscriber may fall behind before it misses some.
const CHANNEL_CAPACITY: usize = 256;

/// A write a chat tool proposed, waiting for the user (`Backend::answer_approval`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ApprovalRequest {
    pub approval_id: String,
    /// The chat it was proposed in.
    pub session_id: Option<String>,
    /// `todo` or `memory`.
    pub kind: String,
    /// The proposed change as JSON (`ai::tools::Proposal`), for the card.
    pub proposal_json: String,
}

/// One event on the API's stream.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ApiEvent {
    /// Something core announced.
    Core { event: Event },
    /// This subscriber fell behind and `missed` events were dropped; read what it shows again.
    Lagged { missed: u64 },
    /// A chat tool proposed a write; the user approves or declines it.
    ApprovalRequested { request: ApprovalRequest },
    /// An MCP tool asks to run; answer with `Backend::answer_mcp_approval`. The call waits for the answer.
    McpApprovalRequested { request: roci_ai::mcp::McpApprovalRequest },
    /// The calendar's events changed (the Mac app reported it): read them again.
    CalendarChanged,
    /// A meeting reminder's Record or Join & record was pressed: the app records this event (and opens its call link
    /// first when `join`).
    MeetingRecordRequested {
        event: Box<roci_core::integrations::calendar::CalendarEvent>,
        join: bool,
    },
    /// The Hex row's state changed (the watcher, a catch-up): read `get_hex_sync` again.
    HexSyncChanged,
}

/// The API's own events, sent beside core's.
#[derive(Debug, Clone)]
pub(crate) struct OwnEvents {
    sender: broadcast::Sender<ApiEvent>,
}

impl OwnEvents {
    pub(crate) fn new() -> Self {
        let (sender, _) = broadcast::channel(CHANNEL_CAPACITY);
        Self { sender }
    }

    pub(crate) fn send_event(&self, event: ApiEvent) {
        let _ = self.sender.send(event);
    }

    pub(crate) fn subscribe_events(&self) -> broadcast::Receiver<ApiEvent> {
        self.sender.subscribe()
    }
}

/// A subscription to every event from now on. Read it with `next_event`.
pub struct EventStream {
    core: Option<broadcast::Receiver<Event>>,
    own: Option<broadcast::Receiver<ApiEvent>>,
}

impl EventStream {
    pub(crate) fn new(core: broadcast::Receiver<Event>, own: &OwnEvents) -> Self {
        Self {
            core: Some(core),
            own: Some(own.subscribe_events()),
        }
    }

    /// The next event; None once both streams have closed (the backend is gone).
    pub async fn next_event(&mut self) -> Option<ApiEvent> {
        loop {
            match (&mut self.core, &mut self.own) {
                (None, None) => return None,
                (Some(core), None) => match read(core.recv().await, |event| ApiEvent::Core { event }) {
                    Some(event) => return Some(event),
                    None => self.core = None,
                },
                (None, Some(own)) => match read(own.recv().await, |event| event) {
                    Some(event) => return Some(event),
                    None => self.own = None,
                },
                (Some(core), Some(own)) => {
                    tokio::select! {
                        received = core.recv() => match read(received, |event| ApiEvent::Core { event }) {
                            Some(event) => return Some(event),
                            None => self.core = None,
                        },
                        received = own.recv() => match read(received, |event| event) {
                            Some(event) => return Some(event),
                            None => self.own = None,
                        },
                    }
                }
            }
        }
    }
}

/// One receive as an API event: the event, `Lagged` for what was missed, None once closed.
fn read<T>(received: Result<T, RecvError>, wrap: impl FnOnce(T) -> ApiEvent) -> Option<ApiEvent> {
    match received {
        Ok(event) => Some(wrap(event)),
        Err(RecvError::Lagged(missed)) => Some(ApiEvent::Lagged { missed }),
        Err(RecvError::Closed) => None,
    }
}
