//! Our server's entry in coding agents' configs: Claude Code and Codex through their CLIs, OpenCode by editing its
//! `opencode.json` (both its v1 and v2 layouts).
//!
//! Nothing here writes unless asked: [`CodingAgents::register_agent`] and [`CodingAgents::unregister_agent`] are the only
//! calls that change a config (a Settings action), and reading a status never writes.
//!
//! - **Ours** means the entry under our server name launches exactly what we write: our command with the relay
//!   argument. Unregistering removes only an entry that is ours; one the user changed (another command or arguments) is
//!   reported and left as it is. Registering over an entry that isn't ours happens only when the caller asks to replace
//!   it (fixing an outdated registration).
//! - Before every change, the config file (when it exists) is copied beside it as `<file>.bak-<unix ms>` and left there;
//!   for the CLIs, the exact commands run are reported.
//! - Unregistering OpenCode removes our entry and, when what remains equals a backup's content, writes that backup's
//!   bytes back, so a register then unregister leaves the file byte for byte as it was.

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use futures::future::BoxFuture;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use tokio::process::Command;
use tokio::time::timeout;

use super::RELAY_ARG;
use super::shell_path::login_path;
use crate::{Error, Result};

const CLI_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentId {
    ClaudeCode,
    Codex,
    Opencode,
}

pub const AGENTS: [AgentId; 3] = [AgentId::ClaudeCode, AgentId::Codex, AgentId::Opencode];

/// Whether the agent's config has our entry, and whether it is exactly ours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Registration {
    None,
    Current,
    /// An entry under our name that launches something else (an app that moved, another build, or the user's edit):
    /// replace it to fix.
    Outdated,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct AgentStatus {
    pub id: AgentId,
    pub installed: bool,
    pub registration: Registration,
    /// The config file read (and, for OpenCode, written).
    pub config_path: String,
    /// The config couldn't be read; it won't be edited.
    pub problem: Option<String>,
}

impl AgentStatus {
    /// The app can be added to it: installed, and its config readable.
    pub fn is_available(&self) -> bool {
        self.installed && self.problem.is_none()
    }
}

/// What one register or unregister did.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct RegistrationReport {
    pub status: AgentStatus,
    /// Backups written before the change, kept beside the config.
    pub backups: Vec<String>,
    /// The commands run, each the program then its arguments exactly as passed.
    pub commands_run: Vec<Vec<String>>,
}

/// What agents' configs launch (docs/adr/0012: the names are given, never written here).
#[derive(Debug, Clone)]
pub struct AgentIdentity {
    /// The app's name as the user knows it, in messages.
    pub app_name: String,
    /// Our entry's name in every agent's config.
    pub server_name: String,
    /// The app binary agents launch with the relay argument.
    pub command: String,
}

/// Finds and runs the agents' CLIs. [`LoginShellRunner`] runs the real ones.
pub trait CommandRunner: Send + Sync {
    /// `name` on the user's PATH, when installed.
    fn find_program<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Option<PathBuf>>;
    /// Runs `name` with `args`; its stdout, or an error with what it said.
    fn run_program<'a>(&'a self, name: &'a str, args: &'a [String]) -> BoxFuture<'a, Result<String>>;
}

/// Runs CLIs from the home folder (no project scope) with the login-shell PATH (apps launched from Finder don't inherit
/// it).
pub struct LoginShellRunner {
    pub home: PathBuf,
}

impl CommandRunner for LoginShellRunner {
    fn find_program<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Option<PathBuf>> {
        Box::pin(find_cli(name))
    }

    fn run_program<'a>(&'a self, name: &'a str, args: &'a [String]) -> BoxFuture<'a, Result<String>> {
        Box::pin(async move {
            let program = find_cli(name)
                .await
                .ok_or_else(|| Error::Mcp(format!("{name} isn't on your PATH")))?;
            let mut command = Command::new(program);
            command.args(args).stdin(Stdio::null()).kill_on_drop(true);
            if let Some(path) = login_path().await {
                command.env("PATH", path);
            }
            command.current_dir(&self.home);
            let out = timeout(CLI_TIMEOUT, command.output())
                .await
                .map_err(|_| Error::Mcp(format!("{name} didn't answer in time")))?
                .map_err(|e| Error::Mcp(format!("couldn't run {name}: {e}")))?;
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if out.status.success() {
                return Ok(stdout);
            }
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(Error::Mcp(format!(
                "{name} {}: {}",
                args.join(" "),
                if stderr.is_empty() { stdout } else { stderr }
            )))
        })
    }
}

