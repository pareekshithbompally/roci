//! When the agent loop must stop calling tools and answer: once the turn's tool calls reach the limit, or the model repeats
//! one. On that model call tools are off (`tool_choice: none`) and the "answer now" note goes last, as a user message after
//! the tool results, so the cached prompt prefix is kept.

use std::collections::BTreeMap;
use std::sync::Arc;

use rig_agent::run::RequestPatch;
use rig_core::completion::CompletionRequest;
use rig_core::message::{Message, ToolChoice};
use serde_json::Value;

// ── PROMPT TEXT → moves to ai::prompts at merge ──
// From src/core/ai/prompts/chat.prompt.ts (FINAL_ANSWER_PROMPT), byte-identical.

/// Sent as the last message when the agent loop must stop calling tools and answer.
pub const FINAL_ANSWER_PROMPT: &str = "Stop looking things up: answer now from the tool results above. If they don't cover part of the question, say what is missing.";

// ── end PROMPT TEXT ──

/// The default for Settings › MCP › Max tool calls per turn, which is what chat enforces.
pub const DEFAULT_MAX_TOOL_CALLS: usize = 10;

/// Why the next model call must answer without tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FinalStepReason {
    CallLimit,
    RepeatedCall,
}

/// The tool calls one model call of the turn made: each tool's name and input.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StepCalls {
    pub tool_calls: Vec<(String, Value)>,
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

fn call_key((name, input): &(String, Value)) -> String {
    format!("{name}:{}", sort_keys(input))
}

/// Same tool with the same input twice: a repeat returns nothing new.
fn has_repeated_call(steps: &[StepCalls]) -> bool {
    let keys: Vec<String> = steps.iter().flat_map(|s| s.tool_calls.iter().map(call_key)).collect();
    let unique: std::collections::HashSet<&String> = keys.iter().collect();
    unique.len() < keys.len()
}

/// Why the next call must answer without tools, given the steps already run; none while tools stay on. Calls a model makes
/// at once in one step all run, so a turn can pass the limit by that step's extra calls.
pub fn find_final_step_reason(steps: &[StepCalls], max_tool_calls: usize) -> Option<FinalStepReason> {
    let calls: usize = steps.iter().map(|s| s.tool_calls.len()).sum();
    if calls >= max_tool_calls {
        return Some(FinalStepReason::CallLimit);
    }
    has_repeated_call(steps).then_some(FinalStepReason::RepeatedCall)
}

/// The steps of this run so far: each model reply after the run's input history (`run_start` messages long), with the
/// calls it made.
pub fn list_run_steps(history: &[Arc<Message>], run_start: usize) -> Vec<StepCalls> {
    history
        .iter()
        .skip(run_start)
        .filter_map(|message| match message.as_ref() {
            Message::Assistant(turn) => Some(StepCalls {
                tool_calls: turn
                    .tool_calls()
                    .map(|c| (c.function.name.as_str().to_owned(), c.function.arguments_value()))
                    .collect(),
            }),
            _ => None,
        })
        .collect()
}

