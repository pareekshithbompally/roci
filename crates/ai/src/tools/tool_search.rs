//! tool_search: the deferred tools (docs/adr/0014) are not sent to the model until it finds them here. It searches their
//! names and descriptions and returns the matches' names and schemas; from the next turn on the agent sends them.

use std::collections::BTreeSet;
use std::sync::Arc;

use futures::future::BoxFuture;
use parking_lot::Mutex;
use serde_json::{Value, json};

use super::{AgentTool, Args, ToolContext, ToolRegistry, ToolResult, ToolResultMeta, ok};
use crate::Result;

pub const TOOL_SEARCH_TOOL: &str = "tool_search";

/// Most tools one search reveals.
const MAX_MATCHES: usize = 5;

const DESCRIPTION: &str = "Find the tools that load only when needed (the app's own and the user's connected apps') by what they do. Give words for the task; the tools found can be called from your next step and stay loaded for the rest of the chat.";

/// One deferred tool as the model is shown it once found.
#[derive(Debug, Clone, PartialEq)]
struct Entry {
    name: String,
    description: String,
    parameters: Value,
}

#[derive(Debug, Default)]
struct State {
    entries: Vec<Entry>,
    revealed: BTreeSet<String>,
}

/// The run's deferred tools and which of them `tool_search` has revealed so far. Cheap to clone; clones share the state.
#[derive(Debug, Clone, Default)]
pub struct DeferredTools {
    state: Arc<Mutex<State>>,
}

impl DeferredTools {
    /// The deferred tools of `registry`, none revealed yet.
    pub fn from_registry(registry: &ToolRegistry) -> Self {
        let entries = registry
            .list_tools()
            .iter()
            .filter(|t| t.deferred())
            .map(|t| Entry {
                name: t.name().to_owned(),
                description: t.description(),
                parameters: t.parameters(),
            })
            .collect();
        Self {
            state: Arc::new(Mutex::new(State {
                entries,
                revealed: BTreeSet::new(),
            })),
        }
    }

    /// Whether any tool waits to be found (only then is `tool_search` sent).
    pub fn is_empty(&self) -> bool {
        self.state.lock().entries.is_empty()
    }

    /// The deferred tools found so far, by name.
    pub fn list_revealed(&self) -> Vec<String> {
        self.state.lock().revealed.iter().cloned().collect()
    }

    /// Marks these tools found.
    pub fn reveal_tools(&self, names: &[String]) {
        let mut state = self.state.lock();
        let known: Vec<String> = names
            .iter()
            .filter(|n| state.entries.iter().any(|e| e.name == **n))
            .cloned()
            .collect();
        state.revealed.extend(known);
    }

    /// The tools whose name or description has the most of the query's words, best first.
    fn search_tools(&self, query: &str) -> Vec<Entry> {
        let lowered = query.to_lowercase();
        let words: Vec<&str> = lowered.split_whitespace().collect();
        let state = self.state.lock();
        let mut scored: Vec<(usize, &Entry)> = state
            .entries
            .iter()
            .filter_map(|e| {
                let haystack = format!("{} {} {}", e.name, e.name.replace('_', " "), e.description).to_lowercase();
                let score = words.iter().filter(|w| haystack.contains(*w)).count();
                (score > 0).then_some((score, e))
            })
            .collect();
        scored.sort_by_key(|s| std::cmp::Reverse(s.0));
        scored.into_iter().take(MAX_MATCHES).map(|(_, e)| e.clone()).collect()
    }
}

pub struct ToolSearchTool {
    deferred: DeferredTools,
}

impl ToolSearchTool {
    pub fn new(deferred: DeferredTools) -> Self {
        Self { deferred }
    }
}

impl AgentTool for ToolSearchTool {
    fn name(&self) -> &str {
        TOOL_SEARCH_TOOL
    }

    fn description(&self) -> String {
        DESCRIPTION.into()
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "query": { "type": "string", "minLength": 1, "description": "Words for what the tool should do, e.g. \"draw an image\" or \"change settings\"." }
            },
            "required": ["query"]
        })
    }

    fn execute<'a>(&'a self, args: Value, _context: &'a ToolContext) -> BoxFuture<'a, Result<ToolResult>> {
        Box::pin(async move {
            let mut args = Args::new(args);
            let query = args.read_text("query", true);
            if let Some(bad) = args.finish_args(TOOL_SEARCH_TOOL) {
                return Ok(bad);
            }
            let found = self.deferred.search_tools(&query.unwrap_or_default());
            if found.is_empty() {
                return Ok(ok("No tools match. Try other words.", ToolResultMeta::default()));
            }
            let names: Vec<String> = found.iter().map(|e| e.name.clone()).collect();
            self.deferred.reveal_tools(&names);
            let tools: Vec<Value> = found
                .iter()
                .map(|e| json!({ "name": e.name, "description": e.description, "parameters": e.parameters }))
                .collect();
            Ok(ok(
                json!({ "tools": tools }).to_string(),
                ToolResultMeta {
                    result_count: Some(found.len()),
                    revealed_tools: names,
                    ..ToolResultMeta::default()
                },
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::run_tool;
    use crate::tools::testing::{AppTool, chat_context, open_test_data};

    #[tokio::test]
    async fn finds_deferred_tools_by_their_words_and_reveals_them() {
        let data = open_test_data();
        let mut registry = crate::tools::build_builtin_registry(&data).unwrap();
        registry.register_tool(Arc::new(AppTool)).unwrap();
        let deferred = DeferredTools::from_registry(&registry);
        assert!(!deferred.is_empty());
        let tool = ToolSearchTool::new(deferred.clone());
        let out = run_tool(&tool, json!({"query": "linear issue"}), &chat_context().0, "c").await;
        assert_eq!(out.meta.revealed_tools, vec![AppTool::NAME]);
        assert!(out.content.contains(&format!("\"name\":\"{}\"", AppTool::NAME)));
        assert_eq!(deferred.list_revealed(), vec![AppTool::NAME]);
        let out = run_tool(&tool, json!({"query": "zebra"}), &chat_context().0, "c").await;
        assert_eq!(out.content, "No tools match. Try other words.");
        // find and read are sent whole; only deferred ones are searched.
        let out = run_tool(&tool, json!({"query": "find read"}), &chat_context().0, "c").await;
        assert!(!out.meta.revealed_tools.contains(&"find".to_owned()));
    }
}
