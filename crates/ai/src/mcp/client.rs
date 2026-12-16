//! The MCP client: every connection to the user's MCP servers, `mcp_config.json`, the connections' lifecycle (connect,
//! watch for the connection ending — an event, never a probe — reconnect, stop), tool listing and calls.
//!
//! Each connection runs rig-rmcp's [`McpClientHandler`] over our own tool sink, so a server's
//! `notifications/tools/list_changed` refreshes the tools we hold for it; [`McpClient::list_mcp_tools`] lists them and
//! `mcp::tools` turns them into the agent's deferred tools for the next turn.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;

use base64::Engine;
use futures::future::BoxFuture;
use rig_core::tool::{DynamicTool, ManagedToolSink, ManagedToolToken};
use rig_rmcp::{McpClientHandler, McpConnection};
use rmcp::ServiceError;
use rmcp::model::{CallToolRequestParams, CallToolResult, ContentBlock, Icon, IconTheme};
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use roci_core::events::{Event, Events};
use roci_core::store::Store;
use serde::Serialize;
use serde_json::{Map, Value};
use tokio::sync::{Mutex, Notify, oneshot};
use tokio::time::{sleep, timeout};

use super::config::{self, McpSettings, Transport};
use super::edit::mask_query;
use super::stdio::{self, Processes};
use crate::tools::MediaKind;
use crate::{Error, Result};

/// A server that exits within this window after `initialize` failed to start.
/// The longest tool name providers accept.
const MAX_TOOL_NAME_CHARS: usize = 64;
const STARTUP_SETTLE: Duration = Duration::from_millis(500);
const VERIFY_ATTEMPTS: u32 = 3;
const VERIFY_BACKOFF: Duration = Duration::from_secs(1);
/// How long the startup check may take.
const PROBE_TIMEOUT: Duration = Duration::from_secs(2);

static NEXT_CONNECTION: AtomicU64 = AtomicU64::new(1);

/// One tool offered by a connected server.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct McpToolInfo {
    /// The tool's name on its server.
    pub name: String,
    /// The name the model calls it by: `name`, or `server_name` when an earlier server offers the same name.
    pub offered_as: String,
    pub description: Option<String>,
    pub input_schema: Value,
    pub server: String,
    /// The server marked this tool as destructive (writes, deletes).
    pub destructive: bool,
    /// MCP Apps `_meta.ui.visibility` without `model`: only the tool's screen may call it, never the model. Screens are
    /// not shown (docs/adr/0005), so such a tool is never offered.
    pub app_only: bool,
}

/// A tool result flattened to what the model reads.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct McpToolOutput {
    pub text: String,
    pub is_error: bool,
    /// The images and audio it returned, decoded; the text names each one in its place.
    pub media: Vec<McpMedia>,
}

/// An image or audio a tool returned, decoded, with its type.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct McpMedia {
    pub kind: MediaKind,
    pub bytes: Vec<u8>,
    pub mime_type: String,
}

/// What a connected server reports in `initialize` (`serverInfo`): title, version, icon, website.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct McpServerInfo {
    pub name: String,
    pub title: Option<String>,
    pub version: Option<String>,
    /// The server's icon for light backgrounds or any theme (URL or `data:` URI).
    pub icon: Option<String>,
    /// Its icon for dark backgrounds, when it offers one.
    pub icon_dark: Option<String>,
    pub website_url: Option<String>,
}

/// Where a server stands in this run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerState {
    Connected,
    Connecting,
    /// On, but its connection is down (a reconnect is waiting).
    Offline,
}

/// One live server: its connection (cloned per call), and what tells it from a later one under the same name.
struct Connection {
    connection: McpConnection,
    id: u64,
}

/// One registered tool: its name, the tool, and the generation that installed it.
type HeldTool = (String, DynamicTool, ManagedToolToken);

/// The tools one connection's handler registered, in the server's order, and which of them only a screen may call.
#[derive(Default)]
struct ServerTools {
    connection_id: u64,
    tools: Vec<HeldTool>,
    app_only: HashSet<String>,
}

struct Inner {
    /// Whose app data holds `mcp_config.json`, and whose secrets encrypt its keys.
    store: Store,
    events: Events,
    /// How we introduce ourselves in `initialize` (docs/adr/0012: given, never written here).
    client_name: String,
    client_version: String,
    /// Live connections by name; a request clones its peer instead of holding the map.
    servers: Mutex<HashMap<String, Connection>>,
    /// Servers the user enabled (config by name), whether or not connected.
    active: Mutex<HashMap<String, Value>>,
    settings: Mutex<McpSettings>,
    cancellations: parking_lot::Mutex<HashMap<String, oneshot::Sender<()>>>,
    /// Servers being connected or reconnected now, so each has one attempt at a time.
    starting: Mutex<HashSet<String>>,
    /// The device's network came back: a reconnect waiting out its backoff tries again at once.
    network_back: Notify,
    /// Launched servers' process groups, for teardown.
    processes: Processes,
    /// Each server's tools, kept current by its handler (list_changed).
    tools: parking_lot::Mutex<HashMap<String, ServerTools>>,
}

