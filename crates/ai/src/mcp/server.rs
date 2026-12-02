//! Our own MCP server (docs/adr/0004): serves the tool registry to coding agents on a Unix socket that only this user can
//! open; the agents reach it through the stdio relay. Tools run here directly. Write tools are marked destructive and run
//! with the caller's approval ([`CommitAtOnce`]: the agent asked its user already). Screens (MCP Apps) are not served
//! (docs/adr/0005).

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use parking_lot::Mutex;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation, ListToolsResult,
    PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool, ToolAnnotations,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData as McpError, RoleServer, ServerHandler, ServiceExt};
use roci_core::events::{Event, Events};
use serde::Serialize;
use serde_json::{Map, Value};
use tokio::net::{UnixListener, UnixStream};
use tokio::task::JoinHandle;

use crate::prompts::make_mcp_server_instructions;
use crate::tools::{AgentTool, CommitAtOnce, ToolContext, ToolRegistry, run_tool};
use crate::{Error, Result};

/// Owner read/write only: other users on this Mac can't connect.
const SOCKET_MODE: u32 = 0o600;

/// What a write tool tells agents: here a write saves at once (the agent asked the user already), not on chat's card.
const SAVED_AT_ONCE: &str = " Called over MCP, the change is saved at once: ask the user first.";

/// How the server introduces itself (docs/adr/0012: the names are given, never written here).
#[derive(Debug, Clone)]
pub struct McpServerIdentity {
    /// The server's name in `initialize` and in every agent's config.
    pub server_name: String,
    /// The app's name as the user knows it, in the server's instructions.
    pub app_name: String,
    pub version: String,
}

/// A connected agent as it announced itself (MCP `clientInfo`), e.g. `claude-code` / "Claude Code".
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ConnectedAgent {
    pub name: String,
    pub title: String,
}

impl ConnectedAgent {
    fn from_client(client: &Implementation) -> Self {
        Self {
            name: client.name.clone(),
            title: client.title.clone().unwrap_or_else(|| client.name.clone()),
        }
    }
}

/// What Settings › Integrations and the menu bar show about the server.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct HostStatus {
    pub listening: bool,
    pub clients: usize,
    pub agents: Vec<ConnectedAgent>,
    /// Why the socket isn't listening, when it isn't.
    pub error: Option<String>,
}

/// The server's state at a glance (the menu bar's dot).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HostLevel {
    Unavailable,
    Starting,
    Available,
}

impl HostStatus {
    /// Unavailable on an error, starting until it listens (tools are served at once from then on), else available.
    pub fn level(&self) -> HostLevel {
        match (self.error.is_some(), self.listening) {
            (true, _) => HostLevel::Unavailable,
            (false, false) => HostLevel::Starting,
            (false, true) => HostLevel::Available,
        }
    }
}

struct HostInner {
    registry: ToolRegistry,
    context: ToolContext,
    events: Events,
    identity: McpServerIdentity,
    instructions: String,
    next_call: AtomicU64,
    next_session: AtomicU64,
    /// Agents connected now, by session, as each announced itself when it connected.
    agents: Mutex<Vec<(u64, ConnectedAgent)>>,
    error: Mutex<Option<String>>,
    listening: AtomicBool,
}

/// Our MCP server. Cheap to clone; clones share it.
#[derive(Clone)]
pub struct McpHost {
    inner: Arc<HostInner>,
}

impl McpHost {
    /// A server for `registry`'s tools, whose writes commit at once through `approval`.
    pub fn new(registry: ToolRegistry, approval: CommitAtOnce, events: Events, identity: McpServerIdentity) -> Self {
        let instructions = make_mcp_server_instructions(&identity.app_name);
        Self {
            inner: Arc::new(HostInner {
                registry,
                context: ToolContext {
                    approval: Arc::new(approval),
                    session_id: None,
                },
                events,
                identity,
                instructions,
                next_call: AtomicU64::new(0),
                next_session: AtomicU64::new(0),
                agents: Mutex::new(Vec::new()),
                error: Mutex::new(None),
                listening: AtomicBool::new(false),
            }),
        }
    }

