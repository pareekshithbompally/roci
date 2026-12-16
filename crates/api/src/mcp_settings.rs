//! Settings › MCP Servers: the limits, the servers with their status, one change at a time, and the JSON sheets. Every
//! change that touches a server reconfigures it: disconnected, then connected again when it is on. A server that fails
//! to start is saved off and its failure reported by name.

use roci_ai::mcp::client::ServerState;
use roci_ai::mcp::edit::{
    JsonProblem, McpChange, McpLimits, ServerRow, apply_change, list_server_rows, parse_config_json,
    parse_servers_json, read_limits, write_server_json,
};
use roci_ai::mcp::launcher::{Launcher, describe_launcher};
use serde_json::Value;

use crate::{ApiResult, Backend};

/// Settings › MCP Servers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpSettingsView {
    pub limits: McpLimits,
    pub servers: Vec<McpServerView>,
}

/// One server: its row, where it stands, and the icon it reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerView {
    pub row: ServerRow,
    pub status: McpServerStatus,
    pub icon: Option<String>,
    pub icon_dark: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpServerStatus {
    Connected,
    Connecting,
    /// On; its connection dropped and a reconnect is waiting.
    Offline,
    /// On, but not connected in this run (it failed, or the app just started).
    NotConnected,
    Off,
}

/// Servers that failed to start after a change (they were saved off).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct McpUpdate {
    pub failures: Vec<McpFailure>,
}

/// Why one server didn't start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpFailure {
    pub server: String,
    pub message: String,
    /// What to install, when the program that launches it is missing.
    pub missing: Option<Launcher>,
}

impl McpFailure {
    fn new(server: String, error: &roci_ai::Error) -> Self {
        let missing = match error {
            roci_ai::Error::MissingLauncher(command) => Some(describe_launcher(command)),
            _ => None,
        };
        Self {
            server,
            message: error.to_string(),
            missing,
        }
    }
}

/// What a JSON sheet's save did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpJsonOutcome {
    Saved(McpUpdate),
    Problem(JsonProblem),
}

impl Backend {
    /// Settings › MCP Servers.
    pub async fn get_mcp_settings(&self) -> ApiResult<McpSettingsView> {
        let client = &self.inner.mcp.client;
        let config = client.read_mcp_config().await?;
        let states = client.list_server_states().await;
        let info = client.list_server_info().await;
        let servers = list_server_rows(&config)
            .into_iter()
            .map(|row| {
                let status = match (row.active, states.get(&row.name)) {
                    (false, _) => McpServerStatus::Off,
                    (true, Some(ServerState::Connected)) => McpServerStatus::Connected,
                    (true, Some(ServerState::Connecting)) => McpServerStatus::Connecting,
                    (true, Some(ServerState::Offline)) => McpServerStatus::Offline,
                    (true, None) => McpServerStatus::NotConnected,
                };
                let reported = info.iter().find(|i| i.name == row.name);
                McpServerView {
                    status,
                    icon: reported.and_then(|i| i.icon.clone()),
                    icon_dark: reported.and_then(|i| i.icon_dark.clone()),
                    row,
                }
            })
            .collect();
        Ok(McpSettingsView {
            limits: read_limits(&config),
            servers,
        })
    }

    /// Makes one change, then reconfigures the servers it affects.
    pub async fn update_mcp(&self, change: McpChange) -> ApiResult<McpUpdate> {
        let mut config = self.inner.mcp.client.read_mcp_config().await?;
        let affected = apply_change(&mut config, &change);
        self.inner.mcp.client.save_mcp_config(&config.to_string()).await?;
        self.reconfigure_mcp(affected).await
    }

    /// One server's JSON, for its "Edit as JSON" sheet.
    pub async fn get_mcp_server_json(&self, name: String) -> ApiResult<String> {
        let config = self.inner.mcp.client.read_mcp_config().await?;
        let entry = config["mcpServers"].get(&name).cloned().unwrap_or(Value::Null);
        Ok(write_server_json(&name, &entry))
    }

    /// The whole config's JSON, for "Edit all MCP servers as JSON".
    pub async fn get_mcp_config_json(&self) -> ApiResult<String> {
        let config = self.inner.mcp.client.read_mcp_config().await?;
        Ok(serde_json::to_string_pretty(&config).unwrap_or_default())
    }

    /// Saves the servers a "Paste JSON" / per-server JSON sheet holds; `replacing` is the server being edited (its old
    /// name goes when the JSON renames it).
    pub async fn save_mcp_servers_json(&self, text: String, replacing: Option<String>) -> ApiResult<McpJsonOutcome> {
        let servers = match parse_servers_json(&text) {
            Ok(servers) => servers,
            Err(problem) => return Ok(McpJsonOutcome::Problem(problem)),
        };
        let mut config = self.inner.mcp.client.read_mcp_config().await?;
        let mut affected: Vec<String> = servers.keys().cloned().collect();
        if let Some(list) = config["mcpServers"].as_object_mut() {
            if let Some(old) = replacing.filter(|old| !servers.contains_key(old)) {
                list.remove(&old);
                affected.push(old);
            }
            for (name, entry) in servers {
                list.insert(name, entry);
            }
        }
        self.inner.mcp.client.save_mcp_config(&config.to_string()).await?;
        Ok(McpJsonOutcome::Saved(self.reconfigure_mcp(affected).await?))
    }

    /// Saves the whole config from its JSON sheet; every server that changed is reconfigured.
    pub async fn save_mcp_config_json(&self, text: String) -> ApiResult<McpJsonOutcome> {
        let new = match parse_config_json(&text) {
            Ok(config) => config,
            Err(problem) => return Ok(McpJsonOutcome::Problem(problem)),
        };
        let old = self.inner.mcp.client.read_mcp_config().await?;
        let names = |config: &Value| -> Vec<(String, Value)> {
            config["mcpServers"]
                .as_object()
                .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                .unwrap_or_default()
        };
        let (before, after) = (names(&old), names(&new));
        let mut affected: Vec<String> = after
            .iter()
            .filter(|(name, entry)| !before.iter().any(|(n, e)| n == name && e == entry))
            .map(|(name, _)| name.clone())
            .collect();
        affected.extend(
            before
                .iter()
                .filter(|(name, _)| !after.iter().any(|(n, _)| n == name))
                .map(|(name, _)| name.clone()),
        );
        self.inner.mcp.client.save_mcp_config(&new.to_string()).await?;
        Ok(McpJsonOutcome::Saved(self.reconfigure_mcp(affected).await?))
    }

    /// Disconnects each affected server, then connects the ones on; a failure saves it off and is reported.
    async fn reconfigure_mcp(&self, names: Vec<String>) -> ApiResult<McpUpdate> {
        let client = &self.inner.mcp.client;
        let config = client.read_mcp_config().await?;
        let mut update = McpUpdate::default();
        for name in names {
            client.stop_server(&name).await;
            let Some(entry) = config["mcpServers"].get(&name).cloned() else {
                continue;
            };
            if !entry.get("active").and_then(Value::as_bool).unwrap_or(false) {
                continue;
            }
            if let Err(error) = client.start_server(&name, entry).await {
                let mut off = client.read_mcp_config().await?;
                apply_change(
                    &mut off,
                    &McpChange::SetActive {
                        name: name.clone(),
                        on: false,
                    },
                );
                client.save_mcp_config(&off.to_string()).await?;
                update.failures.push(McpFailure::new(name, &error));
            }
        }
        Ok(update)
    }
}
