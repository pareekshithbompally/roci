//! The Tools menu (`roci_api::ChatToolsMenu`), as the app shows it.

use super::{McpServerStatus, convert_all};

/// A built-in tool.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BuiltInTool {
    pub on: bool,
    /// The chat's model can use it now.
    pub available: bool,
    /// What runs it: the web search's provider, the image model.
    pub source: Option<String>,
    pub tokens: u64,
}

impl From<roci_api::BuiltInTool> for BuiltInTool {
    fn from(tool: roci_api::BuiltInTool) -> Self {
        Self {
            on: tool.on,
            available: tool.available,
            source: tool.source,
            tokens: tool.tokens,
        }
    }
}

/// One MCP tool's switch.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpToolSwitch {
    /// The key it is switched by (`DefaultModelsChange::SetMcpTools`).
    pub key: String,
    pub name: String,
    pub description: Option<String>,
    pub writes: bool,
    pub on: bool,
    pub tokens: u64,
}

impl From<roci_api::McpToolSwitch> for McpToolSwitch {
    fn from(tool: roci_api::McpToolSwitch) -> Self {
        Self {
            key: tool.key,
            name: tool.name,
            description: tool.description,
            writes: tool.writes,
            on: tool.on,
            tokens: tool.tokens,
        }
    }
}

/// An MCP server and its tools.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpServerTools {
    pub name: String,
    pub status: McpServerStatus,
    pub icon: Option<String>,
    pub icon_dark: Option<String>,
    pub tools: Vec<McpToolSwitch>,
}

impl From<roci_api::McpServerTools> for McpServerTools {
    fn from(server: roci_api::McpServerTools) -> Self {
        Self {
            name: server.name,
            status: server.status.into(),
            icon: server.icon,
            icon_dark: server.icon_dark,
            tools: convert_all(server.tools),
        }
    }
}

/// The Tools menu for a chat's next reply.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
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

impl From<roci_api::ChatToolsMenu> for ChatToolsMenu {
    fn from(menu: roci_api::ChatToolsMenu) -> Self {
        Self {
            model: menu.model,
            takes_tools: menu.takes_tools,
            web_search: menu.web_search.into(),
            image_generation: menu.image_generation.into(),
            audio_generation: menu.audio_generation.into(),
            result_views: menu.result_views.into(),
            artifacts: menu.artifacts.into(),
            meetings: menu.meetings.into(),
            todos: menu.todos.into(),
            memory: menu.memory.into(),
            settings: menu.settings.into(),
            skills: menu.skills.into(),
            apple_notes: menu.apple_notes.into(),
            apple_calendar: menu.apple_calendar.into(),
            servers: convert_all(menu.servers),
            ask_before_running: menu.ask_before_running,
            tools_on: menu.tools_on,
            tokens_each_message: menu.tokens_each_message,
        }
    }
}
