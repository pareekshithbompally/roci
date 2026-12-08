//! A chat's history within the model's context: estimated before each model call, and past a share of the window the
//! earlier turns' thinking and tool calls are pruned, then the oldest whole turns left out; the turn in flight is never
//! touched. One rule for every model.

use std::collections::HashSet;
use std::sync::Arc;

use rig_core::message::{AssistantContent, Message, UserContent};
use serde_json::Value;

use crate::{Error, Result};

/// Characters per token, for every estimate here.
pub const CHARS_PER_TOKEN: usize = 3;
/// The share of the window the messages may take; the rest is the reply's room.
pub const PRUNE_ABOVE: f64 = 0.7;
/// Once past `PRUNE_ABOVE`, the share a cut brings the messages down to, so the cut holds while the reply grows: the
/// history stays the same between cuts, as the prompt cache and a thinking model's blocks (bound to everything before
/// them) need.
pub const PRUNE_TO: f64 = 0.5;
/// When pruning, the tool calls of this many last messages of the earlier history stay.
pub const KEEP_TOOL_CALLS_IN_LAST: usize = 3;

/// Tokens in `text`, estimated.
pub fn estimate_tokens(text: &str) -> usize {
    text.chars().count().div_ceil(CHARS_PER_TOKEN)
}

/// A file's bytes aren't its tokens, so they count as nothing (the window's headroom covers files).
fn blank_file_bytes(value: &mut Value) {
    match value {
        Value::Object(map) => {
            let is_file = map
                .get("type")
                .and_then(Value::as_str)
                .is_some_and(|t| matches!(t, "image" | "document" | "audio" | "video"));
            for (key, inner) in map.iter_mut() {
                if is_file && key == "data" {
                    *inner = Value::String(String::new());
                } else {
                    blank_file_bytes(inner);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(blank_file_bytes),
        _ => {}
    }
}

fn estimate_message_tokens(messages: &[Arc<Message>]) -> usize {
    let mut value = serde_json::to_value(messages).unwrap_or(Value::Null);
    blank_file_bytes(&mut value);
    estimate_tokens(&value.to_string())
}

/// Tokens the messages may take: `PRUNE_ABOVE` of the window (the rest is the reply's room), less what every request
/// carries (instructions, tools); none when the window is unknown, or when that fixed part alone fills it (nothing to
/// trim then).
pub fn compute_message_room(context_tokens: Option<u64>, fixed_tokens: usize) -> Option<usize> {
    let context = context_tokens.filter(|t| *t > 0)?;
    // A token count fits f64 exactly far past any context window.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    let share = (context as f64 * PRUNE_ABOVE).floor() as i64;
    let room = share - i64::try_from(fixed_tokens).unwrap_or(i64::MAX);
    if room > 0 {
        return usize::try_from(room).ok();
    }
    tracing::warn!("Instructions and tools alone fill the context; history left as it is: {fixed_tokens}");
    None
}

/// A question the user asked: a user message with more than tool results in it.
pub fn is_question(message: &Message) -> bool {
    match message {
        Message::User { content } => content.iter().any(|c| !matches!(c, UserContent::ToolResult(_))),
        _ => false,
    }
}

/// Where the turn in flight starts: the latest question, followed by this turn's tool steps.
pub fn find_turn_start(messages: &[Arc<Message>]) -> usize {
    (1..messages.len())
        .rev()
        .find(|i| is_question(&messages[*i]))
        .unwrap_or(0)
}

/// The tool call ids a message holds, calls and results alike.
fn call_ids(message: &Message) -> Vec<String> {
    match message {
        Message::Assistant(turn) => turn.tool_calls().map(|c| c.id.to_string()).collect(),
        Message::User { content } => content
            .iter()
            .filter_map(|c| match c {
                UserContent::ToolResult(r) => Some(r.call.to_string()),
                _ => None,
            })
            .collect(),
        Message::System { .. } => Vec::new(),
    }
}

/// The history without its thinking, and without the tool calls and results before its last `KEEP_TOOL_CALLS_IN_LAST`
/// messages (those of a call kept there stay); messages left empty go.
pub fn prune_messages(history: &[Arc<Message>]) -> Vec<Arc<Message>> {
    let keep_from = history.len().saturating_sub(KEEP_TOOL_CALLS_IN_LAST);
    let kept: HashSet<String> = history[keep_from..].iter().flat_map(|m| call_ids(m)).collect();
    history
        .iter()
        .enumerate()
        .filter_map(|(index, message)| {
            let old = index < keep_from;
            match message.as_ref() {
                Message::Assistant(turn) => {
                    let content: Vec<AssistantContent> = turn
                        .content
                        .iter()
                        .filter(|c| match c {
                            AssistantContent::Reasoning(_) => false,
                            AssistantContent::ToolCall(call) => !old || kept.contains(&call.id.to_string()),
                            _ => true,
                        })
                        .cloned()
                        .collect();
                    if content.is_empty() {
                        return None;
                    }
                    if content.len() == turn.content.len() {
                        return Some(Arc::clone(message));
                    }
                    let mut pruned = turn.clone();
                    pruned.content = content;
                    Some(Arc::new(Message::Assistant(pruned)))
                }
                Message::User { content } if old => {
                    let kept_content: Vec<UserContent> = content
                        .iter()
                        .filter(|c| match c {
                            UserContent::ToolResult(r) => kept.contains(&r.call.to_string()),
                            _ => true,
                        })
                        .cloned()
                        .collect();
                    if kept_content.is_empty() {
                        return None;
                    }
                    if kept_content.len() == content.len() {
                        return Some(Arc::clone(message));
                    }
                    Some(Arc::new(Message::User { content: kept_content }))
                }
                _ => Some(Arc::clone(message)),
            }
        })
        .collect()
}

/// Where the history's kept turns start: the oldest whole turns (each starts at a question) left out until the rest fits
/// `room`; all of them if need be.
fn find_kept_start(history: &[Arc<Message>], room: usize) -> usize {
    let mut start = 0;
    while start < history.len() && estimate_message_tokens(&history[start..]) > room {
        start = (start + 1..history.len())
            .find(|i| is_question(&history[*i]))
            .unwrap_or(history.len());
    }
    if start > 0 {
        tracing::info!("Left out the oldest messages: {start}");
    }
    start
}

/// A call's messages cut to fit, and where the earlier turns' kept part starts, so the next call of the reply can make
/// the same cut.
#[derive(Debug, Clone, PartialEq)]
pub struct Fitted {
    pub messages: Vec<Arc<Message>>,
    pub kept_from: usize,
}

/// The call's messages within `room`: none (as they are) while they fit and nothing was cut yet; else the earlier turns
/// pruned, then cut to whole turns: at `held` (the reply's earlier cut) while that still fits, so the history stays the
/// same, else afresh down to `PRUNE_TO` of the window. The turn in flight (its question, thinking and tool results) stays
/// whole; when it alone doesn't fit, the reply says so.
pub fn fit_messages(messages: &[Arc<Message>], room: Option<usize>, held: Option<usize>) -> Result<Option<Fitted>> {
    let Some(room) = room else { return Ok(None) };
    if held.is_none() && estimate_message_tokens(messages) <= room {
        return Ok(None);
    }
    let start = find_turn_start(messages);
    let turn = &messages[start..];
    let turn_tokens = estimate_message_tokens(turn);
    let Some(history_room) = room.checked_sub(turn_tokens) else {
        return Err(Error::ContextTooLong(format!(
            "The latest message and its tool results take about {turn_tokens} tokens; the model has room for {room}"
        )));
    };
    let pruned = prune_messages(&messages[..start]);
    let kept_from = match held {
        Some(kept) if kept <= pruned.len() && estimate_message_tokens(&pruned[kept..]) <= history_room => kept,
        _ => {
            // The room `PRUNE_TO` leaves, scaled from `room` (which is `PRUNE_ABOVE` of the window less the fixed part).
            #[allow(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss
            )]
            let target = (room as f64 * PRUNE_TO / PRUNE_ABOVE).floor() as usize;
            tracing::info!(
                "Pruning earlier turns; room for them in tokens: {}",
                target.saturating_sub(turn_tokens)
            );
            find_kept_start(&pruned, target.saturating_sub(turn_tokens))
        }
    };
    let mut fitted = pruned[kept_from..].to_vec();
    fitted.extend(turn.iter().cloned());
    Ok(Some(Fitted {
        messages: fitted,
        kept_from,
    }))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use rig_core::message::{AssistantMessage, CallId, ToolName};
    use serde_json::json;

    pub(crate) fn user(text: &str) -> Arc<Message> {
        Arc::new(Message::user(text))
    }
    fn thought(text: &str, answer: &str) -> Arc<Message> {
        let mut content = vec![AssistantContent::reasoning(text)];
        if !answer.is_empty() {
            content.push(AssistantContent::text(answer));
        }
        Arc::new(Message::Assistant(AssistantMessage::new(content)))
    }
    pub(crate) fn call(id: &str) -> Arc<Message> {
        let name = ToolName::new("find").unwrap();
        Arc::new(Message::Assistant(AssistantMessage::new(vec![
            AssistantContent::tool_call(id, name, json!({"q": id})),
        ])))
    }
    pub(crate) fn result(id: &str, text: &str) -> Arc<Message> {
        Arc::new(Message::tool_result(
            CallId::from_wire(id),
            ToolName::new("find").unwrap(),
            text,
        ))
    }
    fn answer(text: &str) -> Arc<Message> {
        Arc::new(Message::assistant(text))
    }
    fn big(n: usize) -> String {
        "x".repeat(n)
    }
    fn text_of(messages: &[Arc<Message>]) -> String {
        serde_json::to_string(messages).unwrap()
    }

    /// An old turn heavy with a tool result and thinking, then the latest question.
    fn conversation() -> Vec<Arc<Message>> {
        vec![
            user("first"),
            call("c1"),
            result("c1", &big(3_000)),
            thought(&big(1_000), "old answer"),
            user("second"),
            answer("second answer"),
            user("latest"),
        ]
    }

    #[test]
    fn room_is_the_share_of_the_window_less_what_every_request_carries() {
        assert_eq!(compute_message_room(Some(10_000), 1_000), Some(6_000));
        assert_eq!(compute_message_room(None, 1_000), None);
        assert_eq!(compute_message_room(Some(4_096), 4_000), None);
    }

    #[test]
    fn leaves_a_conversation_that_fits_as_it_is() {
        assert_eq!(fit_messages(&conversation(), Some(100_000), None).unwrap(), None);
        assert_eq!(fit_messages(&conversation(), None, None).unwrap(), None);
    }

    #[test]
    fn past_the_room_prunes_old_tool_calls_and_thinking_first_keeping_every_turn() {
        let fitted = fit_messages(&conversation(), Some(700), None)
            .unwrap()
            .unwrap()
            .messages;
        assert_eq!(fitted.last(), Some(&user("latest")));
        assert_eq!(fitted.first(), Some(&user("first")));
        let text = text_of(&fitted);
        assert!(!text.contains("tool_call") && !text.contains("toolcall"), "{text}");
        assert!(!text.contains("reasoning"), "{text}");
        assert!(text.contains("old answer"));
    }

    #[test]
    fn keeps_the_tool_calls_of_the_last_messages_whole() {
        let messages = vec![
            user("first"),
            answer(&big(3_000)),
            user("latest"),
            call("c2"),
            result("c2", "found it"),
        ];
        let fitted = fit_messages(&messages, Some(200), None).unwrap().unwrap().messages;
        assert_eq!(fitted, vec![user("latest"), call("c2"), result("c2", "found it")]);
    }

    #[test]
    fn never_prunes_the_turn_in_flight() {
        let turn = vec![
            user("latest"),
            thought("plan", ""),
            call("c1"),
            result("c1", "one"),
            call("c2"),
            result("c2", "two"),
            call("c3"),
            result("c3", "three"),
        ];
        let mut messages = vec![user(&big(3_000)), answer("a1")];
        messages.extend(turn.iter().cloned());
        let fitted = fit_messages(&messages, Some(600), None).unwrap().unwrap().messages;
        assert_eq!(fitted, turn);
    }

    #[test]
    fn when_pruning_is_not_enough_leaves_out_the_oldest_whole_turns() {
        let messages = vec![
            user(&big(3_000)),
            answer("a1"),
            user("second"),
            answer("a2"),
            user("latest"),
        ];
        assert_eq!(
            fit_messages(&messages, Some(100), None).unwrap().unwrap().messages,
            vec![user("second"), answer("a2"), user("latest")]
        );
    }

    /// A cut goes to `PRUNE_TO` and holds while the reply's turn grows, so each call's history extends the one before;
    /// only when the held cut no longer fits does it cut again.
    #[test]
    fn a_cut_holds_while_the_reply_grows() {
        let mut messages = Vec::new();
        for i in 0..8 {
            messages.push(user(&format!("question {i} {}", big(600))));
            messages.push(answer(&format!("answer {i} {}", big(600))));
        }
        messages.push(user("latest"));
        let room = 2_000;
        let first = fit_messages(&messages, Some(room), None).unwrap().unwrap();
        // Brought down to about PRUNE_TO of the window, well under the limit.
        assert!(estimate_message_tokens(&first.messages) < room * 6 / 7);

        messages.push(call("c1"));
        messages.push(result("c1", &big(300)));
        let second = fit_messages(&messages, Some(room), Some(first.kept_from))
            .unwrap()
            .unwrap();
        assert_eq!(second.kept_from, first.kept_from);
        assert_eq!(second.messages[..first.messages.len()], first.messages[..]);

        messages.push(call("c2"));
        messages.push(result("c2", &big(3_000)));
        let third = fit_messages(&messages, Some(room), Some(second.kept_from))
            .unwrap()
            .unwrap();
        assert!(third.kept_from > second.kept_from, "past the limit it cuts again");
    }

    #[test]
    fn says_plainly_when_the_latest_question_alone_does_not_fit() {
        let messages = vec![user("first"), answer("a1"), user(&big(3_000))];
        let error = fit_messages(&messages, Some(100), None).unwrap_err();
        assert_eq!(error.code(), "context_too_long");
    }

    #[test]
    fn counts_an_attached_file_by_what_it_says_not_its_bytes() {
        let file = Arc::new(Message::User {
            content: vec![
                UserContent::text("see this"),
                UserContent::image_base64(big(100_000), None, None),
            ],
        });
        assert_eq!(fit_messages(&[file], Some(1_000), None).unwrap(), None);
    }
}