/// All MCP client state. Cheap to clone; clones share it.
#[derive(Clone)]
pub struct McpClient {
    inner: Arc<Inner>,
}

impl McpClient {
    /// A client with no connections; `client_name` and `client_version` are what servers see in `initialize`.
    pub fn new(store: Store, events: Events, client_name: &str, client_version: &str) -> Self {
        Self {
            inner: Arc::new(Inner {
                store,
                events,
                client_name: client_name.to_owned(),
                client_version: client_version.to_owned(),
                servers: Mutex::new(HashMap::new()),
                active: Mutex::new(HashMap::new()),
                settings: Mutex::new(McpSettings::default()),
                cancellations: parking_lot::Mutex::new(HashMap::new()),
                starting: Mutex::new(HashSet::new()),
                network_back: Notify::new(),
                processes: Processes::default(),
                tools: parking_lot::Mutex::new(HashMap::new()),
            }),
        }
    }

    // ── Config ──

    /// The full `mcp_config.json` (created with defaults on first read).
    pub async fn read_mcp_config(&self) -> Result<Value> {
        let value = config::read_mcp_config(&self.inner.store.paths().app_data, self.inner.store.secrets())?;
        *self.inner.settings.lock().await = config::parse_settings(&value);
        Ok(value)
    }

    /// Persist the whole config. Does not start or stop servers.
    pub async fn save_mcp_config(&self, configs: &str) -> Result<()> {
        let value = config::save_mcp_config(&self.inner.store.paths().app_data, self.inner.store.secrets(), configs)?;
        *self.inner.settings.lock().await = config::parse_settings(&value);
        Ok(())
    }

    /// Settings › MCP, read once per chat turn: the saved values, or the defaults when the file can't be read.
    pub async fn load_mcp_settings(&self) -> McpSettings {
        match self.read_mcp_config().await {
            Ok(value) => config::parse_settings(&value),
            Err(error) => {
                tracing::error!("Failed to read MCP settings: {error}");
                McpSettings::default()
            }
        }
    }

    /// Persist an "always allow" grant for `server`.
    pub async fn trust_server(&self, server: &str) -> Result<()> {
        let mut value = self.read_mcp_config().await?;
        let settings = value
            .get_mut("mcpSettings")
            .and_then(Value::as_object_mut)
            .ok_or_else(|| Error::Mcp("mcpSettings must be an object".into()))?;
        let mut trusted: Vec<Value> = settings
            .get("trustedServers")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if !trusted.iter().any(|s| s.as_str() == Some(server)) {
            trusted.push(Value::String(server.to_owned()));
        }
        settings.insert("trustedServers".into(), Value::Array(trusted));
        self.save_mcp_config(&value.to_string()).await
    }

    // ── Lifecycle ──

    /// Start every server marked `active` in the config that isn't connected or connecting: at launch, and again when
    /// the device's network comes back ([`Self::network_restored`]).
    pub async fn start_active_servers(&self) {
        let config = match self.read_mcp_config().await {
            Ok(config) => config,
            Err(e) => return tracing::error!("could not load MCP config at launch: {e}"),
        };
        for (name, entry) in config::list_servers(&config) {
            if !config::is_active(&entry) {
                continue;
            }
            let client = self.clone();
            tokio::spawn(async move {
                if let Err(e) = client.start_server(&name, entry).await {
                    tracing::error!("{name} failed to start: {e}");
                }
            });
        }
    }

    /// The device's network came back: reconnects waiting out their backoff try now, and servers that are on but failed
    /// to start while it was down start again.
    pub async fn network_restored(&self) {
        self.inner.network_back.notify_waiters();
        self.start_active_servers().await;
    }

    /// Connect one server (watched from then on); idempotent, since two `initialize`s break streamable-http servers.
    pub async fn start_server(&self, name: &str, entry: Value) -> Result<()> {
        start_server(&self.inner, name, entry).await
    }

    /// The user turned a server off: forget it (a reconnect in progress then stops) and disconnect.
    pub async fn stop_server(&self, name: &str) {
        self.inner.active.lock().await.remove(name);
        drop_connection(&self.inner, name).await;
        send_update(&self.inner, name);
    }

