//! Settings › MCP Servers' rules over `mcp_config.json`: each server as a row (its transport's facts, its URL with
//! secrets masked), the options its limits offer, one change at a time (fields the app doesn't know are kept), and the
//! JSON sheets' parsing with typed problems. Connecting and disconnecting is the caller's (`McpClient`).

use reqwest::Url;
use serde_json::{Map, Value, json};

use super::config::{McpSettings, asks_first, list_servers, parse_settings};

/// The limits' options; a saved value not among them is offered too.
pub const TOOL_TIMEOUT_OPTIONS: [u64; 5] = [10, 30, 60, 120, 300];
pub const MAX_TOOL_CALLS_OPTIONS: [u64; 5] = [3, 5, 10, 20, 50];
/// Characters; 0: no limit (last).
pub const MAX_OUTPUT_OPTIONS: [u64; 5] = [2_000, 4_000, 10_000, 40_000, 0];
/// A remote server's connect timeout, in seconds (none: the default).
pub const CONNECT_TIMEOUT_OPTIONS: [u64; 4] = [5, 10, 30, 60];

/// Endings of the query parameters whose values are secrets (`exaApiKey` too): masked wherever a URL is shown.
const SECRET_PARAMS: &[&str] = &[
    "api_key",
    "apikey",
    "key",
    "token",
    "secret",
    "password",
    "pwd",
    "auth",
    "authorization",
    "bearer",
    "access_token",
    "refresh_token",
    "client_secret",
    "private_key",
    "signature",
    "hash",
];
const MASK: &str = "******";

/// How a server is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportKind {
    Stdio,
    Http,
    Sse,
}

/// A server as its form edits it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerEntry {
    pub kind: TransportKind,
    pub command: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub url: String,
    pub headers: Vec<(String, String)>,
    /// Seconds; none: the default.
    pub timeout: Option<u64>,
    pub allow_screen_code: bool,
}

/// A server as Settings lists it: its saved entry and the facts its row shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerRow {
    pub name: String,
    pub entry: ServerEntry,
    pub active: bool,
    /// "Always allow".
    pub trusted: bool,
    /// "Run tools without asking" doesn't cover it.
    pub asks_first: bool,
    /// Its URL with secrets masked (remote servers).
    pub masked_url: Option<String>,
}

/// Settings › MCP Servers' limits and permission, with the options each offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpLimits {
    pub allow_all_tools: bool,
    pub tool_timeout_seconds: u64,
    pub tool_timeout_options: Vec<u64>,
    pub max_tool_calls: u64,
    pub max_tool_calls_options: Vec<u64>,
    pub max_output_chars: u64,
    pub max_output_options: Vec<u64>,
}

/// One change to the MCP config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpChange {
    SetAllowAllTools(bool),
    SetToolTimeout(u64),
    SetMaxToolCalls(u64),
    SetMaxOutput(u64),
    /// Adds or replaces a server; `previous` renames it from that name.
    SaveServer {
        name: String,
        previous: Option<String>,
        entry: ServerEntry,
    },
    DeleteServer(String),
    SetActive {
        name: String,
        on: bool,
    },
    SetTrusted {
        name: String,
        on: bool,
    },
}

/// Why a JSON sheet's text can't be saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonProblem {
    /// Not JSON at all, in the parser's words.
    Invalid {
        message: String,
    },
    /// Expected a JSON object (of servers, or the whole config).
    NotObject,
    /// A server entry pasted without its name around it.
    Unwrapped,
    EmptyName,
    /// `name`'s value isn't an object.
    EntryNotObject {
        name: String,
    },
    UnknownType {
        name: String,
        kind: String,
    },
    /// The whole config's `mcpServers` isn't an object.
    ServersNotObject,
}

// ── Reading ──

