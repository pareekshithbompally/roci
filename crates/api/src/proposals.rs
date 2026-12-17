//! Writes a chat tool proposes (a to-do, memory or calendar change), each kept in its tool call's result in the reply.

use std::collections::HashSet;
use std::sync::Arc;

use futures::future::BoxFuture;
use parking_lot::Mutex;
use roci_ai::tools::suggest_memory::{MemoryAction, is_same_memory};
use roci_ai::tools::{Approval, Decision, Proposal, ProposedWrite, commit_proposal};
use serde_json::{Value, json};

use crate::{ApiError, ApiResult, Backend};

/// The memories the user declined while the app has been open, in any chat.
#[derive(Default)]
pub(crate) struct DeclinedMemories(Mutex<HashSet<String>>);

impl DeclinedMemories {
    fn add(&self, text: &str) {
        self.0.lock().insert(text.to_owned());
    }

    fn contains(&self, text: &str) -> bool {
        self.0.lock().iter().any(|declined| is_same_memory(declined, text))
    }
}

/// Who confirms what one reply proposes: the user, on its card, whenever they like.
pub(crate) struct ReplyApproval {
    declined: Arc<DeclinedMemories>,
    suggested: Mutex<Option<String>>,
}

impl ReplyApproval {
    pub(crate) fn new(declined: Arc<DeclinedMemories>) -> Self {
        Self {
            declined,
            suggested: Mutex::default(),
        }
    }
}

impl Approval for ReplyApproval {
    fn ask<'a>(&'a self, proposal: &'a Proposal) -> BoxFuture<'a, roci_ai::Result<Decision>> {
        if let Proposal::Memory(change) = proposal {
            *self.suggested.lock() = Some(change.text.clone());
        }
        Box::pin(async { Ok(Decision::Proposed) })
    }

    fn suggested_memory(&self) -> Option<String> {
        self.suggested.lock().clone()
    }

    fn declined_memory(&self, text: &str) -> bool {
        self.declined.contains(text)
    }
}

impl Backend {
    /// The user's answer to the write that call `call_id` of reply `message_id` proposed, with the words they gave it on
    /// its card. It is recorded first, so it is saved once however often it is pressed; a save that fails asks again.
    pub async fn answer_proposal(
        &self,
        message_id: String,
        call_id: String,
        approved: bool,
        edited_text: Option<String>,
    ) -> ApiResult<ProposedWrite> {
        let mut asked = None;
        let answered = self
            .change_message_parts(&message_id, |parts| {
                let output = find_output(parts, &call_id)?;
                let write = read_proposed(output)?;
                if write.decision != Decision::Proposed {
                    return Err(ApiError::new("invalid_input", "this was answered already"));
                }
                asked = Some(write.clone());
                let answered = answer(write, approved, edited_text);
                write_proposed(output, &answered);
                Ok(answered)
            })
            .await?;
        if let Err(error) = self.carry_out(&answered).await {
            if let Some(asked) = asked {
                self.change_message_parts(&message_id, |parts| {
                    write_proposed(find_output(parts, &call_id)?, &asked);
                    Ok(())
                })
                .await?;
            }
            return Err(error);
        }
        Ok(answered)
    }

    /// Saves what was approved; a declined memory isn't suggested again.
    async fn carry_out(&self, write: &ProposedWrite) -> ApiResult<()> {
        match (&write.proposal, write.decision) {
            (proposal, Decision::Committed) => commit_proposal(
                proposal,
                self.store(),
                Some(self.inner.todo_reminders.as_ref()),
                self.inner.calendar.as_ref(),
            )
            .await
            .map_err(Into::into),
            (Proposal::Memory(change), Decision::Declined) if change.action != MemoryAction::Forget => {
                self.inner.declined_memories.add(&change.text);
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

fn answer(write: ProposedWrite, approved: bool, edited_text: Option<String>) -> ProposedWrite {
    if !approved {
        return ProposedWrite {
            decision: Decision::Declined,
            ..write
        };
    }
    let proposal = match edited_text.filter(|text| !text.trim().is_empty()) {
        Some(text) => write.proposal.with_text(text),
        None => write.proposal,
    };
    ProposedWrite {
        proposal,
        decision: Decision::Committed,
    }
}

/// The stored result of call `call_id`.
fn find_output<'a>(parts: &'a mut [Value], call_id: &str) -> ApiResult<&'a mut Value> {
    parts
        .iter_mut()
        .find(|part| part["toolCallId"] == call_id)
        .and_then(|part| part.get_mut("output"))
        .ok_or_else(|| ApiError::new("not_found", format!("no result of call {call_id}")))
}

fn read_proposed(output: &Value) -> ApiResult<ProposedWrite> {
    serde_json::from_value(output["meta"]["proposed"].clone())
        .map_err(|_| ApiError::new("not_found", "this call proposed nothing"))
}

/// Puts `write` in its call's result, for its card and for the model.
fn write_proposed(output: &mut Value, write: &ProposedWrite) {
    output["content"] = json!(write.describe());
    output["meta"]["proposed"] = json!(write);
}
