//! `mcp_config.json`: the one file every MCP setting lives in, under the app's data folder (the same file, the same
//! format the app always wrote).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::{Engine, engine::general_purpose::STANDARD};
use roci_core::secrets::Secrets;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::{Error, Result};

pub const CONFIG_FILE: &str = "mcp_config.json";

/// The parts of a server's entry whose values may be keys: encrypted in the file, as is a `url` with a query.
const SECRET_FIELDS: [&str; 2] = ["env", "headers"];
/// Marks an encrypted value; one without it is plain (typed into the file by hand) until the next save.
const SEALED_PREFIX: &str = "sealed:";

/// Starter servers in a new `mcp_config.json`: off until enabled, none needs a key, versions pinned.
#[cfg(not(target_os = "ios"))]
const STARTER_SERVERS: &str = r#"{
    "Exa": { "type": "http", "url": "https://mcp.exa.ai/mcp", "active": false },
    "Fetch": { "command": "uvx", "args": ["mcp-server-fetch@2026.12.11"], "env": {}, "active": false },
    "DuckDuckGo": { "command": "uvx", "args": ["duckduckgo-mcp-server@0.7.0"], "env": {}, "active": false },
    "Browser Use": {
      "command": "uvx", "args": ["browser-use@1.0.12", "--mcp"], "env": { "ANONYMIZED_TELEMETRY": "false" },
      "askFirst": true, "toolTimeoutSeconds": 60, "active": false
    },
    "Desktop Commander": {
      "command": "npx", "args": ["-y", "@wonderwhy-er/desktop-commander@0.3.6"],
      "env": { "DESKTOP_COMMANDER_DISABLE_TELEMETRY": "true" }, "askFirst": true, "active": false
    }
  }"#;
#[cfg(target_os = "ios")]
const STARTER_SERVERS: &str = "{}";

/// Runtime settings a new `mcp_config.json` starts with.
const STARTER_SETTINGS: &str = r#"{
    "toolCallTimeoutSeconds": 30,
    "maxToolOutputChars": 40000,
    "baseRestartDelayMs": 1000,
    "maxRestartDelayMs": 30000,
    "backoffMultiplier": 2.0,
    "allowAllTools": false,
    "trustedServers": []
  }"#;

/// Tool calls per chat turn when the file doesn't say (the agent's own default).
const DEFAULT_MAX_TOOL_CALLS: f64 = 10.0;
/// The fewest tool calls per turn, however the file was edited.
const MIN_TOOL_CALLS: f64 = 1.0;

/// The first `mcp_config.json` on this device.
fn default_config() -> String {
    format!("{{\n  \"mcpServers\": {STARTER_SERVERS},\n  \"mcpSettings\": {STARTER_SETTINGS}\n}}\n")
}

/// Settings › MCP: the runtime limits, and the tool permissions. Missing fields take their defaults; a field of the
/// wrong type makes the whole section its defaults. The file's keys are camelCase, as the app always wrote them.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct McpSettings {
    pub tool_call_timeout_seconds: u64,
    /// How long a tool call waits for the user to allow it before it is denied.
    pub approval_timeout_seconds: u64,
    /// Per-result character cap; `0` disables it.
    pub max_tool_output_chars: u64,
    /// Tool calls per chat turn; once reached, chat answers without tools. Counts every chat tool, not only MCP.
    pub max_tool_calls: f64,
    pub base_restart_delay_ms: u64,
    pub max_restart_delay_ms: u64,
    pub backoff_multiplier: f64,
    /// Run every MCP tool without asking.
    pub allow_all_tools: bool,
    /// Servers whose tools run without asking ("Always allow").
    pub trusted_servers: Vec<String>,
}

impl Default for McpSettings {
    fn default() -> Self {
        Self {
            tool_call_timeout_seconds: 30,
            approval_timeout_seconds: 120,
            max_tool_output_chars: 40_000,
            max_tool_calls: DEFAULT_MAX_TOOL_CALLS,
            base_restart_delay_ms: 1_000,
            max_restart_delay_ms: 30_000,
            backoff_multiplier: 2.0,
            allow_all_tools: false,
            trusted_servers: Vec::new(),
        }
    }
}

impl McpSettings {
    /// At least one second, so a `0` never makes every call time out.
    pub fn tool_call_timeout(&self) -> Duration {
        Duration::from_secs(self.tool_call_timeout_seconds.max(1))
    }

    /// At least one second, as the call's own timeout.
    pub fn approval_timeout(&self) -> Duration {
        Duration::from_secs(self.approval_timeout_seconds.max(1))
    }

