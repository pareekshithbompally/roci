//! roci_knowledge: find and read the user's own meetings, chats, documents, to-dos, memories, people and projects.

pub mod find;
pub mod read;

use futures::future::BoxFuture;
use serde_json::{Map, Value, json};

use self::find::KnowledgeFind;
use self::read::KnowledgeRead;
use super::{AgentTool, Args, MAX_READ_CHARS, MAX_TOOL_RESULT_CHARS, ToolContext, ToolData, ToolResult, truncate};
use crate::Result;

pub const KNOWLEDGE_TOOL: &str = "roci_knowledge";

const ACTIONS: [&str; 2] = ["find", "read"];

const DESCRIPTION: &str = "The user's own meetings, chats, documents, to-dos, memories, and the people and projects in them; not for facts about the world. find: set `in`: meetings, unless the question is about to-dos, memories, documents, a person or project, or past chats. With a query: the best matches, by meaning and keywords, each with a snippet. Without: the newest. Results carry ids; read one only when the snippets do not answer. read: one meeting, chat, document or entity in full, by the id find returned. A meeting gives its summary, notes and to-dos (its transcript only when asked for); a document its pages (the first ones when long); an entity gives its open to-dos, what the user approved about it, its relations and the meetings that discussed it, the newest of each.";

/// The one tool that looks things up in the app: its two actions keep their own arguments and limits.
pub struct KnowledgeTool {
    find: KnowledgeFind,
    read: KnowledgeRead,
}

impl KnowledgeTool {
    pub fn new(data: ToolData) -> Self {
        Self {
            find: KnowledgeFind::new(data.clone()),
            read: KnowledgeRead::new(data),
        }
    }
}

impl AgentTool for KnowledgeTool {
    fn name(&self) -> &str {
        KNOWLEDGE_TOOL
    }

    fn description(&self) -> String {
        DESCRIPTION.into()
    }

    /// A read's limit: a find is cut to its own shorter one as it returns.
    fn max_result_chars(&self) -> Option<usize> {
        Some(MAX_READ_CHARS)
    }

    fn parameters(&self) -> Value {
        let mut properties = Map::new();
        properties.insert("action".into(), json!({ "type": "string", "enum": ACTIONS }));
        properties.extend(self.find.properties());
        properties.extend(self.read.properties());
        json!({ "type": "object", "properties": properties, "required": ["action"] })
    }

    fn execute<'a>(&'a self, args: Value, _context: &'a ToolContext) -> BoxFuture<'a, Result<ToolResult>> {
        Box::pin(async move {
            let mut args = Args::new(args);
            match args.require_choice("action", &ACTIONS) {
                Some("find") => Ok(truncate(self.find.run(args).await?, Some(MAX_TOOL_RESULT_CHARS))),
                Some(_) => self.read.run(args).await,
                None => Ok(args.finish_args(KNOWLEDGE_TOOL).unwrap_or_default()),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::run_tool;
    use crate::tools::testing::{chat_context, open_test_data};
    use roci_core::meetings::TodoId;
    use roci_core::meetings::todos::{TodoUpsertInput, save_todo};

    async fn call(tool: &KnowledgeTool, args: Value) -> ToolResult {
        run_tool(tool, args, &chat_context().0, "call").await
    }

    #[tokio::test]
    async fn a_call_without_an_action_runs_nothing() {
        let tool = KnowledgeTool::new(open_test_data());
        let out = call(&tool, json!({"in": "meetings", "query": "budget"})).await;
        assert!(out.is_error, "{}", out.content);
        assert!(out.content.contains("action"), "{}", out.content);
    }

    #[tokio::test]
    async fn a_read_with_finds_arguments_asks_for_an_id() {
        let tool = KnowledgeTool::new(open_test_data());
        let out = call(&tool, json!({"action": "read", "in": "meetings", "query": "budget"})).await;
        assert!(out.is_error, "{}", out.content);
        assert!(
            out.content
                .contains("Give one of meeting_id, chat_id, document_id or entity_id"),
            "{}",
            out.content
        );
    }

    #[tokio::test]
    async fn only_a_find_needs_its_scope() {
        let tool = KnowledgeTool::new(open_test_data());
        let find = call(&tool, json!({"action": "find"})).await;
        assert!(find.is_error && find.content.contains("in"), "{}", find.content);
        let read = call(&tool, json!({"action": "read", "meeting_id": "nope"})).await;
        assert!(read.content.starts_with("No meeting has the ID"), "{}", read.content);
    }

    #[tokio::test]
    async fn a_long_find_is_cut_where_find_was_cut() {
        let data = open_test_data();
        for n in 0..50 {
            let input = TodoUpsertInput {
                id: TodoId(format!("t{n}")),
                meeting_id: None,
                text: format!("{n} {}", "Send the long quarterly report to the whole team. ".repeat(6)),
                owner: None,
                due_date: None,
                completed: Some(false),
                source: None,
                created_at: Some(i64::from(n)),
            };
            data.store.write_now(|conn| save_todo(conn, &input)).unwrap();
        }
        let tool = KnowledgeTool::new(data);
        let out = call(&tool, json!({"action": "find", "in": "todos", "limit": 50})).await;
        assert!(out.content.contains("[Result truncated"), "{}", out.content.len());
        assert!(out.content.chars().count() < MAX_READ_CHARS);
    }

    #[tokio::test]
    async fn the_schema_is_both_actions_arguments_and_requires_only_the_action() {
        let schema = KnowledgeTool::new(open_test_data()).parameters();
        assert_eq!(schema["required"], json!(["action"]));
        assert_eq!(schema["properties"]["action"]["enum"], json!(["find", "read"]));
        let fields = [
            "in",
            "query",
            "from_date",
            "to_date",
            "status",
            "document",
            "limit",
            "meeting_id",
            "chat_id",
            "entity_id",
            "document_id",
            "parts",
        ];
        for field in fields {
            assert!(schema["properties"].get(field).is_some(), "{field}");
        }
    }
}
