//! suggest_memory: save a lasting fact (about the user, or about a person, organization, project or event in their work),
//! correct one, or forget one. The user approves it on a card above the chat box; nothing is written until they do. Chat
//! only: memory is never written from outside the app.

use futures::future::BoxFuture;
use roci_core::knowledge::EntityRef;
use roci_core::memories::{
    MemoryGraph, MemoryId, MemoryInput, MemoryRow, delete_memory, get_memory_graph, save_memory,
};
use roci_core::store::Store;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    AgentTool, Args, Decision, Proposal, ToolContext, ToolData, ToolResult, ToolResultMeta, core_error, fail, ok,
};
use crate::Result;

pub const SUGGEST_MEMORY_TOOL: &str = "suggest_memory";

const ACTIONS: [&str; 2] = ["save", "forget"];
/// The kinds an entity may be (the knowledge graph's, which refuses any other).
const ENTITY_KINDS: [&str; 5] = ["person", "organization", "project", "event", "topic"];
/// Longest memory and longest name, in characters.
const MAX_MEMORY_CHARS: usize = 500;
const MAX_NAME_CHARS: usize = 100;

const FROM: &str = "the memories in your instructions";

const DESCRIPTION: &str = "Suggest saving or forgetting one memory: only what the user asks you to remember, or a lasting fact about them or the people, organizations and projects in their work (facts about the user go here, not to another tool). Never one-off, secret, health or financial details; at most one per reply; never one already saved. `about` names someone else; `replaces` corrects a saved memory. The user approves it on a card: say you suggested it, never that it is saved.";

/// What a memory change does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryAction {
    Create,
    Update,
    Forget,
}

impl MemoryAction {
    fn as_str(self) -> &'static str {
        match self {
            MemoryAction::Create => "create",
            MemoryAction::Update => "update",
            MemoryAction::Forget => "forget",
        }
    }
}

/// One memory change, as the card shows it and the commit writes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MemoryChange {
    pub action: MemoryAction,
    /// The memory it changes (update, forget); none when creating.
    pub memory_id: Option<String>,
    /// That memory's text before the change, shown on the card (update, forget).
    pub original_text: Option<String>,
    /// The text to save (the user may edit it first).
    pub text: String,
    /// What it is about: (name, entity type); none = the user (or, for an update, what it was about).
    pub about: Option<(String, String)>,
}

