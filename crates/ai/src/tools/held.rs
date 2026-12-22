//! A tool whose calls wait for the user: a routine's run keeps each one as a card, and approving it makes exactly that call.

use std::sync::Arc;
use std::time::Duration;

use futures::future::BoxFuture;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{AgentTool, Proposal, ToolContext, ToolResult, submit_proposal};
use crate::Result;

/// A call not made yet: where it goes and every value it would send.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct HeldCall {
    /// The connected app; None for a tool of this Mac's own (Apple Notes).
    pub server: Option<String>,
    pub tool: String,
    pub arguments: Value,
    /// What it returned, once made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
}

/// The call in one line, and what it returned, as the model reads it.
pub(super) fn describe_held_call(call: &HeldCall) -> String {
    let name = match &call.server {
        Some(server) => format!("{server}: {}", call.tool),
        None => call.tool.clone(),
    };
    let made = call.result.as_ref().map(|text| format!("\nIt returned: {text}"));
    format!("call {name} with {}{}", call.arguments, made.unwrap_or_default())
}

/// `tool`, with the calls `holds` picks kept for the user.
pub struct HeldTool {
    tool: Arc<dyn AgentTool>,
    server: Option<String>,
    /// Its name on its server, which the model may know by another.
    name: String,
    holds: fn(&Value) -> bool,
}

impl HeldTool {
    pub fn new(tool: Arc<dyn AgentTool>, server: Option<String>, name: String, holds: fn(&Value) -> bool) -> Self {
        Self {
            tool,
            server,
            name,
            holds,
        }
    }
}

impl AgentTool for HeldTool {
    fn name(&self) -> &str {
        self.tool.name()
    }

    fn description(&self) -> String {
        format!(
            "{} In this run a call that changes something isn't made: it waits for the user's approval, and returns nothing else.",
            self.tool.description()
        )
    }

    fn parameters(&self) -> Value {
        self.tool.parameters()
    }

    fn execute<'a>(&'a self, args: Value, context: &'a ToolContext) -> BoxFuture<'a, Result<ToolResult>> {
        if !(self.holds)(&args) {
            return self.tool.execute(args, context);
        }
        let call = HeldCall {
            server: self.server.clone(),
            tool: self.name.clone(),
            arguments: args,
            result: None,
        };
        Box::pin(submit_proposal(Proposal::Call(call), context))
    }

    fn timeout(&self) -> Option<Duration> {
        self.tool.timeout()
    }

    fn max_result_chars(&self) -> Option<usize> {
        self.tool.max_result_chars()
    }

    fn source(&self) -> Option<&str> {
        self.tool.source()
    }

    fn writes(&self) -> bool {
        self.tool.writes()
    }

    fn deferred(&self) -> bool {
        self.tool.deferred()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Approval, Decision, ToolResultMeta, ok};
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[derive(Default)]
    struct Counted(AtomicU32);

    impl AgentTool for Counted {
        fn name(&self) -> &str {
            "send"
        }
        fn description(&self) -> String {
            String::new()
        }
        fn parameters(&self) -> Value {
            Value::Null
        }
        fn execute<'a>(&'a self, _: Value, _: &'a ToolContext) -> BoxFuture<'a, Result<ToolResult>> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Box::pin(async { Ok(ok("sent", ToolResultMeta::default())) })
        }
    }

    struct Later;

    impl Approval for Later {
        fn ask<'a>(&'a self, _: &'a Proposal) -> BoxFuture<'a, Result<Decision>> {
            Box::pin(async { Ok(Decision::Proposed) })
        }
    }

    // T1: a tool set to Ask Me is called before the user said yes, or its card doesn't hold what it would send.
    #[tokio::test]
    async fn a_held_call_is_kept_and_never_made() {
        let tool = Arc::new(Counted::default());
        let held = HeldTool::new(tool.clone(), Some("Mail".into()), "send".into(), |args| {
            args["to"].is_string()
        });
        let context = ToolContext {
            approval: Arc::new(Later),
            session_id: None,
            context_tokens: None,
        };
        let args = serde_json::json!({ "to": "ana@example.com" });
        let result = held.execute(args.clone(), &context).await.unwrap();
        assert_eq!(tool.0.load(Ordering::Relaxed), 0);
        let write = result.meta.proposed.unwrap();
        assert!(matches!(&write.proposal, Proposal::Call(call) if call.arguments == args));
        assert_eq!(write.decision, Decision::Proposed);
        held.execute(serde_json::json!({ "find": "x" }), &context)
            .await
            .unwrap();
        assert_eq!(tool.0.load(Ordering::Relaxed), 1);
    }
}