pub fn read_limits(config: &Value) -> McpLimits {
    let settings: McpSettings = parse_settings(config);
    let with = |options: &[u64], value: u64| {
        let mut options = options.to_vec();
        if !options.contains(&value) {
            // A saved value not offered is offered too, in order (0, no limit, last).
            options.push(value);
            options.sort_by_key(|v| if *v == 0 { u64::MAX } else { *v });
        }
        options
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let calls = settings.max_tool_calls() as u64;
    McpLimits {
        allow_all_tools: settings.allow_all_tools,
        tool_timeout_options: with(&TOOL_TIMEOUT_OPTIONS, settings.tool_call_timeout_seconds),
        tool_timeout_seconds: settings.tool_call_timeout_seconds,
        max_tool_calls_options: with(&MAX_TOOL_CALLS_OPTIONS, calls),
        max_tool_calls: calls,
        max_output_options: with(&MAX_OUTPUT_OPTIONS, settings.max_tool_output_chars),
        max_output_chars: settings.max_tool_output_chars,
    }
}

/// Every server in the config, in its order.
pub fn list_server_rows(config: &Value) -> Vec<ServerRow> {
    let trusted = parse_settings(config).trusted_servers;
    list_servers(config)
        .into_iter()
        .map(|(name, entry)| {
            let entry_value = read_entry(&entry);
            ServerRow {
                masked_url: (entry_value.kind != TransportKind::Stdio).then(|| mask_url(&entry_value.url)),
                trusted: trusted.contains(&name),
                asks_first: asks_first(&entry),
                active: entry.get("active").and_then(Value::as_bool).unwrap_or(false),
                name,
                entry: entry_value,
            }
        })
        .collect()
}

/// A saved entry as its form shows it (`url` alone means http).
pub fn read_entry(entry: &Value) -> ServerEntry {
    let pairs = |key: &str| -> Vec<(String, String)> {
        entry
            .get(key)
            .and_then(Value::as_object)
            .map(|m| {
                m.iter()
                    .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string())))
                    .collect()
            })
            .unwrap_or_default()
    };
    let text = |key: &str| entry.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    let kind = match entry.get("type").and_then(Value::as_str) {
        Some("http") => TransportKind::Http,
        Some("sse") => TransportKind::Sse,
        _ if entry.get("command").is_none() && entry.get("url").is_some() => TransportKind::Http,
        _ => TransportKind::Stdio,
    };
    ServerEntry {
        kind,
        command: text("command"),
        args: entry
            .get("args")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
            .unwrap_or_default(),
        env: pairs("env"),
        url: text("url"),
        headers: pairs("headers"),
        timeout: entry.get("timeout").and_then(Value::as_u64),
        allow_screen_code: entry.get("allowScreenCode").and_then(Value::as_bool).unwrap_or(false),
    }
}

/// A URL with its secret query values replaced by `******`; text that isn't a URL is masked after its `?`.
pub fn mask_url(url: &str) -> String {
    let Ok(mut parsed) = Url::parse(url) else {
        return url
            .split_once('?')
            .map_or_else(|| url.to_string(), |(base, _)| format!("{base}?{MASK}"));
    };
    if parsed.query().is_none() {
        return url.to_string();
    }
    let pairs: Vec<(String, String)> = parsed
        .query_pairs()
        .map(|(k, v)| {
            let name = k.to_lowercase();
            let secret = SECRET_PARAMS.iter().any(|param| name.ends_with(param));
            (k.into_owned(), if secret { MASK.to_string() } else { v.into_owned() })
        })
        .collect();
    parsed.query_pairs_mut().clear().extend_pairs(pairs);
    parsed.to_string().replace("%2A%2A%2A%2A%2A%2A", MASK)
}

/// An error's text with the query of the URL it is about hidden: errors are logged, and may repeat the URL.
pub fn mask_query(text: &str, url: &str) -> String {
    match url.split_once('?') {
        Some((_, query)) if !query.is_empty() => text.replace(query, MASK),
        _ => text.to_owned(),
    }
}

// ── Changing ──