/// The same memory, compared without case or surrounding blanks.
pub fn is_same_memory(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Each memory as one line the model reads: its id, what it is about ("Priya Raman (person): …"), the fact.
pub fn list_memory_lines(graph: &MemoryGraph) -> Vec<(String, String)> {
    graph
        .memories
        .iter()
        .map(|m| {
            let about = graph
                .entities
                .iter()
                .find(|e| Some(&e.id) == m.entity_id.as_ref())
                .map(|e| format!("{} ({})", e.name, e.entity_type));
            let text = match about {
                Some(about) => format!("{about}: {}", m.text),
                None => m.text.clone(),
            };
            (m.id.as_str().to_owned(), text)
        })
        .collect()
}

/// Writes one approved change; a correction keeps its memory's source, pin and subject (the store refuses one whose memory
/// was deleted meanwhile).
pub async fn commit_memory_change(store: &Store, change: &MemoryChange) -> Result<()> {
    let change = change.clone();
    store
        .run_blocking(move |conn| {
            if change.action == MemoryAction::Forget {
                return match &change.memory_id {
                    Some(id) => delete_memory(conn, &MemoryId(id.clone())),
                    None => Ok(()),
                };
            }
            let graph = get_memory_graph(conn)?;
            let saved = graph
                .memories
                .iter()
                .find(|m| Some(m.id.as_str()) == change.memory_id.as_deref());
            let about = change
                .about
                .map(|(name, entity_type)| EntityRef { name, entity_type })
                .or_else(|| {
                    let entity_id = saved.and_then(|m| m.entity_id.as_ref())?;
                    graph.entities.iter().find(|e| e.id == *entity_id).map(|e| EntityRef {
                        name: e.name.clone(),
                        entity_type: e.entity_type.clone(),
                    })
                });
            let input = MemoryInput {
                id: change.memory_id.clone().map(MemoryId),
                text: change.text.clone(),
                source: saved.map_or_else(|| "chat".to_owned(), |m| m.source.clone()),
                about,
                pinned: saved.is_some_and(|m| m.pinned),
            };
            save_memory(conn, &input, roci_core::now_ms()).map(|_| ())
        })
        .await?;
    Ok(())
}

pub struct SuggestMemoryTool {
    data: ToolData,
}

impl SuggestMemoryTool {
    pub fn new(data: ToolData) -> Self {
        Self { data }
    }
}

/// The call, checked.
struct Input {
    action: &'static str,
    text: Option<String>,
    about: Option<(String, String)>,
    replaces: Option<String>,
    memory_id: Option<String>,
}

/// `about`: a name and a kind.
fn read_about(args: &mut Args) -> Option<(String, String)> {
    let value = args.get_value("about").cloned()?;
    let Some(object) = value.as_object() else {
        args.add_problem("about", "Invalid input: expected object");
        return None;
    };
    let mut inner = Args::new(Value::Object(object.clone()));
    let name = inner.read_text("name", true);
    let name = name.filter(|n| n.chars().count() <= MAX_NAME_CHARS);
    let kind = inner.require_choice("type", &ENTITY_KINDS);
    if inner.has_problems() || name.is_none() {
        args.add_problem("about", "Give its name (at most 100 characters) and its type.");
        return None;
    }
    Some((name.unwrap_or_default(), kind.unwrap_or("person").to_owned()))
}

impl AgentTool for SuggestMemoryTool {
    fn name(&self) -> &str {
        SUGGEST_MEMORY_TOOL
    }

    fn description(&self) -> String {
        DESCRIPTION.into()
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "action": { "type": "string", "enum": ACTIONS, "description": "save a fact (new, or a correction with replaces), or forget one." },
                "text": { "type": "string", "minLength": 1, "maxLength": MAX_MEMORY_CHARS, "description": "save: the fact, one short sentence, e.g. \"Leads the Q3 launch\"." },
                "about": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string", "minLength": 1, "maxLength": MAX_NAME_CHARS, "description": "Their name, e.g. \"Priya Raman\"." },
                        "type": { "type": "string", "enum": ENTITY_KINDS }
                    },
                    "required": ["name", "type"],
                    "description": "save: who or what the fact is about; leave out for a fact about the user."
                },
                "replaces": { "type": "string", "minLength": 1, "description": format!("save: the memory this corrects, if any. Copy it exactly from {FROM}.") },
                "memory_id": { "type": "string", "minLength": 1, "description": format!("forget: the memory to forget. Copy it exactly from {FROM}.") }
            },
            "required": ["action"]
        })
    }

    fn deferred(&self) -> bool {
        true
    }

    fn execute<'a>(&'a self, args: Value, context: &'a ToolContext) -> BoxFuture<'a, Result<ToolResult>> {
        Box::pin(async move {
            let mut args = Args::new(args);
            let action = args.require_choice("action", &ACTIONS);
            let input = Input {
                action: action.unwrap_or("save"),
                text: args.read_text_max("text", MAX_MEMORY_CHARS),
                about: read_about(&mut args),
                replaces: args.read_id("replaces"),
                memory_id: args.read_id("memory_id"),
            };
            if let Some(bad) = args.finish_args(SUGGEST_MEMORY_TOOL) {
                return Ok(bad);
            }
            if input.action == "save" {
                self.save(input, context).await
            } else {
                self.forget(input, context).await
            }
        })
    }
}

impl SuggestMemoryTool {
    async fn list_saved(&self) -> Result<Vec<MemoryRow>> {
        let graph = self
            .data
            .store
            .run_blocking(|conn| get_memory_graph(conn))
            .await
            .map_err(|e| core_error(SUGGEST_MEMORY_TOOL, e))?;
        Ok(graph.memories)
    }

    /// Why a fact can't be suggested now: one waits already, the user declined it, or it is saved.
    async fn check_refusal(&self, fact: &str, context: &ToolContext) -> Result<Option<ToolResult>> {
        if let Some(waiting) = context.approval.waiting_memory(context.session_id.as_ref()) {
            return Ok(Some(fail(format!(
                "The user is still deciding on \"{waiting}\". Suggest at most one memory per reply."
            ))));
        }
        if context.approval.declined_memory(fact) {
            return Ok(Some(fail(
                "The user declined this memory already. Don't suggest it again.",
            )));
        }
        if self.list_saved().await?.iter().any(|m| is_same_memory(&m.text, fact)) {
            return Ok(Some(fail("This is already saved. Nothing to do.")));
        }
        Ok(None)
    }

    /// The saved memory with this id, or the error the model can act on.
    async fn find_memory(&self, id: &str) -> Result<std::result::Result<MemoryRow, ToolResult>> {
        let found = self.list_saved().await?.into_iter().find(|m| m.id.as_str() == id);
        Ok(found.ok_or_else(|| fail(format!("No memory has id {id}. Copy one from {FROM}."))))
    }

