//! Writes a chat tool proposes: a card on the reply's stream (`ChatEvent::Proposed`), kept with its chat until answered.

use std::collections::HashSet;
use std::sync::Arc;

use futures::future::BoxFuture;
use parking_lot::Mutex;
use roci_ai::tools::apple_calendar::commit_event;
use roci_ai::tools::suggest_memory::{MemoryAction, commit_memory_change, is_same_memory};
use roci_ai::tools::suggest_todo::{TodoAction, commit_todo_change};
use roci_ai::tools::{Approval, Decision, Proposal};
use roci_core::integrations::calendar::{CalendarSource, EventDraft};
use roci_core::sessions::SessionId;
use roci_core::store::Store;
use serde::Serialize;
use tokio::sync::mpsc;

use crate::chat::ChatEvent;
use crate::meetings::{TodoReminders, read_local_time};
use crate::{ApiError, ApiResult, Backend};

/// A proposed write waiting for the user, as its card shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ApprovalRequest {
    pub approval_id: String,
    /// The chat it was proposed in.
    pub session_id: Option<String>,
    pub proposal: ProposalView,
}

/// What a proposal writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalKind {
    Todo,
    Memory,
    Event,
}

/// What a proposal does to it: delete is a to-do's, forget a memory's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalAction {
    Create,
    Update,
    Delete,
    Forget,
}

/// What a write proposes, flat for its card.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ProposalView {
    pub kind: ProposalKind,
    pub action: ProposalAction,
    pub text: String,
    pub original_text: Option<String>,
    pub due_date: Option<String>,
    /// When its reminder fires (Unix ms).
    pub reminder_at: Option<i64>,
    pub owner: Option<String>,
    pub done: Option<bool>,
    pub meeting_title: Option<String>,
    /// A memory's subject: its name.
    pub about_name: Option<String>,
    /// A memory's subject: its kind (`person`, `project`, …).
    pub about_kind: Option<String>,
    /// The calendar event as it will be (its title is `text`).
    pub event: Option<EventDraft>,
}

impl From<&Proposal> for ProposalView {
    fn from(proposal: &Proposal) -> Self {
        match proposal {
            Proposal::Todo(change) => Self {
                kind: ProposalKind::Todo,
                action: match change.action {
                    TodoAction::Create => ProposalAction::Create,
                    TodoAction::Update => ProposalAction::Update,
                    TodoAction::Delete => ProposalAction::Delete,
                },
                text: change.text.clone(),
                original_text: change.original_text.clone(),
                due_date: change.due_date.clone(),
                reminder_at: change.reminder_date_time.as_deref().and_then(read_local_time),
                owner: change.owner.clone(),
                done: change.done,
                meeting_title: change.meeting_title.clone(),
                about_name: None,
                about_kind: None,
                event: None,
            },
            Proposal::Memory(change) => Self {
                kind: ProposalKind::Memory,
                action: match change.action {
                    MemoryAction::Create => ProposalAction::Create,
                    MemoryAction::Update => ProposalAction::Update,
                    MemoryAction::Forget => ProposalAction::Forget,
                },
                text: change.text.clone(),
                original_text: change.original_text.clone(),
                due_date: None,
                reminder_at: None,
                owner: None,
                done: None,
                meeting_title: None,
                about_name: change.about.as_ref().map(|(name, _)| name.clone()),
                about_kind: change.about.as_ref().map(|(_, kind)| kind.clone()),
                event: None,
            },
            Proposal::Event(draft) => Self {
                kind: ProposalKind::Event,
                action: match draft.original {
                    Some(_) => ProposalAction::Update,
                    None => ProposalAction::Create,
                },
                text: draft.title.clone(),
                original_text: None,
                due_date: None,
                reminder_at: None,
                owner: None,
                done: None,
                meeting_title: None,
                about_name: None,
                about_kind: None,
                event: Some(draft.clone()),
            },
        }
    }
}

struct Waiting {
    proposal: Proposal,
    session_id: Option<SessionId>,
}

/// The proposals waiting for the user, oldest first, and the memories they declined this run.
pub(crate) struct ChatApprovals {
    store: Store,
    reminders: Arc<TodoReminders>,
    calendar: Option<Arc<dyn CalendarSource>>,
    waiting: Mutex<Vec<(String, Waiting)>>,
    declined: Mutex<HashSet<String>>,
}

impl ChatApprovals {
    pub(crate) fn new(store: Store, reminders: Arc<TodoReminders>, calendar: Option<Arc<dyn CalendarSource>>) -> Self {
        Self {
            store,
            reminders,
            calendar,
            waiting: Mutex::default(),
            declined: Mutex::default(),
        }
    }

    /// Keeps a proposal waiting for its answer, and returns its card.
    fn register(&self, proposal: &Proposal, session_id: Option<&SessionId>) -> ApprovalRequest {
        let approval_id = roci_core::new_id();
        self.waiting.lock().push((
            approval_id.clone(),
            Waiting {
                proposal: proposal.clone(),
                session_id: session_id.cloned(),
            },
        ));
        ApprovalRequest {
            approval_id,
            session_id: session_id.map(ToString::to_string),
            proposal: proposal.into(),
        }
    }