    /// Backoff before reconnect attempt `failures` (1-based), capped.
    pub fn restart_delay(&self, failures: u32) -> Duration {
        let exponent = i32::try_from(failures.saturating_sub(1)).unwrap_or(i32::MAX);
        #[allow(clippy::cast_precision_loss)]
        let delay = self.base_restart_delay_ms as f64 * self.backoff_multiplier.powi(exponent);
        // A negative or NaN delay is zero; a huge one saturates, then the cap applies.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let delay = delay as u64;
        Duration::from_millis(delay.min(self.max_restart_delay_ms))
    }

    /// Tool calls per turn: a whole number of at least one, however the file was edited.
    pub fn max_tool_calls(&self) -> usize {
        let calls = self.max_tool_calls.floor().max(MIN_TOOL_CALLS);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let calls = calls as usize;
        calls
    }
}

/// How to reach one server, parsed from its `mcpServers` entry.
#[derive(Debug, Clone, PartialEq)]
pub enum Transport {
    /// A program we launch (the Mac only; iPhone and iPad report it as unsupported).
    Stdio {
        command: String,
        args: Vec<String>,
        env: Vec<(String, String)>,
    },
    Http {
        url: String,
        headers: Vec<(String, String)>,
        timeout: Option<Duration>,
    },
}

/// Parse one server entry; `http` and deprecated `sse` both connect over Streamable HTTP.
pub fn parse_transport(entry: &Value) -> Option<Transport> {
    let obj = entry.as_object()?;
    match obj.get("type").and_then(Value::as_str) {
        Some("http" | "sse") => Some(Transport::Http {
            url: obj.get("url")?.as_str()?.to_string(),
            headers: string_pairs(obj.get("headers")),
            timeout: obj.get("timeout").and_then(Value::as_u64).map(Duration::from_secs),
        }),
        _ => Some(Transport::Stdio {
            command: obj.get("command")?.as_str()?.to_string(),
            args: obj
                .get("args")?
                .as_array()?
                .iter()
                .filter_map(|arg| arg.as_str().map(String::from))
                .collect(),
            env: string_pairs(obj.get("env")),
        }),
    }
}

