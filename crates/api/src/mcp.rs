//! MCP: connected servers (their tools join chat as deferred tools), the app's own MCP server for coding agents, and the
//! agents' registrations (docs/adr/0004). Registrations change an agent's config only when the user asks
//! (`register_coding_agent`), never at start.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures::future::BoxFuture;
use parking_lot::Mutex;
use roci_ai::mcp::agents::{AgentId, AgentIdentity, AgentStatus, CodingAgents, LoginShellRunner, RegistrationReport};
use roci_ai::mcp::server::HostStatus;

/// Settings › Integrations › Coding agents: the app's MCP server, and how another agent launches it.
#[derive(Debug, Clone, PartialEq)]
pub struct McpHostView {
    pub status: HostStatus,
    pub launch: Option<McpLaunch>,
}

/// The command and arguments another agent's MCP config runs to reach the app ("Other agents").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpLaunch {
    /// The server's name in the agent's config.
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    /// The command and its arguments as one line to paste into a shell, each part quoted when it needs it.
    pub shell_line: String,
}

/// `parts` as a shell line: a part with anything but plain path characters is single-quoted (a `'` inside closed,
/// escaped and reopened), so a path with spaces, quotes or `$` pastes as itself.
fn make_shell_line(parts: &[String]) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c);
    parts
        .iter()
        .map(|part| {
            if !part.is_empty() && part.chars().all(plain) {
                part.clone()
            } else {
                format!("'{}'", part.replace('\'', "'\\''"))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
use roci_ai::mcp::{
    McpApprovalRequest, McpApprover, McpClient, McpDecision, McpHost, McpServerIdentity, McpServerInfo, McpToolInfo,
    get_socket_path,
};
use roci_ai::tools::{CommitAtOnce, LiveTranscript, ToolData, build_builtin_registry};
use roci_core::events::Events;
use roci_core::search::Indexer;
use roci_core::store::Store;
use roci_core::transcription::meeting_live::MeetingLive;
use tokio::sync::oneshot;

use crate::events::{ApiEvent, OwnEvents};
use crate::{ApiError, ApiResult, Backend};

/// What `Backend::start` gives MCP.
pub(crate) struct McpStart<'a> {
    pub store: &'a Store,
    pub indexer: &'a Indexer,
    pub meeting_live: &'a MeetingLive,
    pub events: &'a Events,
    pub own_events: &'a OwnEvents,
    pub app_name: &'a str,
    pub app_version: &'a str,
    pub home_dir: PathBuf,
    pub mcp_command: Option<String>,
}

/// The backend's MCP parts.
pub(crate) struct McpParts {
    pub client: McpClient,
    pub host: McpHost,
    pub approvals: Arc<McpApprovals>,
    pub agents: Option<CodingAgents>,
}

/// The name the app's server goes by in agents' configs and in `initialize`: its display name, lowercased.
fn make_server_name(app_name: &str) -> String {
    app_name.to_lowercase()
}

/// Starts the MCP client's active servers and the app's own server on its socket. Agents' configs are not touched.
pub(crate) fn start_mcp(start: McpStart<'_>) -> ApiResult<McpParts> {
    let app_data = start.store.paths().app_data.clone();
    let client = McpClient::new(
        app_data.clone(),
        start.events.clone(),
        start.app_name,
        start.app_version,
    );
    tokio::spawn({
        let client = client.clone();
        async move { client.start_active_servers().await }
    });

    // The app's own server serves the built-in tools; writes commit at once (the agent asked the user already).
    let data = ToolData {
        store: start.store.clone(),
        indexer: start.indexer.clone(),
        live: Some(Arc::new(LiveTail(start.meeting_live.clone()))),
        memory_on: true,
        app_name: start.app_name.to_string(),
    };
    let registry = build_builtin_registry(&data)?;
    let server_name = make_server_name(start.app_name);
    let host = McpHost::new(
        registry,
        CommitAtOnce {
            store: start.store.clone(),
            reminders: None,
        },
        start.events.clone(),
        McpServerIdentity {
            server_name: server_name.clone(),
            app_name: start.app_name.to_string(),
            version: start.app_version.to_string(),
        },
    );
    host.start_mcp_server(get_socket_path(&app_data));

    let agents = start.mcp_command.map(|command| {
        CodingAgents::new(
            start.home_dir.clone(),
            AgentIdentity {
                app_name: start.app_name.to_string(),
                server_name,
                command,
            },
            Arc::new(LoginShellRunner {
                home: start.home_dir.clone(),
            }),
        )
    });
    Ok(McpParts {
        client,
        host,
        approvals: Arc::new(McpApprovals::new(start.own_events.clone())),
        agents,
    })
}

/// The meeting being recorded now, for the server's tools.
struct LiveTail(MeetingLive);

impl LiveTranscript for LiveTail {
    fn running_transcript(&self, meeting_id: &str) -> Option<String> {
        self.0.get_running_transcript(meeting_id, None)
    }
}

/// MCP tool calls waiting for the user's answer: each asks with `ApiEvent::McpApprovalRequested` and waits.
pub(crate) struct McpApprovals {
    events: OwnEvents,
    waiting: Mutex<HashMap<String, oneshot::Sender<McpDecision>>>,
}

impl McpApprovals {
    fn new(events: OwnEvents) -> Self {
        Self {
            events,
            waiting: Mutex::default(),
        }
    }
}

impl McpApprover for McpApprovals {
    fn ask_mcp_tool(&self, request: McpApprovalRequest) -> BoxFuture<'_, McpDecision> {
        Box::pin(async move {
            let (answer, answered) = oneshot::channel();
            self.waiting.lock().insert(request.call_id.clone(), answer);
            self.events.send_event(ApiEvent::McpApprovalRequested { request });
            // A dropped answer (the app went away) runs nothing.
            answered.await.unwrap_or(McpDecision::Deny)
        })
    }
}

impl Backend {
    fn read_coding_agents(&self) -> ApiResult<&CodingAgents> {
        self.inner
            .mcp
            .agents
            .as_ref()
            .ok_or_else(|| ApiError::unavailable("coding-agent registrations need the app binary's path"))
    }

    /// The user's answer to an MCP tool call waiting for it.
    pub fn answer_mcp_approval(&self, call_id: String, decision: McpDecision) -> ApiResult<()> {
        let answer = self
            .inner
            .mcp
            .approvals
            .waiting
            .lock()
            .remove(&call_id)
            .ok_or_else(|| ApiError::new("not_found", format!("no MCP call {call_id} is waiting")))?;
        let _ = answer.send(decision);
        Ok(())
    }

    /// The MCP config (`mcp_config.json`), as saved.
    pub async fn read_mcp_config(&self) -> ApiResult<serde_json::Value> {
        Ok(self.inner.mcp.client.read_mcp_config().await?)
    }

    /// Saves the MCP config (the whole JSON text).
    pub async fn save_mcp_config(&self, config: String) -> ApiResult<()> {
        Ok(self.inner.mcp.client.save_mcp_config(&config).await?)
    }

    /// Connects one server from its config entry.
    pub async fn start_mcp_server(&self, name: String, entry: serde_json::Value) -> ApiResult<()> {
        Ok(self.inner.mcp.client.start_server(&name, entry).await?)
    }

    /// Disconnects one server.
    pub async fn stop_mcp_server(&self, name: String) {
        self.inner.mcp.client.stop_server(&name).await;
    }

    /// Every configured server with its state.
    pub async fn list_mcp_servers(&self) -> Vec<McpServerInfo> {
        self.inner.mcp.client.list_server_info().await
    }

    /// Every connected server's tools.
    pub async fn list_mcp_tools(&self) -> Vec<McpToolInfo> {
        self.inner.mcp.client.list_mcp_tools().await
    }

    /// Marks a server "always allow".
    pub async fn trust_mcp_server(&self, server: String) -> ApiResult<()> {
        Ok(self.inner.mcp.client.trust_server(&server).await?)
    }

    /// Stops a running MCP tool call.
    pub fn cancel_mcp_tool_call(&self, cancellation_token: String) {
        self.inner.mcp.client.cancel_tool_call(&cancellation_token);
    }

    /// The network came back: servers that dropped with it reconnect.
    pub async fn note_network_restored(&self) {
        self.inner.mcp.client.network_restored().await;
    }

    /// The app's own MCP server: listening, which agents are connected, and the command another agent's config
    /// launches it with (None without the app binary's path).
    pub fn get_mcp_host_status(&self) -> McpHostView {
        McpHostView {
            status: self.inner.mcp.host.get_status(),
            launch: self.inner.mcp.agents.as_ref().map(|agents| {
                let (name, command, args) = agents.get_manual_command();
                let shell_line = make_shell_line(&[vec![command.clone()], args.clone()].concat());
                McpLaunch {
                    name,
                    command,
                    args,
                    shell_line,
                }
            }),
        }
    }

    /// Each coding agent: installed, and whether the app is registered with it. Reads only.
    pub async fn list_coding_agents(&self) -> ApiResult<Vec<AgentStatus>> {
        Ok(self.read_coding_agents()?.list_agent_statuses().await)
    }

    /// Registers the app as an MCP server in `agent`'s config, when the user asks. The config is backed up first;
    /// an entry under the app's name that isn't ours is replaced only with `replace_existing`.
    pub async fn register_coding_agent(&self, agent: AgentId, replace_existing: bool) -> ApiResult<RegistrationReport> {
        Ok(self
            .read_coding_agents()?
            .register_agent(agent, replace_existing)
            .await?)
    }

    /// Removes exactly the entry `register_coding_agent` added (backed up first); another entry is left alone.
    pub async fn unregister_coding_agent(&self, agent: AgentId) -> ApiResult<RegistrationReport> {
        Ok(self.read_coding_agents()?.unregister_agent(agent).await?)
    }
}

/// Relays a coding agent's stdio to the app's MCP socket: what the app binary runs when launched with the `mcp`
/// argument. `launch_app` opens the app when its socket isn't up. Blocks until the agent hangs up.
pub fn run_mcp_relay(app_data: &Path, launch_app: impl Fn() -> roci_ai::Result<()>) -> ApiResult<()> {
    Ok(roci_ai::mcp::run_mcp_relay(&get_socket_path(app_data), launch_app)?)
}

#[cfg(test)]
mod shell_tests {
    use super::*;

    // T1: the copied command pastes as itself: plain parts as they are, a path with spaces, quotes or `$` quoted.
    #[test]
    fn shell_lines_quote_what_needs_it() {
        let line = |parts: &[&str]| make_shell_line(&parts.iter().map(|p| p.to_string()).collect::<Vec<_>>());
        assert_eq!(
            line(&["/Applications/Roci.app/Contents/MacOS/Roci", "mcp"]),
            "/Applications/Roci.app/Contents/MacOS/Roci mcp"
        );
        assert_eq!(line(&["/Users/a b/Roci", "mcp"]), "'/Users/a b/Roci' mcp");
        assert_eq!(line(&["/tmp/it's $HOME"]), "'/tmp/it'\\''s $HOME'");
    }
}