/// `name` on the user's login-shell PATH.
async fn find_cli(name: &str) -> Option<PathBuf> {
    let path = login_path().await.or_else(|| std::env::var("PATH").ok())?;
    path.split(':')
        .map(|dir| Path::new(dir).join(name))
        .find(|p| is_executable(p))
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// An entry under our name: what it launches.
#[derive(Debug, Clone, PartialEq)]
struct Entry {
    command: Option<String>,
    args: Vec<String>,
}

/// The coding agents' registrations, for one user's home folder.
pub struct CodingAgents {
    home: PathBuf,
    identity: AgentIdentity,
    runner: Arc<dyn CommandRunner>,
}

impl CodingAgents {
    pub fn new(home: PathBuf, identity: AgentIdentity, runner: Arc<dyn CommandRunner>) -> Self {
        Self { home, identity, runner }
    }

    /// What another agent's config needs to launch us (Settings › manual setup): the entry's name, the command and its
    /// arguments.
    pub fn get_manual_command(&self) -> (String, String, Vec<String>) {
        (
            self.identity.server_name.clone(),
            self.identity.command.clone(),
            vec![RELAY_ARG.to_string()],
        )
    }

    // ── Status (reads only) ──

    pub async fn list_agent_statuses(&self) -> Vec<AgentStatus> {
        let mut statuses = Vec::with_capacity(AGENTS.len());
        for id in AGENTS {
            statuses.push(self.get_agent_status(id).await);
        }
        statuses
    }

    pub async fn get_agent_status(&self, id: AgentId) -> AgentStatus {
        let installed = self.is_installed(id).await;
        let path = self.config_path(id);
        let (registration, problem) = match path
            .as_ref()
            .map_err(Error::to_string)
            .and_then(|p| self.read_entry(id, p).map_err(|e| e.to_string()))
        {
            Ok(None) => (Registration::None, None),
            Ok(Some(entry)) if self.is_ours(&entry) => (Registration::Current, None),
            Ok(Some(_)) => (Registration::Outdated, None),
            Err(e) => (Registration::None, Some(e)),
        };
        AgentStatus {
            id,
            installed,
            registration,
            config_path: path.map(|p| p.display().to_string()).unwrap_or_default(),
            problem,
        }
    }

    async fn is_installed(&self, id: AgentId) -> bool {
        match id {
            AgentId::ClaudeCode => self.runner.find_program("claude").await.is_some(),
            AgentId::Codex => self.runner.find_program("codex").await.is_some(),
            AgentId::Opencode => {
                self.runner.find_program("opencode").await.is_some() || self.home.join(".config/opencode").is_dir()
            }
        }
    }

    fn config_path(&self, id: AgentId) -> Result<PathBuf> {
        match id {
            AgentId::ClaudeCode => Ok(self.home.join(".claude.json")),
            AgentId::Codex => Ok(self.home.join(".codex/config.toml")),
            AgentId::Opencode => self.opencode_config_path(),
        }
    }

    /// `opencode.json`; an `opencode.jsonc` (comments) is never rewritten.
    fn opencode_config_path(&self) -> Result<PathBuf> {
        let json = self.home.join(".config/opencode/opencode.json");
        let jsonc = json.with_extension("jsonc");
        if !json.exists() && jsonc.exists() {
            return Err(Error::InvalidInput(format!(
                "{} has comments, so {app} won't edit it. Add {app} by hand.",
                jsonc.display(),
                app = self.identity.app_name
            )));
        }
        Ok(json)
    }

    /// Launches exactly what we write: our command, then the relay argument.
    fn is_ours(&self, entry: &Entry) -> bool {
        entry.command.as_deref() == Some(self.identity.command.as_str()) && entry.args == [RELAY_ARG]
    }

    /// The agent's entry under our name, if it has one.
    fn read_entry(&self, id: AgentId, path: &Path) -> Result<Option<Entry>> {
        let name = self.identity.server_name.as_str();
        if id == AgentId::Codex {
            return read_codex_entry(path, name);
        }
        let Some(root) = read_json_object(path, &self.identity.app_name)? else {
            return Ok(None);
        };
        Ok(match id {
            AgentId::Opencode => opencode_entry(&root, name).map(opencode_launch),
            // Claude Code (`~/.claude.json`, user scope)
            _ => root.get("mcpServers").and_then(|s| s.get(name)).map(|entry| Entry {
                command: entry.get("command").and_then(Value::as_str).map(str::to_string),
                args: string_list(entry.get("args")),
            }),
        })
    }

    // ── Register / unregister (the only writes) ──

    /// Add our entry to one agent's config. An entry under our name that isn't ours is replaced only when
    /// `replace_existing` (the user fixing an outdated registration); otherwise it is reported and left alone.
    pub async fn register_agent(&self, id: AgentId, replace_existing: bool) -> Result<RegistrationReport> {
        let path = self.config_path(id)?;
        let existing = self.read_entry(id, &path)?;
        let mut backups = Vec::new();
        let mut commands_run = Vec::new();
        match &existing {
            Some(entry) if self.is_ours(entry) => {
                return Ok(self.report(id, backups, commands_run).await);
            }
            Some(entry) if !replace_existing => {
                return Err(Error::InvalidInput(format!(
                    "{} already has a \"{}\" entry that launches {}, not this copy of {}; it was left untouched.",
                    path.display(),
                    self.identity.server_name,
                    entry.command.as_deref().unwrap_or("something else"),
                    self.identity.app_name
                )));
            }
            _ => {}
        }
        let command = self.registrable_command()?;
        let name = self.identity.server_name.clone();
        backups.extend(backup_file(&path)?);
        match id {
            AgentId::ClaudeCode => {
                if existing.is_some() {
                    self.run_cli(
                        "claude",
                        &["mcp", "remove", "--scope", "user", &name],
                        &mut commands_run,
                    )
                    .await?;
                }
                self.run_cli(
                    "claude",
                    &["mcp", "add", "--scope", "user", &name, "--", &command, RELAY_ARG],
                    &mut commands_run,
                )
                .await?;
            }
            AgentId::Codex => {
                if existing.is_some() {
                    self.run_cli("codex", &["mcp", "remove", &name], &mut commands_run)
                        .await?;
                }
                self.run_cli(
                    "codex",
                    &["mcp", "add", &name, "--", &command, RELAY_ARG],
                    &mut commands_run,
                )
                .await?;
            }
            AgentId::Opencode => {
                let nested = self.opencode_nests_servers(&path).await?;
                let app = self.identity.app_name.clone();
                edit_json(&path, &app, |root| {
                    let mcp = object_at(root, "mcp", &app)?;
                    // Replacing: the old entry goes from whichever layout holds it.
                    mcp.shift_remove(&name);
                    if let Some(Value::Object(servers)) = mcp.get_mut("servers") {
                        servers.shift_remove(&name);
                    }
                    let servers = if nested { object_at(mcp, "servers", &app)? } else { mcp };
                    servers.insert(
                        name.clone(),
                        json!({ "type": "local", "command": [command, RELAY_ARG] }),
                    );
                    Ok(())
                })?;
            }
        }
        Ok(self.report(id, backups, commands_run).await)
    }

    /// Remove our entry from one agent's config. Only an entry that is ours is removed; one the user changed is reported
    /// and left as it is.
    pub async fn unregister_agent(&self, id: AgentId) -> Result<RegistrationReport> {
        let path = self.config_path(id)?;
        let mut backups = Vec::new();
        let mut commands_run = Vec::new();
        let Some(entry) = self.read_entry(id, &path)? else {
            return Ok(self.report(id, backups, commands_run).await);
        };
        let name = self.identity.server_name.clone();
        if !self.is_ours(&entry) {
            return Err(Error::InvalidInput(format!(
                "The \"{name}\" entry in {} launches {}, not what {} wrote; it was left untouched.",
                path.display(),
                entry.command.as_deref().unwrap_or("something else"),
                self.identity.app_name
            )));
        }
        backups.extend(backup_file(&path)?);
        match id {
            AgentId::ClaudeCode => {
                self.run_cli(
                    "claude",
                    &["mcp", "remove", "--scope", "user", &name],
                    &mut commands_run,
                )
                .await?;
            }
            AgentId::Codex => {
                self.run_cli("codex", &["mcp", "remove", &name], &mut commands_run)
                    .await?;
            }
            AgentId::Opencode => {
                let app = self.identity.app_name.clone();
                let target = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
                let mut root = read_json_object(&target, &app)?.unwrap_or_default();
                let mcp = object_at(&mut root, "mcp", &app)?;
                if mcp.get(&name).map(opencode_launch).is_some_and(|e| self.is_ours(&e)) {
                    mcp.shift_remove(&name);
                }
                if let Some(Value::Object(servers)) = mcp.get_mut("servers")
                    && servers
                        .get(&name)
                        .map(opencode_launch)
                        .is_some_and(|e| self.is_ours(&e))
                {
                    servers.shift_remove(&name);
                }
                let root = Value::Object(root);
                // What remains is exactly a backup: put its bytes back (formatting and all).
                let text = match find_equal_backup(&target, &root) {
                    Some(bytes) => bytes,
                    None => serde_json::to_string_pretty(&root)? + "\n",
                };
                write_atomic(&target, &text)?;
            }
        }
        Ok(self.report(id, backups, commands_run).await)
    }

    async fn report(&self, id: AgentId, backups: Vec<PathBuf>, commands_run: Vec<Vec<String>>) -> RegistrationReport {
        RegistrationReport {
            status: self.get_agent_status(id).await,
            backups: backups.iter().map(|p| p.display().to_string()).collect(),
            commands_run,
        }
    }

    async fn run_cli(&self, name: &str, args: &[&str], commands_run: &mut Vec<Vec<String>>) -> Result<()> {
        let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        let mut command = vec![name.to_owned()];
        command.extend(args.iter().cloned());
        commands_run.push(command);
        self.runner.run_program(name, &args).await.map(|_| ())
    }

    /// Our command, refused when macOS runs it from a randomized translocation path (Downloads, disk image).
    fn registrable_command(&self) -> Result<String> {
        let command = &self.identity.command;
        if command.contains("/AppTranslocation/") || command.starts_with("/Volumes/") {
            return Err(Error::InvalidInput(format!(
                "Move {app} to your Applications folder and open it from there, then add it.",
                app = self.identity.app_name
            )));
        }
        Ok(command.clone())
    }

    /// Follow the file's existing layout; with none yet, ask OpenCode its version.
    async fn opencode_nests_servers(&self, path: &Path) -> Result<bool> {
        let root = read_json_object(path, &self.identity.app_name)?.unwrap_or_default();
        match root.get("mcp").and_then(Value::as_object) {
            Some(mcp) if mcp.contains_key("servers") => Ok(true),
            Some(mcp) if !mcp.is_empty() => Ok(false),
            _ => Ok(self.opencode_major_version().await.is_none_or(|major| major >= 2)),
        }
    }

    async fn opencode_major_version(&self) -> Option<u32> {
        let out = self
            .runner
            .run_program("opencode", &["--version".to_owned()])
            .await
            .ok()?;
        let version = out.split_whitespace().last()?.trim_start_matches('v');
        version.split('.').next()?.parse().ok()
    }
}

fn string_list(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default()
}

/// OpenCode launches `command[0]` with the rest as arguments.
fn opencode_launch(entry: &Value) -> Entry {
    let mut parts = string_list(entry.get("command"));
    let command = (!parts.is_empty()).then(|| parts.remove(0));
    Entry { command, args: parts }
}

fn read_codex_entry(path: &Path, name: &str) -> Result<Option<Entry>> {
    let Some(text) = read_optional(path)? else {
        return Ok(None);
    };
    let table: toml::Table = text
        .parse()
        .map_err(|e| Error::InvalidInput(format!("{} isn't valid TOML: {e}", path.display())))?;
    let Some(entry) = table.get("mcp_servers").and_then(|s| s.get(name)) else {
        return Ok(None);
    };
    Ok(Some(Entry {
        command: entry.get("command").and_then(toml::Value::as_str).map(str::to_string),
        args: entry
            .get("args")
            .and_then(toml::Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(toml::Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
    }))
}

/// OpenCode 2 nests servers under `mcp.servers`; OpenCode 1 puts them under `mcp`.
fn opencode_entry<'a>(root: &'a Map<String, Value>, name: &str) -> Option<&'a Value> {
    let mcp = root.get("mcp")?;
    mcp.get("servers").and_then(|s| s.get(name)).or_else(|| mcp.get(name))
}

// ── Files ──

fn read_optional(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::Mcp(format!("couldn't read {}: {e}", path.display()))),
    }
}