    /// Last-resort teardown on quit: signal every launched server's process group so no `npx`/`node` outlives the app.
    pub fn reap_processes(&self) {
        self.inner.processes.reap_all_processes();
    }

    /// Where each server it knows of stands now: connected, connecting, or on but disconnected (a reconnect waiting).
    pub async fn list_server_states(&self) -> std::collections::HashMap<String, ServerState> {
        let mut states = std::collections::HashMap::new();
        for name in self.inner.active.lock().await.keys() {
            states.insert(name.clone(), ServerState::Offline);
        }
        for name in self.inner.starting.lock().await.iter() {
            states.insert(name.clone(), ServerState::Connecting);
        }
        for name in self.inner.servers.lock().await.keys() {
            states.insert(name.clone(), ServerState::Connected);
        }
        states
    }

    /// The servers that are on and ask before each call even with "Run tools without asking".
    pub async fn list_ask_first_servers(&self) -> HashSet<String> {
        let active = self.inner.active.lock().await;
        active
            .iter()
            .filter(|(_, entry)| config::asks_first(entry))
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// What each connected server reported about itself.
    pub async fn list_server_info(&self) -> Vec<McpServerInfo> {
        let servers = self.inner.servers.lock().await;
        servers
            .iter()
            .map(|(name, connection)| {
                let info = connection
                    .connection
                    .peer()
                    .peer_info()
                    .and_then(|p| p.server_info.clone());
                let icons = info.as_ref().and_then(|i| i.icons.clone()).unwrap_or_default();
                McpServerInfo {
                    name: name.clone(),
                    title: info.as_ref().and_then(|i| i.title.clone()),
                    version: info.as_ref().map(|i| i.version.clone()),
                    icon: icon_for(&icons, false),
                    icon_dark: icon_for(&icons, true),
                    website_url: info.and_then(|i| i.website_url),
                }
            })
            .collect()
    }

    // ── Tools ──

    /// Every tool from every connected server, each offered under a name no other takes.
    pub async fn list_mcp_tools(&self) -> Vec<McpToolInfo> {
        // In name order: a tool list in another order costs the provider's prompt cache.
        let connected: BTreeMap<String, u64> = self
            .inner
            .servers
            .lock()
            .await
            .iter()
            .map(|(name, c)| (name.clone(), c.id))
            .collect();
        let held = self.inner.tools.lock();
        let mut tools = Vec::new();
        for (server, id) in connected {
            let Some(server_tools) = held.get(&server).filter(|t| t.connection_id == id) else {
                continue;
            };
            tools.extend(
                server_tools
                    .tools
                    .iter()
                    .filter(|(_, tool, _)| tool.is_live())
                    .map(|(name, tool, _)| {
                        let definition = tool.definition();
                        McpToolInfo {
                            name: name.clone(),
                            offered_as: name.clone(),
                            description: Some(definition.description).filter(|d| !d.is_empty()),
                            input_schema: definition.parameters,
                            server: server.clone(),
                            destructive: definition.annotations.destructive_hint.unwrap_or(false),
                            app_only: server_tools.app_only.contains(name),
                        }
                    }),
            );
        }
        tools.sort_by(|a, b| a.server.cmp(&b.server).then_with(|| a.name.cmp(&b.name)));
        name_uniquely(tools)
    }

    /// Call one tool on the named server, bounded by the timeout and cancellable with [`Self::cancel_tool_call`].
    pub async fn call_mcp_tool(
        &self,
        server: &str,
        tool: &str,
        arguments: Option<Map<String, Value>>,
        cancellation_token: &str,
    ) -> Result<McpToolOutput> {
        let settings = self.inner.settings.lock().await.clone();
        let peer = self
            .inner
            .servers
            .lock()
            .await
            .get(server)
            .map(|c| c.connection.peer().clone())
            .ok_or_else(|| Error::Mcp(format!("MCP server '{server}' is not connected")))?;

        let (cancel_tx, cancel_rx) = oneshot::channel::<()>();
        // Removed however the call ends, dropped (the chat stopped) included.
        let _cancellation = Cancellation::register(&self.inner, cancellation_token, cancel_tx);

        let mut params = CallToolRequestParams::new(tool.to_owned());
        if let Some(arguments) = arguments {
            params = params.with_arguments(arguments);
        }
        let own_limit = self
            .inner
            .active
            .lock()
            .await
            .get(server)
            .map(config::read_tool_timeout);
        let limit = settings.tool_call_timeout().max(own_limit.unwrap_or_default());
        let result = tokio::select! {
            outcome = timeout(limit, peer.call_tool(params)) => match outcome {
                Ok(Err(e)) if matches!(e, ServiceError::TransportClosed | ServiceError::TransportSend(_)) => {
                    // A remote server can drop without the stream closing: the failed call is the event that
                    // reconnects it.
                    if let Some(entry) = self.inner.active.lock().await.get(server).cloned() {
                        tokio::spawn(reconnect(Arc::clone(&self.inner), server.to_owned(), entry));
                    }
                    Err(Error::Mcp(e.to_string()))
                }
                Ok(call) => call.map_err(|e| Error::Mcp(e.to_string())),
                Err(_) => Err(Error::Mcp(format!("Tool call '{tool}' timed out after {} seconds", limit.as_secs()))),
            },
            _ = cancel_rx => Err(Error::Mcp(format!("Tool call '{tool}' was cancelled"))),
        };
        result.map(|res| flatten_result(&res, settings.max_tool_output_chars))
    }

    /// Cancel the call registered under `cancellation_token`, if it is still running.
    pub fn cancel_tool_call(&self, cancellation_token: &str) {
        if let Some(cancel) = self.inner.cancellations.lock().remove(cancellation_token) {
            let _ = cancel.send(());
        }
    }
}

/// A call's cancel, registered under its token until the call ends.
struct Cancellation {
    inner: Arc<Inner>,
    token: String,
}

impl Cancellation {
    fn register(inner: &Arc<Inner>, token: &str, cancel: oneshot::Sender<()>) -> Self {
        inner.cancellations.lock().insert(token.to_owned(), cancel);
        Self {
            inner: Arc::clone(inner),
            token: token.to_owned(),
        }
    }
}

impl Drop for Cancellation {
    fn drop(&mut self) {
        self.inner.cancellations.lock().remove(&self.token);
    }
}

fn send_update(inner: &Inner, server: &str) {
    inner.events.send_event(Event::McpServerUpdated {
        server: server.to_owned(),
    });
}

// ── The handler's tool sink ──

/// Where one connection's [`McpClientHandler`] registers its server's tools: the initial list, then each refresh.
struct ToolSink {
    client: Weak<Inner>,
    server: String,
    connection_id: u64,
}

impl ToolSink {
    /// Name, tool and a fresh token for each live tool, the tokens by name.
    fn install(tools: Vec<DynamicTool>) -> (Vec<HeldTool>, HashMap<String, ManagedToolToken>) {
        let mut tokens = HashMap::new();
        let mut installed: Vec<HeldTool> = Vec::new();
        for tool in tools.into_iter().filter(DynamicTool::is_live) {
            let name = tool.name().as_str().to_owned();
            let token = ManagedToolToken::new();
            tokens.insert(name.clone(), token.clone());
            // Last registration wins.
            installed.retain(|(n, _, _)| *n != name);
            installed.push((name, tool, token));
        }
        (installed, tokens)
    }
}

impl ManagedToolSink for ToolSink {
    fn add_managed_tools(&self, tools: Vec<DynamicTool>) -> HashMap<String, ManagedToolToken> {
        let Some(inner) = self.client.upgrade() else {
            return HashMap::new();
        };
        let (installed, tokens) = Self::install(tools);
        inner.tools.lock().insert(
            self.server.clone(),
            ServerTools {
                connection_id: self.connection_id,
                tools: installed,
                app_only: HashSet::new(),
            },
        );
        tokens
    }

