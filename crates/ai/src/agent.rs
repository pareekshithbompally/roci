//! The agent: one chat turn as a Rig agent run (docs/adr/0013), with step_guard and context_fit as its per-step hook,
//! citations from its sources and its ending (title, follow-ups) taken out as it streams.
//!
//! This file holds what the loop gives: its events (one per `ChatEvent` the api sends on) and the reply's token counts.

pub mod citations;
pub mod context_fit;
pub mod ending;
pub mod r#loop;
pub mod step_guard;

use serde::{Deserialize, Serialize};

use crate::Error;
use crate::tools::ToolResult;

/// Tokens a reply used: every model call summed, tool steps included (the providers' one usage type).
pub use crate::providers::TokenUsage;

/// What the context window holds after a reply: its last model call's prompt (the cached part) and reply, in tokens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ContextTokens {
    pub prompt: u64,
    pub cached: u64,
    pub reply: u64,
}

/// A web page the answer drew on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct WebSource {
    pub url: String,
    pub title: Option<String>,
}

/// One event of a reply, in order: what the api sends on as `ChatEvent`.
#[derive(Debug)]
pub enum AgentEvent {
    /// More of the answer.
    TextDelta(String),
    /// More of the model's thinking.
    ReasoningDelta(String),
    /// The model began a tool call: its tool is named, its arguments are still coming. `key` names it within the reply
    /// until `ToolCallPrepared`.
    ToolCallPreparing { key: String, tool_name: String },
    /// The tool call `key` is fully written; it runs next (`ToolCallStarted`), or not at all.
    ToolCallPrepared { key: String },
    /// The model sent something that shows nothing (a tool call's arguments, thinking it keeps to itself): it is still
    /// at work.
    Working,
    /// A tool call started.
    ToolCallStarted {
        call_id: String,
        tool_name: String,
        input: serde_json::Value,
    },
    /// A tool call finished, with its whole result (what the model read, and what only the app shows).
    ToolCallFinished { call_id: String, result: Box<ToolResult> },
    /// Web pages the provider's search drew on.
    SourcesFound(Vec<WebSource>),
    /// The reply is done: its whole answer, the tokens it used, what the window holds now, and how fast the model wrote
    /// (output tokens over the seconds it spent streaming, tool time left out).
    Finished {
        text: String,
        /// The chat's name and the follow-ups the reply ended with.
        ending: ending::Ending,
        usage: TokenUsage,
        context: Option<ContextTokens>,
        tokens_per_second: Option<f64>,
        /// The turn spent its tool calls: the answer came from a final call with tools off.
        call_limit_reached: bool,
        /// The answer stopped at the model's output limit, cut off.
        length_limit_reached: bool,
    },
    /// The reply failed; nothing follows.
    Failed(Error),
}