/// The file's top-level object; `None` when the file doesn't exist or is empty.
fn read_json_object(path: &Path, app: &str) -> Result<Option<Map<String, Value>>> {
    let Some(text) = read_optional(path)? else {
        return Ok(None);
    };
    if text.trim().is_empty() {
        return Ok(None);
    }
    match serde_json::from_str(&text) {
        Ok(Value::Object(map)) => Ok(Some(map)),
        Ok(_) => Err(Error::InvalidInput(format!(
            "{} isn't a JSON object, so {app} left it untouched.",
            path.display()
        ))),
        Err(_) => Err(Error::InvalidInput(format!(
            "{} isn't plain JSON (it may have comments), so {app} left it untouched. Add {app} by hand.",
            path.display()
        ))),
    }
}

/// The object at `key`, created when absent; an error when `key` holds something else.
fn object_at<'a>(map: &'a mut Map<String, Value>, key: &str, app: &str) -> Result<&'a mut Map<String, Value>> {
    map.entry(key)
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or_else(|| Error::InvalidInput(format!("\"{key}\" isn't an object, so {app} left the file untouched.")))
}

/// Read, change only what `edit` changes, write atomically; a symlinked config is edited at its target.
fn edit_json(path: &Path, app: &str, edit: impl FnOnce(&mut Map<String, Value>) -> Result<()>) -> Result<()> {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mut root = read_json_object(&target, app)?.unwrap_or_default();
    edit(&mut root)?;
    let text = serde_json::to_string_pretty(&Value::Object(root))? + "\n";
    write_atomic(&target, &text)
}