    pub fn get_status(&self) -> HostStatus {
        let agents = self.list_agents();
        HostStatus {
            listening: self.inner.listening.load(Ordering::Relaxed),
            clients: agents.len(),
            agents,
            error: self.inner.error.lock().clone(),
        }
    }

    /// The agents connected, once each: an agent can hold several sessions (OpenCode starts its MCP servers twice).
    fn list_agents(&self) -> Vec<ConnectedAgent> {
        let sessions = self.inner.agents.lock();
        let mut agents: Vec<ConnectedAgent> = Vec::with_capacity(sessions.len());
        for (_, agent) in sessions.iter() {
            if !agents.iter().any(|known| known.name == agent.name) {
                agents.push(agent.clone());
            }
        }
        agents
    }

    fn add_session(&self, agent: ConnectedAgent) -> u64 {
        let session = self.inner.next_session.fetch_add(1, Ordering::Relaxed);
        self.inner.agents.lock().push((session, agent));
        session
    }

    fn remove_session(&self, session: u64) {
        self.inner.agents.lock().retain(|(id, _)| *id != session);
    }

    fn send_status(&self) {
        self.inner.events.send_event(Event::McpHostChanged);
    }

    /// Listen for agents on `socket_path` for as long as the app runs, in the background. Called once at launch.
    pub fn start_mcp_server(&self, socket_path: PathBuf) -> JoinHandle<()> {
        let host = self.clone();
        tokio::spawn(async move {
            if let Err(e) = host.serve_mcp_socket(&socket_path).await {
                tracing::error!("not serving coding agents: {e}");
                *host.inner.error.lock() = Some(e.to_string());
                host.send_status();
            }
        })
    }

    /// Bind the socket and serve every agent that connects; returns only when binding fails.
    pub async fn serve_mcp_socket(&self, path: &Path) -> Result<()> {
        let listener = bind_socket(path, &self.inner.identity.app_name).await?;
        self.inner.listening.store(true, Ordering::Relaxed);
        self.send_status();
        tracing::info!("serving MCP on {}", path.display());
        loop {
            match listener.accept().await {
                Ok((stream, _)) => {
                    tokio::spawn(self.clone().serve_client(stream));
                }
                // Per-connection failures (e.g. out of descriptors) don't end the listener.
                Err(e) => tracing::warn!("accept failed: {e}"),
            }
        }
    }

    /// One agent's session: listed (by the name it announced) from initialize until it disconnects.
    async fn serve_client(self, stream: UnixStream) {
        let service = match (ToolServer { host: self.clone() }).serve(stream).await {
            Ok(service) => service,
            Err(e) => {
                tracing::warn!("agent failed to initialize: {e}");
                return;
            }
        };
        let agent = service.peer_info().map_or_else(
            || ConnectedAgent {
                name: "unknown".into(),
                title: "Unknown agent".into(),
            },
            |peer| ConnectedAgent::from_client(&peer.client_info),
        );
        tracing::info!("{} ({}) connected", agent.title, agent.name);
        let session = self.add_session(agent);
        self.send_status();
        if let Err(e) = service.waiting().await {
            tracing::warn!("session ended abnormally: {e}");
        }
        self.remove_session(session);
        self.send_status();
    }
}

/// Bind the socket, taking over a stale file but never a live server (e.g. a second copy of the app).
async fn bind_socket(path: &Path, app_name: &str) -> Result<UnixListener> {
    if UnixStream::connect(path).await.is_ok() {
        return Err(Error::Mcp(format!(
            "another copy of {app_name} is already serving coding agents"
        )));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Error::Mcp(format!("create {}: {e}", dir.display())))?;
    }
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(Error::Mcp(format!("remove stale socket: {e}"))),
    }
    let listener = UnixListener::bind(path).map_err(|e| Error::Mcp(format!("bind {}: {e}", path.display())))?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(SOCKET_MODE))
        .map_err(|e| Error::Mcp(format!("restrict socket: {e}")))?;
    Ok(listener)
}

