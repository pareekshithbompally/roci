//! Launched (stdio) MCP servers — the Mac only: spawned in their own process group, stderr logged, checked after
//! starting (the client's `verify_stdio_server`), and their process groups reaped on stop and on quit.

use std::collections::HashMap;
use std::process::Stdio;
use std::time::Duration;

use parking_lot::Mutex;
use rig_core::tool::ManagedToolSink;
use rig_rmcp::{McpClientHandler, McpConnection};
use rmcp::transport::TokioChildProcess;
use tokio::io::AsyncReadExt;
use tokio::process::{ChildStderr, Command};
use tokio::time::timeout;

use super::shell_path;
use crate::{Error, Result};

/// How long a failed start's stderr read may take.
const PROBE_TIMEOUT: Duration = Duration::from_secs(2);

/// Each launched server's process-group leader, by server name.
#[derive(Default)]
pub struct Processes(Mutex<HashMap<String, u32>>);

impl Processes {
    fn insert_process(&self, name: &str, pid: u32) {
        self.0.lock().insert(name.to_string(), pid);
    }

    /// Signals the server's whole process group (the `npx`/`uvx` grandchildren too).
    pub fn reap_process(&self, name: &str) {
        kill_group(self.0.lock().remove(name));
    }

    pub fn reap_all_processes(&self) {
        let pids: Vec<u32> = self.0.lock().drain().map(|(_, pid)| pid).collect();
        pids.into_iter().for_each(|pid| kill_group(Some(pid)));
    }
}

/// Launch `command` for server `name` and connect `handler` to it over stdio.
pub async fn connect_stdio<S>(
    handler: McpClientHandler<S>,
    processes: &Processes,
    name: &str,
    command: &str,
    args: &[String],
    env: &[(String, String)],
) -> Result<McpConnection>
where
    S: ManagedToolSink + Send + Sync + 'static,
{
    // The server's own `PATH` first, when its entry sets one.
    let own_path = env.iter().find(|(key, _)| key == "PATH").map(|(_, path)| path);
    let program = match own_path.and_then(|path| shell_path::find_on_path(command, path)) {
        Some(program) => program,
        None => shell_path::find_installed_program(command)
            .await
            .ok_or_else(|| Error::MissingLauncher(command.to_owned()))?,
    };
    let mut cmd = Command::new(program);
    if let Some(path) = shell_path::login_path().await {
        cmd.env("PATH", path);
    }
    cmd.args(args).envs(env.iter().cloned()).kill_on_drop(true);
    // Process-group leader so teardown reaches the grandchildren `npx`/`uvx` fork.
    cmd.process_group(0);

    let (process, stderr) = TokioChildProcess::builder(cmd)
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| Error::Mcp(format!("Failed to run '{command}' for MCP server '{name}': {e}")))?;
    let pid = process.id();

    match handler.connect(process).await {
        Ok(connection) => {
            if let Some(pid) = pid {
                processes.insert_process(name, pid);
            }
            if let Some(stderr) = stderr {
                tokio::spawn(drain_stderr(name.to_string(), stderr));
            }
            Ok(connection)
        }
        Err(e) => Err(Error::Mcp(startup_error(name, &e.to_string(), stderr).await)),
    }
}

/// Prefer the server's own stderr over rmcp's opaque handshake error.
async fn startup_error(name: &str, error: &str, stderr: Option<ChildStderr>) -> String {
    let mut buffer = String::new();
    if let Some(mut stream) = stderr {
        let _ = timeout(PROBE_TIMEOUT, stream.read_to_string(&mut buffer)).await;
    }
    let detail = if buffer.trim().is_empty() { error } else { buffer.trim() };
    format!("Failed to start MCP server '{name}': {detail}")
}

/// Keep the stderr pipe open (a closed pipe SIGPIPEs the server) and log it.
async fn drain_stderr(name: String, mut stderr: ChildStderr) {
    let mut buf = [0u8; 1024];
    while let Ok(n) = stderr.read(&mut buf).await {
        if n == 0 {
            break;
        }
        let text = String::from_utf8_lossy(buf.get(..n).unwrap_or_default());
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            tracing::info!("[mcp-stderr:{name}] {line}");
        }
    }
}

fn kill_group(pid: Option<u32>) {
    if let Some(pid) = pid.and_then(|p| libc::pid_t::try_from(p).ok()) {
        // SAFETY: killpg only signals; pid is a group we created (pgid == pid).
        unsafe { libc::killpg(pid, libc::SIGTERM) };
    }
}