/// The model call's patch when it must answer: tools off, over `history` (the call's history, fitted). The note itself
/// goes after the prompt: [`append_final_answer`].
pub fn guard_step(
    steps: &[StepCalls],
    max_tool_calls: usize,
    history: Vec<Arc<Message>>,
) -> Option<(FinalStepReason, RequestPatch)> {
    let reason = find_final_step_reason(steps, max_tool_calls)?;
    tracing::info!("Final step, tools off: {reason:?}");
    Some((
        reason,
        RequestPatch::new().tool_choice(ToolChoice::None).history(history),
    ))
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

    const MAX: usize = 10;

    fn call(name: &str, input: Value) -> (String, Value) {
        (name.to_owned(), input)
    }
    fn step(calls: Vec<(String, Value)>) -> StepCalls {
        StepCalls { tool_calls: calls }
    }

    #[test]
    fn keeps_tools_on_before_any_step_and_for_distinct_calls() {
        assert_eq!(find_final_step_reason(&[], MAX), None);
        let steps = [
            step(vec![call("search", json!({"q": "a"}))]),
            step(vec![call("search", json!({"q": "b"}))]),
        ];
        assert_eq!(find_final_step_reason(&steps, MAX), None);
    }

    #[test]
    fn keeps_tools_on_for_the_same_input_to_different_tools() {
        let steps = [
            step(vec![call("search", json!({"q": "a"}))]),
            step(vec![call("fetch", json!({"q": "a"}))]),
        ];
        assert_eq!(find_final_step_reason(&steps, MAX), None);
    }

    #[test]
    fn stops_on_the_first_repeated_call_across_steps() {
        let steps = [
            step(vec![call("search", json!({"q": "a"}))]),
            step(vec![call("search", json!({"q": "a"}))]),
        ];
        assert_eq!(find_final_step_reason(&steps, MAX), Some(FinalStepReason::RepeatedCall));
    }

    #[test]
    fn stops_on_a_repeat_within_one_step_and_ignores_key_order() {
        let steps = [step(vec![
            call("search", json!({"q": "a", "n": 5})),
            call("search", json!({"n": 5, "q": "a"})),
        ])];
        assert_eq!(find_final_step_reason(&steps, MAX), Some(FinalStepReason::RepeatedCall));
    }

    #[test]
    fn compares_nested_input_in_full() {
        let same = [
            step(vec![call("search", json!({"f": {"x": 1, "y": 2}}))]),
            step(vec![call("search", json!({"f": {"y": 2, "x": 1}}))]),
        ];
        assert_eq!(find_final_step_reason(&same, MAX), Some(FinalStepReason::RepeatedCall));
        let different = [
            step(vec![call("search", json!({"f": {"x": 1}}))]),
            step(vec![call("search", json!({"f": {"x": 2}}))]),
        ];
        assert_eq!(find_final_step_reason(&different, MAX), None);
    }

    #[test]
    fn turns_tools_off_once_the_turn_has_made_the_maximum_tool_calls() {
        let steps: Vec<StepCalls> = (0..MAX)
            .map(|i| step(vec![call("search", json!({"q": i.to_string()}))]))
            .collect();
        assert_eq!(find_final_step_reason(&steps[..MAX - 1], MAX), None);
        assert_eq!(find_final_step_reason(&steps, MAX), Some(FinalStepReason::CallLimit));
    }

    #[test]
    fn counts_every_call_in_a_step_not_the_steps() {
        let wide = step((0..MAX).map(|i| call("search", json!({"q": i.to_string()}))).collect());
        assert_eq!(find_final_step_reason(&[wide], MAX), Some(FinalStepReason::CallLimit));
    }

    #[test]
    fn changes_nothing_while_tools_stay_on() {
        assert!(guard_step(&[], MAX, vec![Arc::new(Message::user("question"))]).is_none());
    }

    #[test]
    fn turns_tools_off_and_keeps_the_history_it_is_given() {
        let steps = [
            step(vec![call("search", json!({"q": "a"}))]),
            step(vec![call("search", json!({"q": "a"}))]),
        ];
        let history = vec![Arc::new(Message::user("question"))];
        let (reason, patch) = guard_step(&steps, MAX, history.clone()).unwrap();
        assert_eq!(reason, FinalStepReason::RepeatedCall);
        assert_eq!(
            patch,
            RequestPatch::new().tool_choice(ToolChoice::None).history(history)
        );
    }

    #[test]
    fn the_final_answer_note_goes_last_as_a_user_message() {
        let request = CompletionRequest::new(Message::user("tool results"));
        let request = append_final_answer(&request);
        assert_eq!(
            request.chat_history.last().map(|m| m.as_ref()),
            Some(&Message::user(FINAL_ANSWER_PROMPT))
        );
    }
}