/// One registry tool in MCP's `tools/list` shape.
fn to_wire_tool(tool: &dyn AgentTool) -> Tool {
    let writes = tool.writes();
    let description = if writes {
        format!("{}{SAVED_AT_ONCE}", tool.description())
    } else {
        tool.description()
    };
    let schema = match tool.parameters() {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    Tool::new(tool.name().to_owned(), description, Arc::new(schema)).annotate(
        ToolAnnotations::new()
            .read_only(!writes)
            .destructive(writes)
            .open_world(false),
    )
}

/// A tool failure the agent's model reads (a protocol error would hide the message).
fn error_result(text: String) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(text)])
}

/// One agent session's handler.
#[derive(Clone)]
struct ToolServer {
    host: McpHost,
}

impl ServerHandler for ToolServer {
    fn get_info(&self) -> ServerConfig {
        let inner = &self.host.inner;
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                inner.identity.server_name.clone(),
                inner.identity.version.clone(),
            ))
            .with_instructions(inner.instructions.clone())
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> std::result::Result<ListToolsResult, McpError> {
        let tools = self
            .host
            .inner
            .registry
            .list_tools()
            .iter()
            .map(|tool| to_wire_tool(tool.as_ref()))
            .collect();
        Ok(ListToolsResult::with_all_items(tools))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> std::result::Result<CallToolResponse, McpError> {
        let inner = &self.host.inner;
        let name = request.name.as_ref();
        let Some(tool) = inner.registry.get_tool(name) else {
            return Ok(error_result(format!("Unknown tool \"{name}\"")).into());
        };
        let id = inner.next_call.fetch_add(1, Ordering::Relaxed);
        let arguments = Value::Object(request.arguments.unwrap_or_default());
        let call_id = format!("mcp-{id}");
        let run = run_tool(tool.as_ref(), arguments, &inner.context, &call_id);
        let result = tokio::select! {
            result = run => result,
            () = context.ct.cancelled() => return Ok(error_result("Cancelled".to_string()).into()),
        };
        Ok(if result.is_error {
            error_result(result.content)
        } else {
            CallToolResult::success(vec![ContentBlock::text(result.content)])
        }
        .into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::build_builtin_registry;
    use crate::tools::testing::{insert_meeting, open_test_data};
    use std::time::Duration;

    #[tokio::test]
    async fn an_agent_on_the_socket_lists_the_registry_and_calls_a_read_tool() {
        let data = open_test_data();
        insert_meeting(&data.store, "m1", "Budget review", 1_700_000_000_000);
        let host = McpHost::new(
            build_builtin_registry(&data).unwrap(),
            CommitAtOnce {
                store: data.store.clone(),
                reminders: None,
            },
            Events::new(),
            McpServerIdentity {
                server_name: "app".into(),
                app_name: "App".into(),
                version: "1.0".into(),
            },
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mcp.sock");
        host.start_mcp_server(path.clone());
        let stream = tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if let Ok(stream) = UnixStream::connect(&path).await {
                    break stream;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, SOCKET_MODE);

        let agent = rig_rmcp::client_config("test-agent", "1").serve(stream).await.unwrap();
        let info = agent.peer_info().unwrap();
        assert_eq!(info.server_info.as_ref().unwrap().name, "app");
        assert!(info.instructions.as_deref().unwrap().starts_with("App holds"));

        let tools = agent.list_all_tools().await.unwrap();
        let names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
        assert_eq!(names, vec!["find", "read", "suggest_todo"]);
        let writes = |name: &str| {
            tools
                .iter()
                .find(|t| t.name == name)
                .and_then(|t| t.annotations.as_ref())
                .and_then(|a| a.destructive_hint)
        };
        assert_eq!(writes("read"), Some(false));
        assert_eq!(writes("suggest_todo"), Some(true));

        let mut arguments = Map::new();
        arguments.insert("meeting_id".into(), Value::String("m1".into()));
        let result = agent
            .call_tool(CallToolRequestParams::new("read").with_arguments(arguments))
            .await
            .unwrap();
        assert_ne!(result.is_error, Some(true));
        let text = match result.content.first() {
            Some(ContentBlock::Text(text)) => text.text.clone(),
            _ => String::new(),
        };
        assert!(text.contains("Budget review"), "{text}");
        assert_eq!(host.get_status().agents[0].name, "test-agent");
        agent.cancel().await.unwrap();
    }
}