fn string_pairs(value: Option<&Value>) -> Vec<(String, String)> {
    value
        .and_then(Value::as_object)
        .map(|map| {
            map.iter()
                .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

pub fn is_active(entry: &Value) -> bool {
    entry.get("active").and_then(Value::as_bool).unwrap_or(false)
}

/// The server can act on this Mac: "Run tools without asking" doesn't cover it, only its own "Always Allow" does.
pub fn asks_first(entry: &Value) -> bool {
    entry.get("askFirst").and_then(Value::as_bool).unwrap_or(false)
}

/// The least time this server's tool calls get, whatever the Limits say; zero when its entry sets none.
pub fn read_tool_timeout(entry: &Value) -> Duration {
    Duration::from_secs(
        entry
            .get("toolTimeoutSeconds")
            .and_then(Value::as_u64)
            .unwrap_or_default(),
    )
}

pub fn parse_settings(config: &Value) -> McpSettings {
    config
        .get("mcpSettings")
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or_default()
}

/// The `mcpServers` section, by name.
pub fn list_servers(config: &Value) -> Map<String, Value> {
    config
        .get("mcpServers")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// `<app data>/mcp_config.json`, its folder created.
fn config_path(app_data: &Path) -> Result<PathBuf> {
    fs::create_dir_all(app_data).map_err(|e| Error::Mcp(format!("Failed to create app data dir: {e}")))?;
    Ok(app_data.join(CONFIG_FILE))
}

/// Read the config, its keys decrypted, writing defaults on first use; an unparsable file is an error, never replaced.
pub fn read_mcp_config(app_data: &Path, secrets: &Secrets) -> Result<Value> {
    let path = config_path(app_data)?;
    if !path.exists() {
        fs::write(&path, default_config()).map_err(|e| Error::Mcp(format!("Failed to create MCP config: {e}")))?;
    }
    let body = fs::read_to_string(&path).map_err(|e| Error::Mcp(e.to_string()))?;
    let mut value: Value =
        serde_json::from_str(&body).map_err(|e| Error::Mcp(format!("Failed to parse {CONFIG_FILE}: {e}")))?;
    ensure_sections(&mut value)?;
    change_secrets(&mut value, |text| Ok(open_value(secrets, text)))?;
    Ok(value)
}

/// Validate and persist a whole config (the JSON text Settings sends), its keys encrypted. Does not start or stop servers.
pub fn save_mcp_config(app_data: &Path, secrets: &Secrets, payload: &str) -> Result<Value> {
    let mut value: Value =
        serde_json::from_str(payload).map_err(|e| Error::InvalidInput(format!("Invalid MCP config payload: {e}")))?;
    ensure_sections(&mut value)?;
    let mut sealed = value.clone();
    change_secrets(&mut sealed, |text| seal_value(secrets, text))?;
    let pretty = serde_json::to_string_pretty(&sealed).map_err(|e| Error::Mcp(e.to_string()))?;
    fs::write(config_path(app_data)?, pretty).map_err(|e| Error::Mcp(format!("Failed to write MCP config: {e}")))?;
    Ok(value)
}

/// Replaces every server's secret values (`SECRET_FIELDS`, a `url` with a query) with what `change` makes of them.
fn change_secrets(config: &mut Value, change: impl Fn(&str) -> Result<String>) -> Result<()> {
    let servers = config.get_mut("mcpServers").and_then(Value::as_object_mut);
    let values = servers
        .into_iter()
        .flat_map(|servers| servers.values_mut())
        .filter_map(Value::as_object_mut)
        .flat_map(|entry| entry.iter_mut())
        .flat_map(|(field, value)| list_secret_values(field, value));
    for value in values {
        if let Value::String(text) = value {
            *text = change(text)?;
        }
    }
    Ok(())
}

/// The values in one field of a server's entry that may be keys.
fn list_secret_values<'a>(field: &str, value: &'a mut Value) -> Vec<&'a mut Value> {
    let is_secret_url = field == "url"
        && value
            .as_str()
            .is_some_and(|url| url.contains('?') || url.starts_with(SEALED_PREFIX));
    if is_secret_url {
        return vec![value];
    }
    if !SECRET_FIELDS.contains(&field) {
        return Vec::new();
    }
    value
        .as_object_mut()
        .map(|pairs| pairs.values_mut().collect())
        .unwrap_or_default()
}

fn seal_value(secrets: &Secrets, text: &str) -> Result<String> {
    if text.is_empty() || text.starts_with(SEALED_PREFIX) {
        return Ok(text.to_owned());
    }
    Ok(format!("{SEALED_PREFIX}{}", STANDARD.encode(secrets.seal_key(text)?)))
}

/// A value that can't be decrypted stays as it is, so a save never loses it.
fn open_value(secrets: &Secrets, text: &str) -> String {
    let Some(encoded) = text.strip_prefix(SEALED_PREFIX) else {
        return text.to_owned();
    };
    let opened = STANDARD
        .decode(encoded)
        .map_err(|e| e.to_string())
        .and_then(|sealed| secrets.open_key(&sealed).map_err(|e| e.to_string()));
    opened.unwrap_or_else(|e| {
        tracing::warn!("an MCP server's key is unreadable: {e}");
        text.to_owned()
    })
}

fn ensure_sections(value: &mut Value) -> Result<()> {
    let obj = value
        .as_object_mut()
        .ok_or_else(|| Error::InvalidInput("MCP config must be a JSON object".into()))?;
    obj.entry("mcpServers").or_insert_with(|| json!({}));
    obj.entry("mcpSettings").or_insert_with(|| json!({}));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starter_servers_are_usable_and_off() {
        let config: Value = serde_json::from_str(&default_config()).unwrap();
        let servers = list_servers(&config);
        assert!(!servers.is_empty());
        for (name, entry) in &servers {
            assert!(!is_active(entry), "{name}");
            assert!(parse_transport(entry).is_some(), "{name}");
        }
    }

    #[test]
    fn keys_are_encrypted_in_the_file_and_plain_ones_still_read() {
        let dir = tempfile::tempdir().unwrap();
        let secrets = Secrets::from_key([7; 32]);
        let config = json!({
            "mcpServers": { "a": { "type": "http", "url": "https://h?k=s3cret", "headers": { "x-api-key": "s3cret" } } },
            "mcpSettings": {},
        });
        let path = dir.path().join(CONFIG_FILE);
        fs::write(&path, config.to_string()).unwrap();
        assert_eq!(read_mcp_config(dir.path(), &secrets).unwrap(), config);

        save_mcp_config(dir.path(), &secrets, &config.to_string()).unwrap();
        assert!(!fs::read_to_string(&path).unwrap().contains("s3cret"));
        assert_eq!(read_mcp_config(dir.path(), &secrets).unwrap(), config);

        // Under another key it can't be read; saving it back keeps it.
        let other = Secrets::from_key([8; 32]);
        let unread = read_mcp_config(dir.path(), &other).unwrap();
        save_mcp_config(dir.path(), &other, &unread.to_string()).unwrap();
        assert_eq!(read_mcp_config(dir.path(), &secrets).unwrap(), config);
    }
}
