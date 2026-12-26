//! The Tools menu (`roci_api::ChatToolsMenu`), as the app shows it.

use serde::{Deserialize, Serialize};

use crate::McpServerStatus;

/// A built-in tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct BuiltInTool {
    pub on: bool,
    /// The chat's model can use it now.
    pub available: bool,
    /// What runs it: the web search's provider, the image model.
    pub source: Option<String>,
    pub tokens: u64,
}

/// One MCP tool's switch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct McpToolSwitch {
    /// The key it is switched by (`DefaultModelsChange::SetMcpTools`).
    pub key: String,
    pub name: String,
    pub description: Option<String>,
    pub writes: bool,
    pub on: bool,
    pub tokens: u64,
}

/// An MCP server and its tools.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct McpServerTools {
    pub name: String,
    pub status: McpServerStatus,
    pub icon: Option<String>,
    pub icon_dark: Option<String>,
    pub tools: Vec<McpToolSwitch>,
}

/// The Tools menu for a chat's next reply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ChatToolsMenu {
    /// The model the reply runs on; none when no model is set up.
    pub model: Option<String>,
    pub takes_tools: bool,
    pub web_search: BuiltInTool,
    pub image_generation: BuiltInTool,
    pub audio_generation: BuiltInTool,
    pub result_views: BuiltInTool,
    pub artifacts: BuiltInTool,
    pub meetings: BuiltInTool,
    pub todos: BuiltInTool,
    pub memory: BuiltInTool,
    pub settings: BuiltInTool,
    pub skills: BuiltInTool,
    pub apple_notes: BuiltInTool,
    pub apple_calendar: BuiltInTool,
    pub servers: Vec<McpServerTools>,
    pub ask_before_running: bool,
    pub tools_on: u32,
    pub tokens_each_message: u64,
}
