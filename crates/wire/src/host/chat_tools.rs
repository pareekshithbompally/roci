//! From the backend's chat tools types to the wire's, and back.

use super::*;
use crate::*;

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