    fn reconcile_managed_tools(
        &self,
        expected: HashMap<String, ManagedToolToken>,
        tools: Vec<DynamicTool>,
    ) -> HashMap<String, ManagedToolToken> {
        let Some(inner) = self.client.upgrade() else {
            return HashMap::new();
        };
        let tokens = {
            let mut held = inner.tools.lock();
            // A later connection under the same name owns the server's tools now.
            let Some(current) = held
                .get_mut(&self.server)
                .filter(|t| t.connection_id == self.connection_id)
            else {
                return HashMap::new();
            };
            // Only names this source still owns change; a newer registration under a name is kept.
            let mut next: Vec<HeldTool> = current
                .tools
                .drain(..)
                .filter(|(name, _, token)| expected.get(name) != Some(token))
                .collect();
            let (installed, mut tokens) = Self::install(tools);
            for (name, tool, token) in installed {
                if next.iter().any(|(n, _, _)| *n == name) {
                    tokens.remove(&name);
                    continue;
                }
                next.push((name, tool, token));
            }
            current.tools = next;
            tokens
        };
        send_update(&inner, &self.server);
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(refresh_app_only(inner, self.server.clone(), self.connection_id));
        }
        tokens
    }
}

/// Which of a server's tools only its screen may call (`_meta.ui.visibility` without `model`): read from the server's own
/// list, since the handler's tools don't carry `_meta`.
async fn refresh_app_only(inner: Arc<Inner>, server: String, connection_id: u64) {
    let peer = inner
        .servers
        .lock()
        .await
        .get(&server)
        .filter(|c| c.id == connection_id)
        .map(|c| c.connection.peer().clone());
    let Some(peer) = peer else { return };
    let limit = inner.settings.lock().await.tool_call_timeout();
    let listed = match timeout(limit, peer.list_all_tools()).await {
        Ok(Ok(listed)) => listed,
        Ok(Err(e)) => return tracing::warn!("{server} failed to list tools: {e}"),
        Err(_) => return tracing::warn!("{server} timed out listing tools"),
    };
    let app_only: HashSet<String> = listed
        .iter()
        .filter(|tool| {
            let visibility = tool
                .meta
                .as_ref()
                .and_then(|meta| meta.0.get("ui"))
                .and_then(|ui| ui.get("visibility"))
                .and_then(Value::as_array);
            visibility.is_some_and(|v| !v.iter().any(|who| who.as_str() == Some("model")))
        })
        .map(|tool| tool.name.to_string())
        .collect();
    if let Some(current) = inner
        .tools
        .lock()
        .get_mut(&server)
        .filter(|t| t.connection_id == connection_id)
    {
        current.app_only = app_only;
    }
}

