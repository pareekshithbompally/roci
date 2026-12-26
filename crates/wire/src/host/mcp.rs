//! From the backend's mcp types to the wire's, and back.

use roci_ai::mcp as ai_mcp;
use roci_ai::mcp::agents;
use roci_ai::mcp::edit;
use roci_ai::mcp::launcher;
use roci_ai::mcp::server;

use super::*;
use crate::*;

impl From<McpDecision> for ai_mcp::McpDecision {
    fn from(decision: McpDecision) -> Self {
        match decision {
            McpDecision::Allow => Self::Allow,
            McpDecision::AllowAlways => Self::AllowAlways,
            McpDecision::Deny => Self::Deny,
        }
    }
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

impl From<server::ConnectedAgent> for ConnectedAgent {
    fn from(agent: server::ConnectedAgent) -> Self {
        Self {
            name: agent.name,
            title: agent.title,
        }
    }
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

impl From<agents::Registration> for Registration {
    fn from(registration: agents::Registration) -> Self {
        match registration {
            agents::Registration::None => Self::None,
            agents::Registration::Current => Self::Current,
            agents::Registration::Outdated => Self::Outdated,
        }
    }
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

impl From<roci_api::McpFailure> for McpFailure {
    fn from(failure: roci_api::McpFailure) -> Self {
        Self {
            server: failure.server,
            message: failure.message,
            missing: failure.missing.map(Into::into),
        }
    }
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