/// Copy the config (at its symlink's target) beside it as `<file>.bak-<unix ms>`, before a change; none when there is
/// no file yet.
fn backup_file(path: &Path) -> Result<Option<PathBuf>> {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if !target.is_file() {
        return Ok(None);
    }
    let mut at = roci_core::now_ms();
    let mut backup = backup_path(&target, at);
    // Two changes in one millisecond: the later backup takes the next free name.
    while backup.exists() {
        at += 1;
        backup = backup_path(&target, at);
    }
    fs::copy(&target, &backup).map_err(|e| Error::Mcp(format!("couldn't back up {}: {e}", target.display())))?;
    Ok(Some(backup))
}

fn backup_path(target: &Path, at: i64) -> PathBuf {
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".bak-{at}"));
    target.with_file_name(name)
}

/// The newest backup of `target` whose JSON equals `root`, as its exact text.
fn find_equal_backup(target: &Path, root: &Value) -> Option<String> {
    let dir = target.parent()?;
    let prefix = format!("{}.bak-", target.file_name()?.to_string_lossy());
    let mut backups: Vec<(i64, PathBuf)> = fs::read_dir(dir)
        .ok()?
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let at = path.file_name()?.to_str()?.strip_prefix(&prefix)?.parse().ok()?;
            Some((at, path))
        })
        .collect();
    backups.sort_by_key(|b| std::cmp::Reverse(b.0));
    backups.into_iter().find_map(|(_, path)| {
        let text = fs::read_to_string(&path).ok()?;
        let value: Value = serde_json::from_str(&text).ok()?;
        (value == *root).then_some(text)
    })
}