// ── Start ──

async fn start_server(inner: &Arc<Inner>, name: &str, entry: Value) -> Result<()> {
    // Recorded first, so turning a server back on during a reconnect's backoff keeps that reconnect going.
    inner.active.lock().await.insert(name.to_string(), entry.clone());
    if inner.servers.lock().await.contains_key(name) {
        return Ok(());
    }
    if !inner.starting.lock().await.insert(name.to_string()) {
        return Ok(());
    }

    let result = connect_and_register(inner, name, &entry).await;
    inner.starting.lock().await.remove(name);
    if let Err(e) = result {
        // A failed first start is saved as off, so nothing reconnects it.
        inner.active.lock().await.remove(name);
        drop_connection(inner, name).await;
        return Err(e);
    }
    Ok(())
}

async fn connect_and_register(inner: &Arc<Inner>, name: &str, entry: &Value) -> Result<()> {
    let transport = config::parse_transport(entry)
        .ok_or_else(|| Error::Mcp(format!("Invalid configuration for MCP server '{name}'")))?;
    let launched = matches!(transport, Transport::Stdio { .. });
    let id = NEXT_CONNECTION.fetch_add(1, Ordering::Relaxed);
    let refresh_timeout = inner.settings.lock().await.tool_call_timeout();
    let sink = ToolSink {
        client: Arc::downgrade(inner),
        server: name.to_owned(),
        connection_id: id,
    };
    // Calls go through `call_mcp_tool` (its own timeout and cancel); the handler only keeps the list.
    let handler = McpClientHandler::new(rig_rmcp::client_config(&inner.client_name, &inner.client_version), sink)
        .with_timeout(None)
        .with_refresh_timeout(refresh_timeout);
    let connection = match transport {
        Transport::Http { url, headers, timeout } => connect_http(handler, &url, &headers, timeout).await?,
        Transport::Stdio { command, args, env } => {
            stdio::connect_stdio(handler, &inner.processes, name, &command, &args, &env).await?
        }
    };
    tracing::info!(
        "connected {name}: {:?}",
        connection.peer().peer_info().map(|p| p.server_info.clone())
    );
    inner.servers.lock().await.insert(
        name.to_string(),
        Connection {
            connection: connection.clone(),
            id,
        },
    );
    tokio::spawn(watch(
        Arc::clone(inner),
        name.to_string(),
        entry.clone(),
        connection,
        id,
    ));
    refresh_app_only(Arc::clone(inner), name.to_owned(), id).await;

    if launched {
        verify_stdio_server(inner, name).await?;
    }
    // Turned off while connecting: don't keep it.
    if !is_still_active(inner, name).await {
        drop_connection(inner, name).await;
        return Err(Error::Mcp(format!(
            "MCP server '{name}' was turned off while connecting"
        )));
    }

    send_update(inner, name);
    Ok(())
}