    async fn suggest(&self, change: MemoryChange, context: &ToolContext) -> Result<ToolResult> {
        let line = format!("{} \"{}\"", change.action.as_str(), change.text);
        let proposal = Proposal::Memory(change);
        let content = match context.approval.ask(&proposal, context.session_id.as_ref()).await? {
            Decision::Proposed => {
                format!("Suggested: {line}. The user decides on the card; it is not saved until they approve.")
            }
            Decision::Committed => format!("Done: {line}."),
            Decision::Declined => format!("Declined: {line}. The user said no."),
        };
        Ok(ok(content, ToolResultMeta::default()))
    }

    async fn save(&self, input: Input, context: &ToolContext) -> Result<ToolResult> {
        let Some(fact) = input.text else {
            return Ok(fail("save needs text: the fact."));
        };
        if let Some(refused) = self.check_refusal(&fact, context).await? {
            return Ok(refused);
        }
        let Some(replaces) = input.replaces else {
            let change = MemoryChange {
                action: MemoryAction::Create,
                memory_id: None,
                original_text: None,
                text: fact,
                about: input.about,
            };
            return self.suggest(change, context).await;
        };
        let memory = match self.find_memory(&replaces).await? {
            Ok(memory) => memory,
            Err(missing) => return Ok(missing),
        };
        let change = MemoryChange {
            action: MemoryAction::Update,
            memory_id: Some(memory.id.0.clone()),
            original_text: Some(memory.text.clone()),
            text: fact,
            about: input.about,
        };
        self.suggest(change, context).await
    }

    async fn forget(&self, input: Input, context: &ToolContext) -> Result<ToolResult> {
        let Some(id) = input.memory_id else {
            return Ok(fail("forget needs memory_id."));
        };
        let memory = match self.find_memory(&id).await? {
            Ok(memory) => memory,
            Err(missing) => return Ok(missing),
        };
        let change = MemoryChange {
            action: MemoryAction::Forget,
            memory_id: Some(memory.id.0.clone()),
            original_text: Some(memory.text.clone()),
            text: memory.text.clone(),
            about: None,
        };
        self.suggest(change, context).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::testing::{chat_context, open_test_data};
    use crate::tools::{CommitAtOnce, run_tool};
    use std::sync::Arc;

    #[tokio::test]
    async fn suggests_a_memory_on_a_card_and_refuses_one_already_saved() {
        let data = open_test_data();
        let tool = SuggestMemoryTool::new(data.clone());
        let (context, approval) = chat_context();
        let out = run_tool(
            &tool,
            json!({"action": "save", "text": "Leads the Q3 launch", "about": {"name": "Priya Raman", "type": "person"}}),
            &context,
            "c",
        )
        .await;
        assert_eq!(
            out.content,
            "Suggested: create \"Leads the Q3 launch\". The user decides on the card; it is not saved until they approve."
        );
        let Proposal::Memory(change) = approval.asked.lock()[0].clone() else {
            panic!("a memory proposal")
        };
        assert_eq!(change.about, Some(("Priya Raman".into(), "person".into())));

        commit_memory_change(&data.store, &change).await.unwrap();
        let graph = data.store.run_now(|conn| get_memory_graph(conn)).unwrap();
        assert_eq!(
            list_memory_lines(&graph)[0].1,
            "Priya Raman (person): Leads the Q3 launch"
        );
        let out = run_tool(
            &tool,
            json!({"action": "save", "text": "leads the q3 launch "}),
            &context,
            "c",
        )
        .await;
        assert_eq!(out.content, "This is already saved. Nothing to do.");
    }

    #[tokio::test]
    async fn forgets_by_id_and_says_when_the_id_is_wrong() {
        let data = open_test_data();
        let tool = SuggestMemoryTool::new(data.clone());
        let context = ToolContext {
            approval: Arc::new(CommitAtOnce {
                store: data.store.clone(),
                reminders: None,
            }),
            session_id: None,
        };
        run_tool(&tool, json!({"action": "save", "text": "Likes tea"}), &context, "c").await;
        let graph = data.store.run_now(|conn| get_memory_graph(conn)).unwrap();
        let id = graph.memories[0].id.0.clone();
        let out = run_tool(&tool, json!({"action": "forget", "memory_id": "nope"}), &context, "c").await;
        assert_eq!(
            out.content,
            "No memory has id nope. Copy one from the memories in your instructions."
        );
        let out = run_tool(&tool, json!({"action": "forget", "memory_id": id}), &context, "c").await;
        assert_eq!(out.content, "Done: forget \"Likes tea\".");
        assert!(
            data.store
                .run_now(|conn| get_memory_graph(conn))
                .unwrap()
                .memories
                .is_empty()
        );
    }
}
