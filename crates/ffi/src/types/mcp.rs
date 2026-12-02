//! MCP: connected servers and their tools, the app's own server, coding-agent registrations, and tool-call approvals.

use roci_ai::mcp::{self as ai_mcp, agents, server};

use super::write_json;

/// The user's answer to one MCP tool call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum McpDecision {
    Allow,
    /// Allow, and every later call to this server's tools.
    AllowAlways,
    Deny,
}

impl From<McpDecision> for ai_mcp::McpDecision {
    fn from(decision: McpDecision) -> Self {
        match decision {
            McpDecision::Allow => Self::Allow,
            McpDecision::AllowAlways => Self::AllowAlways,
            McpDecision::Deny => Self::Deny,
        }
    }
}

/// One MCP tool call waiting for the user's answer.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpApprovalRequest {
    pub call_id: String,
    pub tool_name: String,
    pub server_name: String,
    /// The arguments as pretty JSON, cut to the prompt's length.
    pub args_preview: String,
}

impl From<ai_mcp::McpApprovalRequest> for McpApprovalRequest {
    fn from(request: ai_mcp::McpApprovalRequest) -> Self {
        Self {
            call_id: request.call_id,
            tool_name: request.tool_name,
            server_name: request.server_name,
            args_preview: request.args_preview,
        }
    }
}

/// What a connected server reports about itself.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpServerInfo {
    pub name: String,
    pub title: Option<String>,
    pub version: Option<String>,
    /// Its icon for light backgrounds or any theme (URL or `data:` URI).
    pub icon: Option<String>,
    /// Its icon for dark backgrounds.
    pub icon_dark: Option<String>,
    pub website_url: Option<String>,
}

impl From<ai_mcp::McpServerInfo> for McpServerInfo {
    fn from(info: ai_mcp::McpServerInfo) -> Self {
        Self {
            name: info.name,
            title: info.title,
            version: info.version,
            icon: info.icon,
            icon_dark: info.icon_dark,
            website_url: info.website_url,
        }
    }
}

/// One tool offered by a connected server; `input_schema` is JSON text.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpToolInfo {
    pub name: String,
    pub description: Option<String>,
    pub input_schema: String,
    pub server: String,
    /// The server marked this tool as destructive.
    pub destructive: bool,
    /// Only the tool's screen may call it, never the model; such a tool is never offered.
    pub app_only: bool,
}

impl From<ai_mcp::McpToolInfo> for McpToolInfo {
    fn from(tool: ai_mcp::McpToolInfo) -> Self {
        Self {
            name: tool.name,
            description: tool.description,
            input_schema: write_json(&tool.input_schema),
            server: tool.server,
            destructive: tool.destructive,
            app_only: tool.app_only,
        }
    }
}

/// The app's own MCP server.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct HostStatus {
    pub listening: bool,
    pub clients: u64,
    pub agents: Vec<ConnectedAgent>,
    /// Why the socket isn't listening, when it isn't.
    pub error: Option<String>,
}

impl From<server::HostStatus> for HostStatus {
    fn from(status: server::HostStatus) -> Self {
        Self {
            listening: status.listening,
            clients: u64::try_from(status.clients).unwrap_or(u64::MAX),
            agents: status.agents.into_iter().map(Into::into).collect(),
            error: status.error,
        }
    }
}

/// A connected agent as it announced itself.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ConnectedAgent {
    pub name: String,
    pub title: String,
}

impl From<server::ConnectedAgent> for ConnectedAgent {
    fn from(agent: server::ConnectedAgent) -> Self {
        Self {
            name: agent.name,
            title: agent.title,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum AgentId {
    ClaudeCode,
    Codex,
    Opencode,
}

impl From<AgentId> for agents::AgentId {
    fn from(id: AgentId) -> Self {
        match id {
            AgentId::ClaudeCode => Self::ClaudeCode,
            AgentId::Codex => Self::Codex,
            AgentId::Opencode => Self::Opencode,
        }
    }
}

impl From<agents::AgentId> for AgentId {
    fn from(id: agents::AgentId) -> Self {
        match id {
            agents::AgentId::ClaudeCode => Self::ClaudeCode,
            agents::AgentId::Codex => Self::Codex,
            agents::AgentId::Opencode => Self::Opencode,
        }
    }
}

/// A coding agent: installed, and whether the app is registered with it.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AgentStatus {
    pub id: AgentId,
    pub installed: bool,
    pub registration: Registration,
    /// The config file read (and, for OpenCode, written).
    pub config_path: String,
    /// The config couldn't be read; it won't be edited.
    pub problem: Option<String>,
}

impl From<agents::AgentStatus> for AgentStatus {
    fn from(status: agents::AgentStatus) -> Self {
        Self {
            id: status.id.into(),
            installed: status.installed,
            registration: status.registration.into(),
            config_path: status.config_path,
            problem: status.problem,
        }
    }
}

/// Whether the agent's config has our entry, and whether it is exactly ours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Registration {
    None,
    Current,
    /// An entry under our name that launches something else: replace it to fix.
    Outdated,
}

impl From<agents::Registration> for Registration {
    fn from(registration: agents::Registration) -> Self {
        match registration {
            agents::Registration::None => Self::None,
            agents::Registration::Current => Self::Current,
            agents::Registration::Outdated => Self::Outdated,
        }
    }
}

/// What one register or unregister did.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RegistrationReport {
    pub status: AgentStatus,
    /// Backups written before the change, kept beside the config.
    pub backups: Vec<String>,
    /// The commands run, each the program then its arguments.
    pub commands_run: Vec<Vec<String>>,
}

impl From<agents::RegistrationReport> for RegistrationReport {
    fn from(report: agents::RegistrationReport) -> Self {
        Self {
            status: report.status.into(),
            backups: report.backups,
            commands_run: report.commands_run,
        }
    }
}