/// Fail a stdio server that exits right after `initialize`; wait out one slow to answer tools/list.
async fn verify_stdio_server(inner: &Inner, name: &str) -> Result<()> {
    sleep(STARTUP_SETTLE).await;
    for attempt in 1..=VERIFY_ATTEMPTS {
        let Some(peer) = inner
            .servers
            .lock()
            .await
            .get(name)
            .map(|c| c.connection.peer().clone())
        else {
            return Err(Error::Mcp(format!(
                "MCP server '{name}' quit immediately after starting"
            )));
        };
        let probe = timeout(PROBE_TIMEOUT, peer.list_all_tools()).await;
        if matches!(probe, Ok(Ok(_))) {
            return Ok(());
        }
        tracing::warn!("{name} tools/list not ready (attempt {attempt}/{VERIFY_ATTEMPTS})");
        sleep(VERIFY_BACKOFF).await;
    }
    // Proceed anyway: if it quits later, its watch reconnects it.
    Ok(())
}

async fn connect_http(
    handler: McpClientHandler<ToolSink>,
    url: &str,
    headers: &[(String, String)],
    connect_timeout: Option<Duration>,
) -> Result<McpConnection> {
    let mut builder = reqwest::Client::builder().default_headers(header_map(headers));
    if let Some(limit) = connect_timeout {
        builder = builder.connect_timeout(limit);
    }
    let client = builder
        .build()
        .map_err(|e| Error::Mcp(format!("Failed to build HTTP client: {e}")))?;
    let transport = StreamableHttpClientTransport::with_client(
        client,
        StreamableHttpClientTransportConfig::with_uri(url.to_string()),
    );
    handler
        .connect(transport)
        .await
        .map_err(|e| Error::Mcp(mask_query(&format!("Failed to connect to {url}: {e}"), url)))
}

fn header_map(headers: &[(String, String)]) -> reqwest::header::HeaderMap {
    headers
        .iter()
        .filter_map(|(key, value)| {
            let name = reqwest::header::HeaderName::from_bytes(key.as_bytes()).ok()?;
            let value = reqwest::header::HeaderValue::from_str(value).ok()?;
            Some((name, value))
        })
        .collect()
}

// ── Watch & reconnect ──

/// Waits for the connection to end (server quit, stream dropped) and reconnects. We close a connection only after
/// removing it from the map, so a connection no longer there (or replaced) was closed by us.
async fn watch(inner: Arc<Inner>, name: String, entry: Value, connection: McpConnection, id: u64) {
    connection.closed().await;
    drop(connection);
    // Forget this connection now (not a later one), so a connect under way sees it gone and retries.
    {
        let mut servers = inner.servers.lock().await;
        if servers.get(&name).is_none_or(|c| c.id != id) {
            return;
        }
        servers.remove(&name);
    }
    inner.tools.lock().remove(&name);
    inner.processes.reap_process(&name);
    tracing::warn!("{name} disconnected; reconnecting");
    send_update(&inner, &name);
    reconnect(inner, name, entry).await;
}

/// Drops a lost connection and reconnects with backoff until back or turned off (boxed: its new watch may call it
/// again).
fn reconnect(inner: Arc<Inner>, name: String, entry: Value) -> BoxFuture<'static, ()> {
    Box::pin(async move {
        if !inner.starting.lock().await.insert(name.clone()) {
            return; // the connect under way sees the lost connection and retries
        }
        drop_connection(&inner, &name).await;
        send_update(&inner, &name);
        let mut failures: u32 = 0;
        while is_still_active(&inner, &name).await && !is_connected(&inner, &name).await {
            let delay = inner.settings.lock().await.restart_delay(failures);
            tokio::select! {
                () = sleep(delay) => {}
                () = inner.network_back.notified() => {}
            }
            if !is_still_active(&inner, &name).await {
                break;
            }
            if let Err(e) = connect_and_register(&inner, &name, &entry).await {
                failures += 1;
                tracing::error!("{name} reconnect attempt {failures} failed: {e}");
            }
        }
        inner.starting.lock().await.remove(&name);
        // Lost again in the moment before `starting` cleared: its watch deferred to us.
        if is_still_active(&inner, &name).await && !is_connected(&inner, &name).await {
            reconnect(inner, name, entry).await;
        }
    })
}

async fn is_connected(inner: &Inner, name: &str) -> bool {
    inner.servers.lock().await.contains_key(name)
}

async fn is_still_active(inner: &Inner, name: &str) -> bool {
    inner.active.lock().await.contains_key(name)
}

// ── Stop ──

/// Remove a live connection, close it, forget its tools, and (launched servers) reap its process group.
async fn drop_connection(inner: &Inner, name: &str) {
    let removed = inner.servers.lock().await.remove(name);
    inner.tools.lock().remove(name);
    // Closing ends the service loop (its watch sees the connection gone) and closes the transport.
    if let Some(connection) = removed {
        connection.connection.close().await;
    }
    inner.processes.reap_process(name);
}

