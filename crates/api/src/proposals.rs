//! Writes a chat tool proposes (a to-do, memory, calendar or settings change), each kept in its tool call's result in the reply.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use futures::future::BoxFuture;
use parking_lot::Mutex;
use roci_ai::mcp::pasted::HeldKeys;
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

/// The MCP keys held back from each chat's messages, while the app is open: never saved, never sent to a model.
#[derive(Default)]
pub(crate) struct PastedKeys(Mutex<HashMap<String, HeldKeys>>);

impl PastedKeys {
    pub(crate) fn hold(&self, chat_id: &str, keys: HeldKeys) {
        if keys.is_empty() {
            return;
        }
        // The newest message's keys are the ones meant.
        self.0.lock().entry(chat_id.to_owned()).or_default().extend(keys);
    }

    /// The chat's keys that have one value.
    pub(crate) fn read(&self, chat_id: &str) -> BTreeMap<String, String> {
        let held = self.0.lock();
        let keys = held.get(chat_id).into_iter().flatten();
        keys.filter_map(|(name, key)| Some((name.clone(), key.clone()?)))
            .collect()
    }
}

/// What the user changed on a proposal's card before approving it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProposalEdits {
    /// The words they gave it (a to-do, a memory, an event's title).
    pub text: Option<String>,
    /// The settings changes they left out, by place.
    pub left_out: Vec<u32>,
    /// The keys they typed for an MCP server, by name: kept with the server alone.
    pub keys: HashMap<String, String>,
}

impl Backend {
    /// The user's answer to the write that call `call_id` of reply `message_id` proposed, with what they changed on its
    /// card. It is recorded first, so it is saved once however often it is pressed; a save that fails asks again.
    pub async fn answer_proposal(
        &self,
        message_id: String,
        call_id: String,
        approved: bool,
        edits: ProposalEdits,
    ) -> ApiResult<ProposedWrite> {
        let keys = edits.keys.clone().into_iter().collect();
        self.settle_proposal(
            &message_id,
            &call_id,
            Decision::Proposed,
            |write| answer(write, approved, edits),
            keys,
        )
        .await
    }

    /// Puts back the settings that call `call_id` of reply `message_id` changed.
    pub async fn undo_proposal(&self, message_id: String, call_id: String) -> ApiResult<ProposedWrite> {
        let undo = |write| ProposedWrite {
            decision: Decision::Undone,
            ..write
        };
        self.settle_proposal(&message_id, &call_id, Decision::Committed, undo, BTreeMap::new())
            .await
    }

    /// Takes a proposal standing at `from` to what `settle` makes of it and carries that out; one that fails goes back.
    async fn settle_proposal(
        &self,
        message_id: &str,
        call_id: &str,
        from: Decision,
        settle: impl FnOnce(ProposedWrite) -> ProposedWrite,
        keys: BTreeMap<String, String>,
    ) -> ApiResult<ProposedWrite> {
        let mut was = None;
        let settled = self
            .change_message_parts(message_id, |parts| {
                let output = find_output(parts, call_id)?;
                let write = read_proposed(output)?;
                if write.decision != from {
                    return Err(ApiError::new("invalid_input", "this was answered already"));
                }
                was = Some(write.clone());
                let settled = settle(write);
                write_proposed(output, &settled);
                Ok(settled)
            })
            .await?;
        let carried_out = self.carry_out(settled.clone(), keys).await;
        let kept = match &carried_out {
            Ok(done) if *done == settled => return carried_out,
            Ok(done) => Some(done.clone()),
            Err(_) => was,
        };
        if let Some(kept) = kept {
            self.change_message_parts(message_id, |parts| {
                write_proposed(find_output(parts, call_id)?, &kept);
                Ok(())
            })
            .await?;
        }
        carried_out
    }

    /// Saves what was approved, or puts it back; returns it with what went wrong. A declined memory isn't suggested again.
    async fn carry_out(&self, mut write: ProposedWrite, keys: BTreeMap<String, String>) -> ApiResult<ProposedWrite> {
        match (&mut write.proposal, write.decision) {
            (Proposal::Settings(change), Decision::Committed) => {
                *change = self.apply_settings(std::mem::take(change), keys).await?;
            }
            (Proposal::Settings(change), Decision::Undone) => {
                self.undo_settings_change(change).await?;
            }
            (proposal, Decision::Committed) => {
                commit_proposal(
                    proposal,
                    self.store(),
                    Some(self.inner.todo_reminders.as_ref()),
                    self.inner.calendar.as_ref(),
                )
                .await?;
            }
            (_, Decision::Undone) => {
                return Err(ApiError::new("invalid_input", "only settings can be put back"));
            }
            (Proposal::Memory(change), Decision::Declined) if change.action != MemoryAction::Forget => {
                self.inner.declined_memories.add(&change.text);
            }
            _ => {}
        }
        Ok(write)
    }
}

fn answer(write: ProposedWrite, approved: bool, edits: ProposalEdits) -> ProposedWrite {
    if !approved {
        return ProposedWrite {
            decision: Decision::Declined,
            ..write
        };
    }
    let mut proposal = match edits.text.filter(|text| !text.trim().is_empty()) {
        Some(text) => write.proposal.with_text(text),
        None => write.proposal,
    };
    if let Proposal::Settings(change) = &mut proposal {
        for (place, one) in (0_u32..).zip(&mut change.changes) {
            one.left_out = edits.left_out.contains(&place);
        }
    }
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