/// Write beside the file, keep its permissions, then rename over it, so a crash never leaves half a file.
fn write_atomic(path: &Path, text: &str) -> Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| Error::InvalidInput("config path has no folder".into()))?;
    fs::create_dir_all(dir).map_err(|e| Error::Mcp(format!("create {}: {e}", dir.display())))?;
    let name = path
        .file_name()
        .ok_or_else(|| Error::InvalidInput("config path has no file name".into()))?
        .to_string_lossy();
    let tmp = dir.join(format!(".{name}.tmp"));
    let result = (|| {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        if let Ok(meta) = fs::metadata(path) {
            fs::set_permissions(&tmp, meta.permissions())?;
        }
        fs::rename(&tmp, path)
    })();
    result.map_err(|e| {
        let _ = fs::remove_file(&tmp);
        Error::Mcp(format!("couldn't write {}: {e}", path.display()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use parking_lot::Mutex;

    const NAME: &str = "app";
    const COMMAND: &str = "/Applications/App.app/Contents/MacOS/App";

    fn identity() -> AgentIdentity {
        AgentIdentity {
            app_name: "App".into(),
            server_name: NAME.into(),
            command: COMMAND.into(),
        }
    }

    /// Stands in for the agents' CLIs: records each call and how many backups existed then, and edits the config as the
    /// CLI would.
    struct FakeCli {
        home: PathBuf,
        calls: Mutex<Vec<(Vec<String>, usize)>>,
    }

    fn count_backups(dir: &Path) -> usize {
        fs::read_dir(dir)
            .map(|d| {
                d.filter_map(|e| e.ok())
                    .filter(|e| e.file_name().to_string_lossy().contains(".bak-"))
                    .count()
            })
            .unwrap_or(0)
    }

    impl CommandRunner for FakeCli {
        fn find_program<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Option<PathBuf>> {
            Box::pin(async move { Some(PathBuf::from("/usr/local/bin").join(name)) })
        }

        fn run_program<'a>(&'a self, name: &'a str, args: &'a [String]) -> BoxFuture<'a, Result<String>> {
            Box::pin(async move {
                let mut call = vec![name.to_owned()];
                call.extend(args.iter().cloned());
                let add = args.get(1).map(String::as_str) == Some("add");
                match name {
                    "claude" => {
                        let path = self.home.join(".claude.json");
                        self.calls.lock().push((call, count_backups(&self.home)));
                        let mut root: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
                        let servers = root["mcpServers"].as_object_mut().unwrap();
                        if add {
                            servers.insert(
                                NAME.into(),
                                json!({"type": "stdio", "command": COMMAND, "args": [RELAY_ARG], "env": {}}),
                            );
                        } else {
                            servers.shift_remove(NAME);
                        }
                        fs::write(&path, serde_json::to_string_pretty(&root).unwrap()).unwrap();
                    }
                    "codex" => {
                        let path = self.home.join(".codex/config.toml");
                        self.calls.lock().push((call, count_backups(path.parent().unwrap())));
                        let block =
                            format!("\n[mcp_servers.{NAME}]\ncommand = \"{COMMAND}\"\nargs = [\"{RELAY_ARG}\"]\n");
                        let text = fs::read_to_string(&path).unwrap();
                        let text = if add { text + &block } else { text.replace(&block, "") };
                        fs::write(&path, text).unwrap();
                    }
                    _ => return Err(Error::Mcp(format!("{name} isn't on your PATH"))),
                }
                Ok(String::new())
            })
        }
    }

    fn agents(home: &Path) -> (CodingAgents, Arc<FakeCli>) {
        let cli = Arc::new(FakeCli {
            home: home.to_path_buf(),
            calls: Mutex::new(Vec::new()),
        });
        (CodingAgents::new(home.to_path_buf(), identity(), cli.clone()), cli)
    }

    #[tokio::test]
    async fn opencode_register_then_unregister_leaves_the_file_as_it_was_in_both_layouts() {
        let layouts = [
            // v2, and a file not written the way we write JSON.
            "{\"$schema\": \"https://opencode.ai/config.json\",\n  \"mcp\": {\"servers\": {\"other\": {\"type\": \"local\", \"command\": [\"x\"]}}}}",
            // v1
            "{\n  \"mcp\": {\n    \"other\": {\"type\": \"local\", \"command\": [\"x\"]}\n  },\n  \"theme\": \"dark\"\n}\n",
        ];
        for original in layouts {
            let home = tempfile::tempdir().unwrap();
            let dir = home.path().join(".config/opencode");
            fs::create_dir_all(&dir).unwrap();
            let path = dir.join("opencode.json");
            fs::write(&path, original).unwrap();
            let (agents, _) = agents(home.path());

            let added = agents.register_agent(AgentId::Opencode, false).await.unwrap();
            assert_eq!(added.status.registration, Registration::Current);
            assert_eq!(added.backups.len(), 1);
            assert_eq!(fs::read_to_string(&added.backups[0]).unwrap(), original);
            let root: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
            let nested = original.contains("servers");
            let servers = if nested { &root["mcp"]["servers"] } else { &root["mcp"] };
            assert_eq!(servers["other"]["command"], json!(["x"]));
            assert_eq!(servers[NAME]["command"], json!([COMMAND, RELAY_ARG]));

            let removed = agents.unregister_agent(AgentId::Opencode).await.unwrap();
            assert_eq!(removed.status.registration, Registration::None);
            assert_eq!(removed.backups.len(), 1);
            assert_eq!(count_backups(&dir), 2);
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
        }
    }

    #[tokio::test]
    async fn an_entry_the_user_changed_is_reported_not_removed() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join(".config/opencode");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("opencode.json");
        let original =
            format!("{{\"mcp\": {{\"{NAME}\": {{\"type\": \"local\", \"command\": [\"/elsewhere/App\", \"mcp\"]}}}}}}");
        fs::write(&path, &original).unwrap();
        let (agents, _) = agents(home.path());
        assert_eq!(
            agents.get_agent_status(AgentId::Opencode).await.registration,
            Registration::Outdated
        );
        assert!(agents.unregister_agent(AgentId::Opencode).await.is_err());
        assert!(agents.register_agent(AgentId::Opencode, false).await.is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        assert_eq!(count_backups(&dir), 0);
    }

    #[tokio::test]
    async fn claude_code_and_codex_go_through_their_clis_after_a_backup() {
        let home = tempfile::tempdir().unwrap();
        let claude = home.path().join(".claude.json");
        let claude_original =
            serde_json::to_string_pretty(&json!({"mcpServers": {"other": {"command": "x"}}, "theme": "dark"})).unwrap();
        fs::write(&claude, &claude_original).unwrap();
        let codex = home.path().join(".codex/config.toml");
        fs::create_dir_all(codex.parent().unwrap()).unwrap();
        let codex_original = "model = \"o3\"\n\n[mcp_servers.other]\ncommand = \"x\"\n";
        fs::write(&codex, codex_original).unwrap();
        let (agents, cli) = agents(home.path());

        for (id, path, original) in [
            (AgentId::ClaudeCode, &claude, claude_original.as_str()),
            (AgentId::Codex, &codex, codex_original),
        ] {
            let added = agents.register_agent(id, false).await.unwrap();
            assert_eq!(added.status.registration, Registration::Current);
            assert_eq!(added.backups.len(), 1);
            assert!(fs::read_to_string(path).unwrap().contains("other"));
            let removed = agents.unregister_agent(id).await.unwrap();
            assert_eq!(removed.status.registration, Registration::None);
            assert_eq!(removed.backups.len(), 1);
            assert_eq!(fs::read_to_string(path).unwrap(), original);
        }

        let calls = cli.calls.lock().clone();
        let words = |c: &[&str]| c.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            calls,
            vec![
                (
                    words(&["claude", "mcp", "add", "--scope", "user", NAME, "--", COMMAND, "mcp"]),
                    1
                ),
                (words(&["claude", "mcp", "remove", "--scope", "user", NAME]), 2),
                (words(&["codex", "mcp", "add", NAME, "--", COMMAND, "mcp"]), 1),
                (words(&["codex", "mcp", "remove", NAME]), 2),
            ]
        );
    }

    #[tokio::test]
    async fn reading_statuses_writes_nothing() {
        let home = tempfile::tempdir().unwrap();
        fs::write(home.path().join(".claude.json"), "{}").unwrap();
        let (agents, cli) = agents(home.path());
        let statuses = agents.list_agent_statuses().await;
        assert!(statuses.iter().all(|s| s.registration == Registration::None));
        assert!(cli.calls.lock().is_empty());
        let files: Vec<_> = fs::read_dir(home.path()).unwrap().filter_map(|e| e.ok()).collect();
        assert_eq!(files.len(), 1);
        assert_eq!(fs::read_to_string(home.path().join(".claude.json")).unwrap(), "{}");
    }
}
