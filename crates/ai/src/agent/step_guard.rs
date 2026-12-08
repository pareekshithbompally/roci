//! A turn's tool-call budget (docs/plans/agent-flow.md, M3). Each call is checked as it is dispatched: it runs, or it is
//! refused as a repeat of an earlier call (its result is already in the history) or as past the limit, so calls made at
//! once in one step can't pass the limit. Each model call carries how many calls are used; once the limit is spent the
//! next model call has tools off (`tool_choice: none`) and the "answer now" note goes last, after the tool results, so
//! the cached prompt prefix is kept.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use rig_agent::run::RequestPatch;
use rig_core::completion::CompletionRequest;
use rig_core::message::{Message, ToolChoice};
use serde_json::Value;

pub use crate::prompts::chat::FINAL_ANSWER_PROMPT;
use crate::prompts::chat::make_budget_note;

/// The default for Settings › MCP › Max tool calls per turn, which is what chat enforces.
pub const DEFAULT_MAX_TOOL_CALLS: usize = 10;

/// What happens to one tool call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallVerdict {
    /// It runs, and counts against the budget.
    Run,
    /// The same tool with the same input already ran this turn: refused, not counted.
    Repeated,
    /// The budget is spent: refused.
    OverLimit,
}

/// One turn's tool calls against its limit.
#[derive(Debug)]
pub struct CallBudget {
    max: usize,
    used: usize,
    seen: HashSet<String>,
}

/// The value with every object's keys sorted, so `{a,b}` and `{b,a}` give the same text.
fn sort_keys(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let sorted: BTreeMap<&String, Value> = map.iter().map(|(k, v)| (k, sort_keys(v))).collect();
            Value::Object(sorted.into_iter().map(|(k, v)| (k.clone(), v)).collect())
        }
        Value::Array(items) => Value::Array(items.iter().map(sort_keys).collect()),
        other => other.clone(),
    }
}

impl CallBudget {
    pub fn new(max: usize) -> Self {
        Self {
            max,
            used: 0,
            seen: HashSet::new(),
        }
    }

    /// Checks one call as it is dispatched, and counts it when it runs.
    pub fn check_call(&mut self, name: &str, input: &Value) -> CallVerdict {
        let key = format!("{name}:{}", sort_keys(input));
        if self.seen.contains(&key) {
            return CallVerdict::Repeated;
        }
        if self.used >= self.max {
            return CallVerdict::OverLimit;
        }
        self.used += 1;
        self.seen.insert(key);
        CallVerdict::Run
    }

    /// Whether the next model call must answer without tools.
    pub fn is_spent(&self) -> bool {
        self.used >= self.max
    }

    /// The request with "N of M tool calls used" as its last message, once a call has run and while tools are on.
    pub fn append_note(&self, request: &CompletionRequest) -> CompletionRequest {
        let mut request = request.clone();
        if self.used > 0 && !self.is_spent() {
            request
                .chat_history
                .push(Arc::new(Message::user(make_budget_note(self.used, self.max))));
        }
        request
    }
}

/// The model call's patch when it must answer: tools off, over `history` (the call's history, fitted). The note itself
/// goes after the prompt: [`append_final_answer`]. The tools stay advertised: with none, Rig rewrites the history's tool
/// calls as text, which every provider would then read flattened.
pub fn make_final_step(history: Vec<Arc<Message>>) -> RequestPatch {
    tracing::info!("Final step, tools off: call limit");
    RequestPatch::new().tool_choice(ToolChoice::None).history(history)
}

/// The request with the "answer now" note as its last message, after the tool results it follows.
pub fn append_final_answer(request: &CompletionRequest) -> CompletionRequest {
    let mut request = request.clone();
    request.chat_history.push(Arc::new(Message::user(FINAL_ANSWER_PROMPT)));
    request
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // T1 Each call runs, is refused as a repeat (key order and nesting ignored, never counted), or is refused past the
    // limit; the budget is spent exactly at the limit.
    #[test]
    fn calls_run_until_the_limit_and_repeats_never_count() {
        let mut budget = CallBudget::new(3);
        let steps = [
            ("find", json!({"q": "a", "n": 5}), CallVerdict::Run),
            ("find", json!({"n": 5, "q": "a"}), CallVerdict::Repeated),
            ("read", json!({"q": "a", "n": 5}), CallVerdict::Run),
            ("find", json!({"f": {"x": 1, "y": 2}}), CallVerdict::Run),
            ("find", json!({"f": {"y": 2, "x": 1}}), CallVerdict::Repeated),
            ("find", json!({"q": "b"}), CallVerdict::OverLimit),
        ];
        for (i, (name, input, verdict)) in steps.iter().enumerate() {
            assert_eq!(budget.check_call(name, input), *verdict, "call {i}");
            assert_eq!(budget.is_spent(), i >= 3, "spent after call {i}");
        }
    }

    // T2 The budget note shows once a call ran and while tools are on; the final note goes last.
    #[test]
    fn notes_go_last_as_user_messages() {
        let request = CompletionRequest::new(Message::user("tool results"));
        let mut budget = CallBudget::new(2);
        assert_eq!(budget.append_note(&request), request);
        budget.check_call("find", &json!({"q": "a"}));
        assert_eq!(
            budget.append_note(&request).chat_history.last().map(|m| m.as_ref()),
            Some(&Message::user(make_budget_note(1, 2)))
        );
        budget.check_call("find", &json!({"q": "b"}));
        assert_eq!(budget.append_note(&request), request);
        assert_eq!(
            append_final_answer(&request).chat_history.last().map(|m| m.as_ref()),
            Some(&Message::user(FINAL_ANSWER_PROMPT))
        );
    }
}