    /// The cards still waiting in chat `session_id`.
    pub(crate) fn list_waiting(&self, session_id: &str) -> Vec<ApprovalRequest> {
        self.waiting
            .lock()
            .iter()
            .filter(|(_, waiting)| waiting.session_id.as_ref().is_some_and(|id| id.0 == session_id))
            .map(|(approval_id, waiting)| ApprovalRequest {
                approval_id: approval_id.clone(),
                session_id: Some(session_id.to_owned()),
                proposal: (&waiting.proposal).into(),
            })
            .collect()
    }

    /// Approved, the write is committed; declined, it is dropped; a failed commit keeps it waiting for another try.
    async fn answer(&self, approval_id: &str, approved: bool, edited_text: Option<String>) -> ApiResult<()> {
        let mut waiting = {
            let mut list = self.waiting.lock();
            let index = list
                .iter()
                .position(|(id, _)| id == approval_id)
                .ok_or_else(|| ApiError::new("not_found", format!("no proposal {approval_id} is waiting")))?;
            list.remove(index).1
        };
        if let Some(text) = edited_text.filter(|t| !t.trim().is_empty()) {
            match &mut waiting.proposal {
                Proposal::Todo(change) => change.text = text,
                Proposal::Memory(change) => change.text = text,
                Proposal::Event(draft) => draft.title = text,
            }
        }
        let committed = match (&waiting.proposal, approved) {
            (Proposal::Todo(change), true) => {
                commit_todo_change(&self.store, change, Some(self.reminders.as_ref())).await
            }
            (Proposal::Memory(change), true) => commit_memory_change(&self.store, change).await,
            (Proposal::Event(draft), true) => match &self.calendar {
                Some(calendar) => commit_event(calendar, draft).await,
                None => Err(roci_core::Error::Unavailable("no calendar on this device".into()).into()),
            },
            (Proposal::Memory(change), false) if change.action != MemoryAction::Forget => {
                self.declined.lock().insert(change.text.trim().to_lowercase());
                Ok(())
            }
            (_, false) => Ok(()),
        };
        if let Err(error) = committed {
            self.waiting.lock().push((approval_id.to_owned(), waiting));
            return Err(error.into());
        }
        Ok(())
    }
}

/// A reply's proposals: kept with the chat's waiting cards and shown on the reply's own stream.
pub(crate) struct ReplyApproval {
    pub(crate) approvals: Arc<ChatApprovals>,
    pub(crate) sender: mpsc::Sender<ChatEvent>,
}

impl Approval for ReplyApproval {
    fn ask<'a>(
        &'a self,
        proposal: &'a Proposal,
        session_id: Option<&'a SessionId>,
    ) -> BoxFuture<'a, roci_ai::Result<Decision>> {
        Box::pin(async move {
            let request = self.approvals.register(proposal, session_id);
            let _ = self.sender.send(ChatEvent::Proposed { request }).await;
            Ok(Decision::Proposed)
        })
    }

    fn waiting_memory(&self, session_id: Option<&SessionId>) -> Option<String> {
        self.approvals
            .waiting
            .lock()
            .iter()
            .find_map(|(_, waiting)| match &waiting.proposal {
                Proposal::Memory(change) if waiting.session_id.as_ref() == session_id => Some(change.text.clone()),
                _ => None,
            })
    }

    fn declined_memory(&self, text: &str) -> bool {
        self.approvals
            .declined
            .lock()
            .iter()
            .any(|declined| is_same_memory(declined, text))
    }
}

impl Backend {
    /// The user's answer to a proposed write (`ChatEvent::Proposed`), with the text they edited on its card.
    pub async fn answer_approval(
        &self,
        approval_id: String,
        approved: bool,
        edited_text: Option<String>,
    ) -> ApiResult<()> {
        self.inner.approvals.answer(&approval_id, approved, edited_text).await
    }
}

#[cfg(test)]
mod tests {
    use roci_ai::tools::suggest_todo::TodoChange;
    use roci_core::meetings::todos::list_todos_with_reminders;

    use super::*;

    #[tokio::test]
    async fn approving_a_to_do_with_a_reminder_schedules_it() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        let change = TodoChange {
            action: TodoAction::Create,
            todo_id: None,
            original_text: None,
            text: "Send the deck".into(),
            due_date: None,
            reminder_date_time: Some("2030-01-02T09:00".into()),
            owner: None,
            done: None,
            meeting_id: None,
            meeting_title: None,
        };
        let session = SessionId("c1".into());
        let request = backend
            .inner
            .approvals
            .register(&Proposal::Todo(change), Some(&session));
        assert_eq!(backend.inner.approvals.list_waiting("c1"), vec![request.clone()]);
        backend.answer_approval(request.approval_id, true, None).await.unwrap();
        let (todos, _) = backend
            .store()
            .write_blocking(|conn| list_todos_with_reminders(conn, None, None, None, None))
            .await
            .unwrap();
        assert!(todos[0].reminder.is_some());
        assert!(backend.inner.approvals.list_waiting("c1").is_empty());
    }
}