/// Makes `change` on the config, keeping every field it isn't about. Returns the servers whose connection it affects.
pub fn apply_change(config: &mut Value, change: &McpChange) -> Vec<String> {
    let root = ensure_object(config);
    match change {
        McpChange::SetAllowAllTools(on) => set_setting(root, "allowAllTools", json!(on)),
        McpChange::SetToolTimeout(s) => set_setting(root, "toolCallTimeoutSeconds", json!(s)),
        McpChange::SetMaxToolCalls(n) => set_setting(root, "maxToolCalls", json!(n)),
        McpChange::SetMaxOutput(n) => set_setting(root, "maxToolOutputChars", json!(n)),
        McpChange::SaveServer { name, previous, entry } => {
            let servers = ensure_child(root, "mcpServers");
            let mut saved = previous
                .as_ref()
                .and_then(|old| servers.remove(old))
                .or_else(|| servers.get(name).cloned())
                .filter(Value::is_object)
                .unwrap_or_else(|| json!({ "active": true }));
            write_entry(ensure_object(&mut saved), entry);
            servers.insert(name.clone(), saved);
            // A renamed server keeps its "Always Allow"; the old name keeps none.
            if let Some(old) = previous.as_ref().filter(|old| *old != name) {
                let trusted = parse_settings(&Value::Object(root.clone()))
                    .trusted_servers
                    .contains(old);
                set_trusted(root, old, false);
                if trusted {
                    set_trusted(root, name, true);
                }
            }
            let mut affected = vec![name.clone()];
            affected.extend(previous.iter().filter(|old| *old != name).cloned());
            return affected;
        }
        McpChange::DeleteServer(name) => {
            ensure_child(root, "mcpServers").remove(name);
            set_trusted(root, name, false);
            return vec![name.clone()];
        }
        McpChange::SetActive { name, on } => {
            if let Some(entry) = ensure_child(root, "mcpServers")
                .get_mut(name)
                .and_then(Value::as_object_mut)
            {
                entry.insert("active".into(), json!(on));
            }
            return vec![name.clone()];
        }
        McpChange::SetTrusted { name, on } => set_trusted(root, name, *on),
    }
    Vec::new()
}

/// Writes the form's fields into a saved entry, keeping the fields the form doesn't edit.
fn write_entry(saved: &mut Map<String, Value>, entry: &ServerEntry) {
    let pairs = |pairs: &[(String, String)]| Value::Object(pairs.iter().map(|(k, v)| (k.clone(), json!(v))).collect());
    for key in ["type", "command", "args", "env", "url", "headers", "timeout"] {
        saved.remove(key);
    }
    match entry.kind {
        TransportKind::Stdio => {
            saved.insert("command".into(), json!(entry.command.trim()));
            saved.insert("args".into(), json!(entry.args));
            saved.insert("env".into(), pairs(&entry.env));
        }
        TransportKind::Http | TransportKind::Sse => {
            let kind = if entry.kind == TransportKind::Http {
                "http"
            } else {
                "sse"
            };
            saved.insert("type".into(), json!(kind));
            saved.insert("url".into(), json!(entry.url.trim()));
            if !entry.headers.is_empty() {
                saved.insert("headers".into(), pairs(&entry.headers));
            }
            if let Some(timeout) = entry.timeout {
                saved.insert("timeout".into(), json!(timeout));
            }
        }
    }
    if entry.allow_screen_code {
        saved.insert("allowScreenCode".into(), json!(true));
    } else {
        saved.remove("allowScreenCode");
    }
}

fn set_trusted(root: &mut Map<String, Value>, name: &str, on: bool) {
    let settings = ensure_child(root, "mcpSettings");
    let mut trusted: Vec<Value> = settings
        .get("trustedServers")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    trusted.retain(|s| s.as_str() != Some(name));
    if on {
        trusted.push(json!(name));
    }
    settings.insert("trustedServers".into(), Value::Array(trusted));
}

fn set_setting(root: &mut Map<String, Value>, key: &str, value: Value) {
    ensure_child(root, "mcpSettings").insert(key.into(), value);
}

fn ensure_object(value: &mut Value) -> &mut Map<String, Value> {
    if !value.is_object() {
        *value = Value::Object(Map::new());
    }
    match value {
        Value::Object(map) => map,
        _ => unreachable!("made an object above"),
    }
}

fn ensure_child<'a>(root: &'a mut Map<String, Value>, key: &str) -> &'a mut Map<String, Value> {
    ensure_object(root.entry(key).or_insert_with(|| json!({})))
}

// ── The JSON sheets ──

/// One server's JSON, as its sheet shows it (`{ "name": { … } }`).
pub fn write_server_json(name: &str, entry: &Value) -> String {
    serde_json::to_string_pretty(&json!({ name: entry })).unwrap_or_default()
}

