//! MCP: connected servers and their tools, the app's own server, coding-agent registrations, and tool-call approvals.

use serde::{Deserialize, Serialize};

/// The user's answer to one MCP tool call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum McpDecision {
    Allow,
    /// Allow, and every later call to this server's tools.
    AllowAlways,
    Deny,
}

/// One MCP tool call waiting for the user's answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct McpApprovalRequest {
    pub call_id: String,
    pub tool_name: String,
    pub server_name: String,
    /// The name its call row has: unique in the reply.
    pub offered_as: String,
    /// The arguments as pretty JSON, whole.
    pub args_preview: String,
}

/// What a connected server reports about itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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

/// One tool offered by a connected server; `input_schema` is JSON text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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

/// The app's own MCP server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct McpLaunch {
    /// The server's name in the agent's config.
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    /// The command and its arguments as one line to paste into a shell.
    pub shell_line: String,
}

/// A connected agent as it announced itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ConnectedAgent {
    pub name: String,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum AgentId {
    ClaudeCode,
    Codex,
    Opencode,
}

/// A coding agent: installed, and whether the app is registered with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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

/// Whether the agent's config has our entry, and whether it is exactly ours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum Registration {
    None,
    Current,
    /// An entry under our name that launches something else: replace it to fix.
    Outdated,
}

/// What one register or unregister did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct RegistrationReport {
    pub status: AgentStatus,
    /// Backups written before the change, kept beside the config.
    pub backups: Vec<String>,
    /// The commands run, each the program then its arguments.
    pub commands_run: Vec<Vec<String>>,
}

// ── Settings › MCP Servers ──

/// Settings › MCP Servers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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

/// One server as Settings lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct McpPair {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum McpTransport {
    Stdio,
    Http,
    Sse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum McpServerStatus {
    Connected,
    Connecting,
    Offline,
    NotConnected,
    Off,
}

/// One change to the MCP config.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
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

/// Servers that failed to start after a change (saved off).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct McpUpdate {
    pub failures: Vec<McpFailure>,
}

/// Why one server didn't start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct McpFailure {
    pub server: String,
    pub message: String,
    /// What to install, when the program that launches it is missing.
    pub missing: Option<McpLauncher>,
}

/// A program that launches servers, and how to install it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct McpLauncher {
    pub tool: String,
    /// The Terminal line that installs it, when it has one.
    pub install: Option<String>,
    /// Its installation page.
    pub page: Option<String>,
}

/// What a JSON sheet's save did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum McpJsonOutcome {
    Saved { update: McpUpdate },
    Problem { problem: McpJsonProblem },
}

/// Why a JSON sheet's text can't be saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum McpJsonProblem {
    Invalid { message: String },
    NotObject,
    Unwrapped,
    EmptyName,
    EntryNotObject { name: String },
    UnknownType { name: String, kind: String },
    ServersNotObject,
}
