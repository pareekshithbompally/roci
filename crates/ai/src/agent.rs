//! The agent: one chat turn as a Rig agent run (docs/adr/0013), with step_guard and context_fit as its per-step hook,
//! citations from its sources and extras (title, follow-ups) after it.
//!
//! This file holds what the loop takes and gives: its events (one per `ChatEvent` the api sends on), the tool-call updates
//! and progress the caller hears about, and the reply's token counts.

pub mod citations;
pub mod context_fit;
pub mod extras;
pub mod r#loop;
pub mod step_guard;

use serde::{Deserialize, Serialize};

use crate::Error;
use crate::tools::ToolResult;

/// Tokens a reply used: every model call summed, tool steps included.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct TokenUsage {
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
    pub cache_read_tokens: Option<u64>,
    pub cache_write_tokens: Option<u64>,
    pub reasoning_tokens: Option<u64>,
}

impl From<rig_core::completion::Usage> for TokenUsage {
    fn from(usage: rig_core::completion::Usage) -> Self {
        Self {
            input_tokens: usage.input_tokens,
            output_tokens: usage.output_tokens,
            total_tokens: usage.total_tokens,
            cache_read_tokens: usage.cached_input_tokens,
            cache_write_tokens: usage.cache_creation_input_tokens,
            reasoning_tokens: usage.reasoning_tokens,
        }
    }
}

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
    /// The reply is done: its whole answer, the tokens it used and what the window holds now.
    Finished {
        text: String,
        usage: TokenUsage,
        context: Option<ContextTokens>,
    },
    /// The reply failed; nothing follows.
    Failed(Error),
}

/// A tool call as it starts and finishes, for the caller's `on_tool_call`.
#[derive(Debug, Clone, PartialEq)]
pub enum ToolCallUpdate {
    Started {
        call_id: String,
        tool_name: String,
        input: serde_json::Value,
    },
    Finished {
        call_id: String,
        result: Box<ToolResult>,
    },
}

/// What happens before the reply's first word: a local runtime loading the model, then reading the prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProgressStage {
    LoadingCatalog,
    LoadingWeights,
    LoadingDraft,
    LoadingProjector,
    ReadingPrompt,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct StreamProgress {
    pub stage: ProgressStage,
    /// 0–100; none when the runtime reports the stage but no fraction.
    pub percent: Option<f64>,
    /// Seconds left reading the prompt, once enough of it has been read to tell.
    pub seconds_left: Option<f64>,
}

/// Tokens a local server has generated so far, and how fast.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct GenerationStats {
    pub tokens: u64,
    pub elapsed_ms: u64,
    pub tokens_per_second: f64,
}

/// What the caller hears besides the events: each tool call as it starts and finishes, what happens before the first word,
/// and a local server's speed. Every method defaults to nothing.
pub trait AgentCallbacks: Send + Sync {
    fn on_tool_call(&self, _update: &ToolCallUpdate) {}
    /// None once it's past (the first word arrived).
    fn on_progress(&self, _progress: Option<StreamProgress>) {}
    fn on_generation(&self, _stats: GenerationStats) {}
}

/// Callbacks that hear nothing.
pub struct NoCallbacks;

impl AgentCallbacks for NoCallbacks {}

/// Reads a provider's own stream chunks (outside the modelled stream): llama-server's prompt progress and generation
/// speed. providers::llama_server implements it.
pub trait RawChunkReader: Send + Sync {
    fn read_progress(&self, chunk: &serde_json::Value) -> Option<StreamProgress>;
    fn read_generation(&self, chunk: &serde_json::Value) -> Option<GenerationStats>;
}
