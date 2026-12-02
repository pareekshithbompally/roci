//! Writes a chat tool proposes (a to-do, a memory): as the old chat did, the tool answers `Proposed` at once and tells
//! the model the user confirms it on a card; the card is `Event::ApprovalRequested`, and the user's answer
//! (`Backend::answer_approval`) commits the write or drops it. Waiting inside the tool call instead would run into the
//! tool bridge's timeout while the user reads the card.

use std::collections::{HashMap, HashSet};

use futures::future::BoxFuture;
use parking_lot::Mutex;
use roci_ai::tools::suggest_memory::{MemoryAction, commit_memory_change, is_same_memory};
use roci_ai::tools::suggest_todo::commit_todo_change;
use roci_ai::tools::{Approval, Decision, Proposal};
use roci_core::sessions::SessionId;
use roci_core::store::Store;

use crate::events::{ApiEvent, ApprovalRequest, OwnEvents};
use crate::{ApiError, ApiResult, Backend};

struct Waiting {
    proposal: Proposal,
    session_id: Option<SessionId>,
}

/// The proposals waiting for the user, and the memories they declined this run.
pub(crate) struct ChatApprovals {
    store: Store,
    events: OwnEvents,
    waiting: Mutex<HashMap<String, Waiting>>,
    declined: Mutex<HashSet<String>>,
}

impl ChatApprovals {
    pub(crate) fn new(store: Store, events: OwnEvents) -> Self {
        Self {
            store,
            events,
            waiting: Mutex::default(),
            declined: Mutex::default(),
        }
    }

    /// The user's answer: approved, the write is committed; declined, it is dropped (a declined memory isn't proposed
    /// again this run).
    async fn answer(&self, approval_id: &str, approved: bool, edited_text: Option<String>) -> ApiResult<()> {
        let mut waiting = self
            .waiting
            .lock()
            .remove(approval_id)
            .ok_or_else(|| ApiError::new("not_found", format!("no proposal {approval_id} is waiting")))?;
        if let Some(text) = edited_text.filter(|t| !t.trim().is_empty()) {
            match &mut waiting.proposal {
                Proposal::Todo(change) => change.text = text,
                Proposal::Memory(change) => change.text = text,
            }
        }
        match (&waiting.proposal, approved) {
            (Proposal::Todo(change), true) => commit_todo_change(&self.store, change, None).await?,
            (Proposal::Memory(change), true) => commit_memory_change(&self.store, change).await?,
            (Proposal::Memory(change), false) if change.action != MemoryAction::Forget => {
                self.declined.lock().insert(change.text.trim().to_lowercase());
            }
            (_, false) => {}
        }
        Ok(())
    }
}

impl Approval for ChatApprovals {
    fn ask<'a>(
        &'a self,
        proposal: &'a Proposal,
        session_id: Option<&'a SessionId>,
    ) -> BoxFuture<'a, roci_ai::Result<Decision>> {
        Box::pin(async move {
            let approval_id = roci_core::new_id();
            let kind = match proposal {
                Proposal::Todo(_) => "todo",
                Proposal::Memory(_) => "memory",
            };
            let request = ApprovalRequest {
                approval_id: approval_id.clone(),
                session_id: session_id.map(ToString::to_string),
                kind: kind.into(),
                proposal_json: serde_json::to_string(proposal)?,
            };
            self.waiting.lock().insert(
                approval_id,
                Waiting {
                    proposal: proposal.clone(),
                    session_id: session_id.cloned(),
                },
            );
            self.events.send_event(ApiEvent::ApprovalRequested { request });
            Ok(Decision::Proposed)
        })
    }

    fn waiting_memory(&self, session_id: Option<&SessionId>) -> Option<String> {
        self.waiting
            .lock()
            .values()
            .find_map(|waiting| match &waiting.proposal {
                Proposal::Memory(change) if waiting.session_id.as_ref() == session_id => Some(change.text.clone()),
                _ => None,
            })
    }

    fn declined_memory(&self, text: &str) -> bool {
        self.declined
            .lock()
            .iter()
            .any(|declined| is_same_memory(declined, text))
    }
}

impl Backend {
    /// The user approved or declined a proposed write (`ApiEvent::ApprovalRequested`), with the text they edited on
    /// the card, if they did.
    pub async fn answer_approval(
        &self,
        approval_id: String,
        approved: bool,
        edited_text: Option<String>,
    ) -> ApiResult<()> {
        self.inner.approvals.answer(&approval_id, approved, edited_text).await
    }
}
