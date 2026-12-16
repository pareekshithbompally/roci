//! The login-shell `PATH`, since Finder/Dock launches get launchd's minimal one without `npx`/`uvx`.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::process::Command;
use tokio::sync::Mutex;
use tokio::time::timeout;

const SHELL_TIMEOUT: Duration = Duration::from_secs(5);
const FALLBACK_SHELL: &str = "/bin/zsh";

/// The answer last read (`Some(None)`: the shell couldn't say); its lock is held while the shell is asked, so callers at
/// once share one read.
static LOGIN_PATH: Mutex<Option<Option<String>>> = Mutex::const_new(None);

/// `PATH` as the user's interactive login shell sets it, or `None` when the shell could not be asked.
pub async fn login_path() -> Option<String> {
    let mut known = LOGIN_PATH.lock().await;
    if known.is_none() {
        *known = Some(query_login_path().await);
    }
    known.clone().flatten()
}

/// The program `name` runs: itself when it is a path, else the first on the user's `PATH`.
pub async fn find_program(name: &str) -> Option<PathBuf> {
    if name.contains('/') {
        return Some(PathBuf::from(name)).filter(|path| is_executable(path));
    }
    let path = login_path().await.or_else(|| std::env::var("PATH").ok())?;
    find_on_path(name, &path)
}

/// The first executable `name` in the folders of `path`.
pub fn find_on_path(name: &str, path: &str) -> Option<PathBuf> {
    std::env::split_paths(path)
        .map(|dir| dir.join(name))
        .find(|program| is_executable(program))
}

/// [`find_program`], asking the shell again on a miss: it may have been installed since `PATH` was read.
pub async fn find_installed_program(name: &str) -> Option<PathBuf> {
    if let Some(program) = find_program(name).await {
        return Some(program);
    }
    *LOGIN_PATH.lock().await = None;
    find_program(name).await
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

async fn query_login_path() -> Option<String> {
    let shell = std::env::var("SHELL").unwrap_or_else(|_| FALLBACK_SHELL.to_string());
    let output = timeout(
        SHELL_TIMEOUT,
        Command::new(&shell).args(["-ilc", "printf %s \"$PATH\""]).output(),
    )
    .await;
    match output {
        Ok(Ok(out)) if out.status.success() => {
            let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
            (!path.is_empty()).then_some(path)
        }
        Ok(Ok(out)) => {
            tracing::warn!("login shell exited with {}; using inherited PATH", out.status);
            None
        }
        Ok(Err(e)) => {
            tracing::warn!("could not run login shell {shell}: {e}; using inherited PATH");
            None
        }
        Err(_) => {
            tracing::warn!("login shell timed out; using inherited PATH");
            None
        }
    }
}
