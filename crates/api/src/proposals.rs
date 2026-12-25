//! Writes a chat tool proposes (a to-do, memory, calendar, settings or skill change), each kept in its tool call's result in the reply.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use futures::future::BoxFuture;
use parking_lot::Mutex;
use roci_ai::mcp::pasted::HeldKeys;
use roci_ai::tools::held::HeldCall;
use roci_ai::tools::memory::{MemoryAction, is_same_memory};
use roci_ai::tools::people::change::{EntityChange, commit_entity_changes};
use roci_ai::tools::routine::RoutineChange;
use roci_ai::tools::skill::commit_skill_change;
use roci_ai::tools::{
    AgentTool as _, Approval, Decision, Proposal, ProposedWrite, ToolContext, commit_proposal, run_tool,
};
use roci_core::routines::{RoutineDraft, RoutineId, get_routine};
use serde_json::{Value, json};

use crate::error::describe_failure;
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
    /// The changes they left out of a card with several, by place.
    pub left_out: Vec<u32>,
    /// The keys they typed for an MCP server, by name: kept with the server alone.
    pub keys: HashMap<String, String>,
}

impl Backend {
    /// The user's answer to the write that call `call_id` of reply `message_id` proposed.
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
            Ok(done) if *done == settled => None,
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
        self.announce_message_run(message_id).await;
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
            (Proposal::Entities { changes }, Decision::Committed) => {
                self.commit_people(changes).await?;
            }
            (Proposal::Routine(change), Decision::Committed) => {
                let id = self.commit_routine(change).await?;
                change.routine.id = Some(id);
            }
            (Proposal::Call(call), Decision::Committed) => {
                call.result = Some(self.make_held_call(call).await?);
            }
            (Proposal::Skill(change), Decision::Committed) => {
                if let Some(problem) = commit_skill_change(self.store(), change).await? {
                    return Err(ApiError::new("invalid_input", problem));
                }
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
            (Proposal::Memory(change), Decision::Declined) if change.action != MemoryAction::Delete => {
                self.inner.declined_memories.add(&change.text);
            }
            _ => {}
        }
        Ok(write)
    }

    /// Saves the changes the user left in; one that no longer fits says why, and it fails only when none could be saved.
    async fn commit_people(&self, changes: &mut [EntityChange]) -> ApiResult<()> {
        let mut chosen: Vec<&mut EntityChange> = changes.iter_mut().filter(|one| !one.left_out).collect();
        if chosen.is_empty() {
            return Err(ApiError::new("invalid_input", "every change was left out"));
        }
        let given = chosen.iter().map(|one| (**one).clone()).collect();
        let saved = commit_entity_changes(self.store(), given).await?;
        for (one, saved) in chosen.iter_mut().zip(saved) {
            one.problem = saved.err().map(|error| describe_failure(&error.into()));
        }
        let problems: Vec<&str> = chosen.iter().filter_map(|one| one.problem.as_deref()).collect();
        if problems.len() == chosen.len() {
            return Err(ApiError::new("invalid_input", problems.join("\n")));
        }
        Ok(())
    }

    /// The routine change that call `call_id` of reply `message_id` proposed, while it is open.
    pub(crate) async fn read_proposed_routine(&self, message_id: &str, call_id: &str) -> ApiResult<RoutineChange> {
        self.change_message_parts(message_id, |parts| {
            let write = read_proposed(find_output(parts, call_id)?)?;
            match write.proposal {
                Proposal::Routine(change) if write.decision == Decision::Proposed => Ok(*change),
                _ => Err(ApiError::new("invalid_input", "this was answered already")),
            }
        })
        .await
    }

    /// Notes on its card that the drafted routine is saved as `id`: approving it then turns that one on.
    pub(crate) async fn keep_tried_routine(&self, message_id: &str, call_id: &str, id: &RoutineId) -> ApiResult<()> {
        let id = id.clone();
        let store = self.store();
        let saved = store.read_blocking(move |conn| get_routine(conn, &id)).await?;
        self.change_message_parts(message_id, |parts| {
            let output = find_output(parts, call_id)?;
            let mut write = read_proposed(output)?;
            if let Proposal::Routine(change) = &mut write.proposal {
                let enabled = change.routine.enabled;
                if let Some(draft) = saved.to_draft() {
                    change.original = Some(draft.clone());
                    change.routine = RoutineDraft { enabled, ..draft };
                }
                // Saved with it: it is a skill like any other now.
                change.new_skill = None;
            }
            write_proposed(output, &write);
            Ok(())
        })
        .await
    }

    /// Makes a call a run held, exactly as its card showed it; what it returned.
    async fn make_held_call(&self, call: &HeldCall) -> ApiResult<String> {
        let failed = |words: String| ApiError::new("held_call", words);
        let Some(server) = &call.server else {
            let notes = self
                .notes_tool()
                .filter(|tool| tool.name() == call.tool)
                .ok_or_else(|| ApiError::unavailable(format!("{} isn't available here", call.tool)))?;
            let context = ToolContext {
                approval: Arc::new(ReplyApproval::new(self.inner.declined_memories.clone())),
                session_id: None,
                context_tokens: None,
            };
            let result = run_tool(&notes, call.arguments.clone(), &context, "").await;
            return if result.is_error {
                Err(failed(result.content))
            } else {
                Ok(result.content)
            };
        };
        let token = roci_core::new_id();
        let arguments = call.arguments.as_object().cloned();
        let client = &self.inner.mcp.client;
        let output = client.call_mcp_tool(server, &call.tool, arguments, &token).await?;
        if output.is_error {
            return Err(failed(output.text));
        }
        Ok(output.text)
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
    let is_left_out = |place| edits.left_out.contains(&place);
    match &mut proposal {
        Proposal::Settings(change) => {
            for (place, one) in (0_u32..).zip(&mut change.changes) {
                one.left_out = is_left_out(place);
            }
        }
        Proposal::Entities { changes } => {
            for (place, one) in (0_u32..).zip(changes) {
                one.left_out = is_left_out(place);
            }
        }
        _ => {}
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

#[cfg(test)]
mod tests {
    use super::*;
    use roci_core::knowledge::{find_entities, get_entity};

    fn make_card(action: &str, id: Option<&str>, name: &str) -> Value {
        json!({ "action": action, "original": null, "other": null, "edit": {
            "id": id, "entity_type": "person", "is_self": false, "combine": false,
            "profile": { "name": name, "other_names": [], "emails": [] },
        }})
    }

    fn read_write(proposal: Value) -> ProposedWrite {
        let output = json!({ "meta": { "proposed": { "proposal": proposal, "decision": "proposed" } } });
        read_proposed(&output).unwrap()
    }

    // Only the ticked changes are saved, a stale one says so and holds back no other, and a card kept before `changes` still opens.
    #[tokio::test]
    async fn an_approval_saves_the_ticked_changes_to_people() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        let mut old = make_card("create", None, "Ada Stone");
        old["kind"] = "entity".into();
        let old = answer(read_write(old), true, ProposalEdits::default());
        backend.carry_out(old, BTreeMap::new()).await.unwrap();
        let list = async || {
            let store = backend.store();
            store
                .read_blocking(|conn| find_entities(conn, "", None, 10))
                .await
                .unwrap()
        };
        let ada = list().await.remove(0).id;

        let mut rename = make_card("update", Some(ada.as_str()), "Ada Stone");
        rename["original"] = rename["edit"]["profile"].clone();
        rename["edit"]["profile"]["role"] = "Designer".into();
        let changes = [
            rename,
            make_card("create", None, "Left Out"),
            make_card("remove", Some("gone"), "Gone"),
            make_card("create", None, "Sam Lee"),
        ];
        let many = read_write(json!({ "kind": "entities", "changes": changes }));
        let edits = ProposalEdits {
            left_out: vec![1],
            ..ProposalEdits::default()
        };
        let done = backend
            .carry_out(answer(many, true, edits), BTreeMap::new())
            .await
            .unwrap();

        let Proposal::Entities { changes } = done.proposal else {
            panic!("another proposal");
        };
        let problems: Vec<bool> = changes.iter().map(|one| one.problem.is_some()).collect();
        assert_eq!(problems, [false, false, true, false]);
        let mut names: Vec<String> = list().await.into_iter().map(|hit| hit.name).collect();
        names.sort();
        assert_eq!(names, ["Ada Stone", "Sam Lee"]);
        let store = backend.store();
        let card = store.read_blocking(move |conn| get_entity(conn, &ada)).await.unwrap();
        assert_eq!(card.unwrap().profile.role.as_deref(), Some("Designer"));
    }
}