// ── Listing and result shaping ──

/// The first icon for a dark or light background: dark takes only dark icons; light takes light or theme-less ones,
/// else any.
fn icon_for(icons: &[Icon], dark: bool) -> Option<String> {
    let chosen = icons
        .iter()
        .find(|icon| matches!(icon.theme, Some(IconTheme::Dark)) == dark);
    let fallback = if dark { None } else { icons.first() };
    chosen.or(fallback).map(|icon| icon.src.clone())
}

/// A name an earlier server took is offered as `server_name`, in characters models accept; nameless tools go.
fn name_uniquely(tools: Vec<McpToolInfo>) -> Vec<McpToolInfo> {
    let mut taken: HashSet<String> = HashSet::new();
    tools
        .into_iter()
        .filter(|tool| !tool.name.is_empty())
        .map(|mut tool| {
            if !taken.insert(tool.name.clone()) {
                let joined = format!("{}_{}", tool.server, tool.name);
                tool.offered_as = joined
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
                    .take(MAX_TOOL_NAME_CHARS)
                    .collect();
                taken.insert(tool.offered_as.clone());
            }
            tool
        })
        .collect()
}

fn block_text(block: &ContentBlock) -> String {
    match block {
        ContentBlock::Text(text) => text.text.clone(),
        // Base64 payloads would only burn context; name them instead.
        ContentBlock::Image(image) => format!("[image: {}]", image.mime_type),
        ContentBlock::Audio(audio) => format!("[audio: {}]", audio.mime_type),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

/// Join the blocks (structured content when there is no text) and cap at `max_chars`; `0` disables it.
fn flatten_result(result: &CallToolResult, max_chars: u64) -> McpToolOutput {
    let mut text = result.content.iter().map(block_text).collect::<Vec<_>>().join("\n");
    if text.trim().is_empty()
        && let Some(structured) = &result.structured_content
    {
        text = structured.to_string();
    }
    let decode = |kind, data: &str, mime_type: &str| {
        let bytes = base64::engine::general_purpose::STANDARD.decode(data).ok()?;
        Some(McpMedia {
            kind,
            bytes,
            mime_type: mime_type.to_string(),
        })
    };
    let media = result
        .content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Image(image) => decode(MediaKind::Image, &image.data, &image.mime_type),
            ContentBlock::Audio(audio) => decode(MediaKind::Audio, &audio.data, &audio.mime_type),
            _ => None,
        })
        .collect();
    McpToolOutput {
        text: cap_chars(text, max_chars),
        is_error: result.is_error.unwrap_or(false),
        media,
    }
}

fn cap_chars(text: String, max_chars: u64) -> String {
    let total = text.chars().count();
    let max = usize::try_from(max_chars).unwrap_or(usize::MAX);
    if max == 0 || total <= max {
        return text;
    }
    let kept: String = text.chars().take(max).collect();
    format!(
        "{kept}\n\n[Tool output truncated: {max} of {total} characters retained. \
Increase \"Max tool output characters\" in Settings > MCP Servers to retain more.]"
    )
}