/// The servers a "Paste JSON" / "Edit as JSON" sheet holds, by name, checked.
pub fn parse_servers_json(text: &str) -> Result<Map<String, Value>, JsonProblem> {
    let value: Value = serde_json::from_str(text).map_err(|e| JsonProblem::Invalid { message: e.to_string() })?;
    let servers = value.as_object().ok_or(JsonProblem::NotObject)?.clone();
    if ["command", "url", "type", "args"]
        .iter()
        .any(|k| servers.contains_key(*k))
    {
        return Err(JsonProblem::Unwrapped);
    }
    let mut checked = Map::new();
    for (name, entry) in servers {
        if name.trim().is_empty() {
            return Err(JsonProblem::EmptyName);
        }
        let mut entry = entry;
        let object = entry
            .as_object_mut()
            .ok_or_else(|| JsonProblem::EntryNotObject { name: name.clone() })?;
        match object.get("type").and_then(Value::as_str) {
            None | Some("stdio" | "http" | "sse") => {}
            Some(other) => {
                return Err(JsonProblem::UnknownType {
                    name,
                    kind: other.to_string(),
                });
            }
        }
        if object.get("type").is_none() && object.get("command").is_none() && object.contains_key("url") {
            object.insert("type".into(), json!("http"));
        }
        checked.insert(name, entry);
    }
    Ok(checked)
}

/// The whole config as "Edit all MCP servers as JSON" holds it, checked.
pub fn parse_config_json(text: &str) -> Result<Value, JsonProblem> {
    let value: Value = serde_json::from_str(text).map_err(|e| JsonProblem::Invalid { message: e.to_string() })?;
    let object = value.as_object().ok_or(JsonProblem::NotObject)?;
    if object.get("mcpServers").is_some_and(|s| !s.is_object()) {
        return Err(JsonProblem::ServersNotObject);
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    // T1: a change edits only its own fields; what the app doesn't know survives.
    #[test]
    fn changes_keep_unknown_fields() {
        let mut config = json!({
            "mcpServers": { "a": { "command": "npx", "args": ["x"], "active": true, "zzUnknown": 1 } },
            "mcpSettings": { "maxToolCalls": 10, "zzUnknown": 2 },
        });
        let entry = ServerEntry {
            kind: TransportKind::Http,
            url: "https://h.example/mcp?token=s3cret&x=1".into(),
            ..read_entry(&config["mcpServers"]["a"])
        };
        let affected = apply_change(
            &mut config,
            &McpChange::SaveServer {
                name: "b".into(),
                previous: Some("a".into()),
                entry,
            },
        );
        assert_eq!(affected, ["b", "a"]);
        apply_change(&mut config, &McpChange::SetMaxToolCalls(20));
        let b = &config["mcpServers"]["b"];
        assert_eq!(b["zzUnknown"], 1);
        assert_eq!(b["type"], "http");
        assert!(b.get("command").is_none());
        assert_eq!(config["mcpSettings"]["zzUnknown"], 2);
        assert_eq!(config["mcpSettings"]["maxToolCalls"], 20);
        let rows = list_server_rows(&config);
        assert_eq!(
            rows[0].masked_url.as_deref(),
            Some("https://h.example/mcp?token=******&x=1")
        );
    }

    // T2: the JSON sheet's problems come back typed.
    #[test]
    fn pasted_json_problems_are_typed() {
        assert!(matches!(parse_servers_json("{"), Err(JsonProblem::Invalid { .. })));
        assert_eq!(parse_servers_json(r#"{"command":"x"}"#), Err(JsonProblem::Unwrapped));
        assert_eq!(
            parse_servers_json(r#"{"s":{"type":"ws"}}"#),
            Err(JsonProblem::UnknownType {
                name: "s".into(),
                kind: "ws".into()
            })
        );
        let ok = parse_servers_json(r#"{"s":{"url":"https://x"}}"#).unwrap();
        assert_eq!(ok["s"]["type"], "http");
    }

    // T3: each limit change is read back by the settings the chat turn and the MCP client run with.
    #[test]
    fn limit_changes_reach_the_settings_chat_runs_with() {
        let mut config = json!({ "mcpServers": {}, "mcpSettings": { "zzUnknown": 1 } });
        for change in [
            McpChange::SetMaxToolCalls(20),
            McpChange::SetToolTimeout(60),
            McpChange::SetMaxOutput(0),
            McpChange::SetAllowAllTools(true),
        ] {
            apply_change(&mut config, &change);
        }
        let settings = parse_settings(&config);
        assert_eq!(settings.max_tool_calls(), 20);
        assert_eq!(settings.tool_call_timeout(), std::time::Duration::from_secs(60));
        assert_eq!(settings.max_tool_output_chars, 0);
        assert!(settings.allow_all_tools);
    }
}
