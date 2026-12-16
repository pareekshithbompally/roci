//! MCP: connected servers and their tools, the app's own server, coding-agent registrations, and tool-call approvals.

use roci_ai::mcp::{self as ai_mcp, agents, edit, launcher, server};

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
    /// The name its call row has: unique in the reply.
    pub offered_as: String,
    /// The arguments as pretty JSON, whole.
    pub args_preview: String,
}

impl From<ai_mcp::McpApprovalRequest> for McpApprovalRequest {
    fn from(request: ai_mcp::McpApprovalRequest) -> Self {
        Self {
            call_id: request.call_id,
            tool_name: request.tool_name,
            server_name: request.server_name,
            offered_as: request.offered_as,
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
    /// The command and arguments another agent's MCP config runs to reach the app; None without the app's path.
    pub launch: Option<McpLaunch>,
}

/// How another agent's MCP config launches the app.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpLaunch {
    /// The server's name in the agent's config.
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    /// The command and its arguments as one line to paste into a shell.
    pub shell_line: String,
}

impl From<roci_api::McpHostView> for HostStatus {
    fn from(view: roci_api::McpHostView) -> Self {
        let status = view.status;
        Self {
            listening: status.listening,
            clients: u64::try_from(status.clients).unwrap_or(u64::MAX),
            agents: status.agents.into_iter().map(Into::into).collect(),
            error: status.error,
            launch: view.launch.map(|launch| McpLaunch {
                name: launch.name,
                command: launch.command,
                args: launch.args,
                shell_line: launch.shell_line,
            }),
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
    /// The app can be added to it (installed, its config readable).
    pub available: bool,
}

impl From<agents::AgentStatus> for AgentStatus {
    fn from(status: agents::AgentStatus) -> Self {
        Self {
            available: status.is_available(),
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

// ── Settings › MCP Servers ──

/// Settings › MCP Servers.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpSettings {
    pub allow_all_tools: bool,
    pub tool_timeout_seconds: u64,
    pub tool_timeout_options: Vec<u64>,
    pub max_tool_calls: u64,
    pub max_tool_calls_options: Vec<u64>,
    /// Characters; 0: no limit.
    pub max_output_chars: u64,
    pub max_output_options: Vec<u64>,
    pub connect_timeout_options: Vec<u64>,
    pub servers: Vec<McpServerRow>,
}

impl From<roci_api::McpSettingsView> for McpSettings {
    fn from(view: roci_api::McpSettingsView) -> Self {
        let limits = view.limits;
        Self {
            allow_all_tools: limits.allow_all_tools,
            tool_timeout_seconds: limits.tool_timeout_seconds,
            tool_timeout_options: limits.tool_timeout_options,
            max_tool_calls: limits.max_tool_calls,
            max_tool_calls_options: limits.max_tool_calls_options,
            max_output_chars: limits.max_output_chars,
            max_output_options: limits.max_output_options,
            connect_timeout_options: edit::CONNECT_TIMEOUT_OPTIONS.to_vec(),
            servers: view
                .servers
                .into_iter()
                .map(|server| McpServerRow {
                    name: server.row.name,
                    entry: server.row.entry.into(),
                    active: server.row.active,
                    trusted: server.row.trusted,
                    asks_first: server.row.asks_first,
                    masked_url: server.row.masked_url,
                    status: server.status.into(),
                    icon: server.icon,
                    icon_dark: server.icon_dark,
                })
                .collect(),
        }
    }
}

/// One server as Settings lists it.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpServerRow {
    pub name: String,
    pub entry: McpServerEntry,
    pub active: bool,
    pub trusted: bool,
    /// "Run tools without asking" doesn't cover it.
    pub asks_first: bool,
    /// Its URL with secrets masked (remote servers).
    pub masked_url: Option<String>,
    pub status: McpServerStatus,
    pub icon: Option<String>,
    pub icon_dark: Option<String>,
}

/// A server as its form edits it.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpServerEntry {
    pub transport: McpTransport,
    pub command: String,
    pub args: Vec<String>,
    pub env: Vec<McpPair>,
    pub url: String,
    pub headers: Vec<McpPair>,
    /// Seconds; nil: the default.
    pub timeout: Option<u64>,
    pub allow_screen_code: bool,
}

/// A name and its value (an environment variable, a header).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpPair {
    pub name: String,
    pub value: String,
}

fn to_pairs(pairs: Vec<(String, String)>) -> Vec<McpPair> {
    pairs.into_iter().map(|(name, value)| McpPair { name, value }).collect()
}

fn from_pairs(pairs: Vec<McpPair>) -> Vec<(String, String)> {
    pairs.into_iter().map(|p| (p.name, p.value)).collect()
}

impl From<edit::ServerEntry> for McpServerEntry {
    fn from(entry: edit::ServerEntry) -> Self {
        Self {
            transport: entry.kind.into(),
            command: entry.command,
            args: entry.args,
            env: to_pairs(entry.env),
            url: entry.url,
            headers: to_pairs(entry.headers),
            timeout: entry.timeout,
            allow_screen_code: entry.allow_screen_code,
        }
    }
}

impl From<McpServerEntry> for edit::ServerEntry {
    fn from(entry: McpServerEntry) -> Self {
        Self {
            kind: entry.transport.into(),
            command: entry.command,
            args: entry.args,
            env: from_pairs(entry.env),
            url: entry.url,
            headers: from_pairs(entry.headers),
            timeout: entry.timeout,
            allow_screen_code: entry.allow_screen_code,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum McpTransport {
    Stdio,
    Http,
    Sse,
}

impl From<edit::TransportKind> for McpTransport {
    fn from(kind: edit::TransportKind) -> Self {
        match kind {
            edit::TransportKind::Stdio => Self::Stdio,
            edit::TransportKind::Http => Self::Http,
            edit::TransportKind::Sse => Self::Sse,
        }
    }
}

impl From<McpTransport> for edit::TransportKind {
    fn from(kind: McpTransport) -> Self {
        match kind {
            McpTransport::Stdio => Self::Stdio,
            McpTransport::Http => Self::Http,
            McpTransport::Sse => Self::Sse,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum McpServerStatus {
    Connected,
    Connecting,
    Offline,
    NotConnected,
    Off,
}

impl From<roci_api::McpServerStatus> for McpServerStatus {
    fn from(status: roci_api::McpServerStatus) -> Self {
        use roci_api::McpServerStatus as S;
        match status {
            S::Connected => Self::Connected,
            S::Connecting => Self::Connecting,
            S::Offline => Self::Offline,
            S::NotConnected => Self::NotConnected,
            S::Off => Self::Off,
        }
    }
}

/// One change to the MCP config.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum McpChange {
    SetAllowAllTools {
        on: bool,
    },
    SetToolTimeout {
        seconds: u64,
    },
    SetMaxToolCalls {
        calls: u64,
    },
    SetMaxOutput {
        chars: u64,
    },
    /// Adds or replaces a server; `previous` renames it from that name.
    SaveServer {
        name: String,
        previous: Option<String>,
        entry: McpServerEntry,
    },
    DeleteServer {
        name: String,
    },
    SetActive {
        name: String,
        on: bool,
    },
    SetTrusted {
        name: String,
        on: bool,
    },
}

impl From<McpChange> for edit::McpChange {
    fn from(change: McpChange) -> Self {
        match change {
            McpChange::SetAllowAllTools { on } => Self::SetAllowAllTools(on),
            McpChange::SetToolTimeout { seconds } => Self::SetToolTimeout(seconds),
            McpChange::SetMaxToolCalls { calls } => Self::SetMaxToolCalls(calls),
            McpChange::SetMaxOutput { chars } => Self::SetMaxOutput(chars),
            McpChange::SaveServer { name, previous, entry } => Self::SaveServer {
                name,
                previous,
                entry: entry.into(),
            },
            McpChange::DeleteServer { name } => Self::DeleteServer(name),
            McpChange::SetActive { name, on } => Self::SetActive { name, on },
            McpChange::SetTrusted { name, on } => Self::SetTrusted { name, on },
        }
    }
}

/// Servers that failed to start after a change (saved off).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpUpdate {
    pub failures: Vec<McpFailure>,
}

/// Why one server didn't start.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpFailure {
    pub server: String,
    pub message: String,
    /// What to install, when the program that launches it is missing.
    pub missing: Option<McpLauncher>,
}

impl From<roci_api::McpFailure> for McpFailure {
    fn from(failure: roci_api::McpFailure) -> Self {
        Self {
            server: failure.server,
            message: failure.message,
            missing: failure.missing.map(Into::into),
        }
    }
}

/// A program that launches servers, and how to install it.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct McpLauncher {
    pub tool: String,
    /// The Terminal line that installs it, when it has one.
    pub install: Option<String>,
    /// Its installation page.
    pub page: Option<String>,
}

impl From<launcher::Launcher> for McpLauncher {
    fn from(launcher: launcher::Launcher) -> Self {
        Self {
            tool: launcher.tool,
            install: launcher.install,
            page: launcher.page,
        }
    }
}

impl From<roci_api::McpUpdate> for McpUpdate {
    fn from(update: roci_api::McpUpdate) -> Self {
        Self {
            failures: update.failures.into_iter().map(Into::into).collect(),
        }
    }
}

/// What a JSON sheet's save did.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum McpJsonOutcome {
    Saved { update: McpUpdate },
    Problem { problem: McpJsonProblem },
}

impl From<roci_api::McpJsonOutcome> for McpJsonOutcome {
    fn from(outcome: roci_api::McpJsonOutcome) -> Self {
        match outcome {
            roci_api::McpJsonOutcome::Saved(update) => Self::Saved { update: update.into() },
            roci_api::McpJsonOutcome::Problem(problem) => Self::Problem {
                problem: problem.into(),
            },
        }
    }
}

/// Why a JSON sheet's text can't be saved.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum McpJsonProblem {
    Invalid { message: String },
    NotObject,
    Unwrapped,
    EmptyName,
    EntryNotObject { name: String },
    UnknownType { name: String, kind: String },
    ServersNotObject,
}

impl From<edit::JsonProblem> for McpJsonProblem {
    fn from(problem: edit::JsonProblem) -> Self {
        use edit::JsonProblem as P;
        match problem {
            P::Invalid { message } => Self::Invalid { message },
            P::NotObject => Self::NotObject,
            P::Unwrapped => Self::Unwrapped,
            P::EmptyName => Self::EmptyName,
            P::EntryNotObject { name } => Self::EntryNotObject { name },
            P::UnknownType { name, kind } => Self::UnknownType { name, kind },
            P::ServersNotObject => Self::ServersNotObject,
        }
    }
}