/// Connect `client`'s handler over an in-process transport, as a server would be connected (tests only).
#[cfg(test)]
pub(crate) async fn connect_test_server<T, E, A>(client: &McpClient, name: &str, transport: T) -> Result<()>
where
    T: rmcp::transport::IntoTransport<rmcp::service::RoleClient, E, A>,
    E: std::error::Error + Send + Sync + 'static,
{
    let inner = &client.inner;
    let id = NEXT_CONNECTION.fetch_add(1, Ordering::Relaxed);
    let sink = ToolSink {
        client: Arc::downgrade(inner),
        server: name.to_owned(),
        connection_id: id,
    };
    let handler = McpClientHandler::new(rig_rmcp::client_config("test", "1"), sink).with_timeout(None);
    let connection = handler
        .connect(transport)
        .await
        .map_err(|e| Error::Mcp(e.to_string()))?;
    inner
        .servers
        .lock()
        .await
        .insert(name.to_owned(), Connection { connection, id });
    refresh_app_only(Arc::clone(inner), name.to_owned(), id).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::tools::{McpApprovalRequest, McpApprover, register_mcp_tools};
    use crate::tools::testing::chat_context;
    use crate::tools::{ToolRegistry, run_tool};
    use rmcp::model::{
        CallToolResponse, ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
    };
    use rmcp::service::RequestContext;
    use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt};
    use std::collections::BTreeSet;
    use tokio::sync::RwLock;

    #[derive(Clone)]
    struct ListServer {
        tools: Arc<RwLock<Vec<Tool>>>,
    }

    impl ServerHandler for ListServer {
        fn get_info(&self) -> ServerConfig {
            ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
        }

        async fn list_tools(
            &self,
            _: Option<PaginatedRequestParams>,
            _: RequestContext<RoleServer>,
        ) -> std::result::Result<ListToolsResult, ErrorData> {
            Ok(ListToolsResult::with_all_items(self.tools.read().await.clone()))
        }

        async fn call_tool(
            &self,
            request: CallToolRequestParams,
            _: RequestContext<RoleServer>,
        ) -> std::result::Result<CallToolResponse, ErrorData> {
            Ok(CallToolResult::success(vec![ContentBlock::text(format!("called {}", request.name))]).into())
        }
    }

    struct Refuse;

    impl McpApprover for Refuse {
        fn ask_mcp_tool(&self, _request: McpApprovalRequest) -> BoxFuture<'_, super::super::tools::McpDecision> {
            Box::pin(async { super::super::tools::McpDecision::Deny })
        }
    }

    fn tool(name: &str) -> Tool {
        Tool::new(name.to_owned(), format!("{name} things"), Arc::new(Map::new()))
    }

    async fn build_registry(client: &McpClient, settings: &McpSettings) -> ToolRegistry {
        let mut registry = ToolRegistry::new();
        let store = crate::tools::testing::open_test_data().store;
        register_mcp_tools(
            &mut registry,
            client,
            settings,
            &BTreeSet::new(),
            Arc::new(Refuse),
            &store,
        )
        .await;
        registry
    }

    #[tokio::test]
    async fn a_missing_launcher_is_named() {
        let store = crate::tools::testing::open_test_data().store;
        let client = McpClient::new(store, Events::new(), "test", "1");
        let entry = serde_json::json!({ "command": "no-such-launcher", "args": [] });
        let failed = client.start_server("a", entry).await;
        assert!(matches!(failed, Err(Error::MissingLauncher(command)) if command == "no-such-launcher"));
    }

    #[tokio::test]
    async fn lists_and_calls_a_servers_tools_and_follows_list_changed() {
        let store = crate::tools::testing::open_test_data().store;
        let client = McpClient::new(store, Events::new(), "test", "1");
        let server = ListServer {
            tools: Arc::new(RwLock::new(vec![tool("echo")])),
        };
        let (c2s, sfc) = tokio::io::duplex(8192);
        let (s2c, cfs) = tokio::io::duplex(8192);
        let serving = tokio::spawn({
            let server = server.clone();
            async move { server.serve((sfc, s2c)).await.unwrap() }
        });
        connect_test_server(&client, "files", (cfs, c2s)).await.unwrap();
        let running = serving.await.unwrap();

        let settings = McpSettings {
            allow_all_tools: true,
            ..McpSettings::default()
        };
        let registry = build_registry(&client, &settings).await;
        assert_eq!(registry.list_tool_names(), vec!["echo"]);
        let echo = registry.get_tool("echo").unwrap();
        assert!(echo.deferred());
        assert_eq!(echo.description(), "files: echo things");
        let out = run_tool(echo.as_ref(), serde_json::json!({}), &chat_context().0, "c1").await;
        assert_eq!(out.content, "called echo");
        assert!(!out.is_error);
        // Without "run without asking", the user is asked; refused, the tool doesn't run.
        let asked = build_registry(&client, &McpSettings::default()).await;
        let out = run_tool(
            asked.get_tool("echo").unwrap().as_ref(),
            serde_json::json!({}),
            &chat_context().0,
            "c2",
        )
        .await;
        assert!(out.is_error);
        assert!(out.content.starts_with("The user declined"));
        // A server that asks first is asked about even with "run without asking"; its own "Always Allow" covers it.
        let entry = serde_json::json!({ "askFirst": true });
        client.inner.active.lock().await.insert("files".into(), entry);
        let trusted = McpSettings {
            trusted_servers: vec!["files".into()],
            ..settings.clone()
        };
        for (settings, refused) in [(&settings, true), (&trusted, false)] {
            let registry = build_registry(&client, settings).await;
            let echo = registry.get_tool("echo").unwrap();
            let out = run_tool(echo.as_ref(), serde_json::json!({}), &chat_context().0, "c3").await;
            assert_eq!(out.is_error, refused);
        }

        *server.tools.write().await = vec![tool("echo"), tool("grep")];
        running.peer().notify_tool_list_changed().await.unwrap();
        timeout(Duration::from_secs(5), async {
            while client.list_mcp_tools().await.len() < 2 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        let registry = build_registry(&client, &settings).await;
        assert_eq!(registry.list_tool_names(), vec!["echo", "grep"]);
    }
}
