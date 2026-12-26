//! What a service lists, kept on disk with when it was fetched: read at once, and asked for again once it is a day old.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};

use crate::{Result, now_ms};

/// Older than this, a list is fetched again, and the kept one is used meanwhile.
const REFRESH_AFTER_MS: i64 = 24 * 60 * 60 * 1000;
/// The longest a fetch may take: whoever waits for it goes on with what is kept.
pub(crate) const FETCH_TIMEOUT: Duration = Duration::from_secs(20);

/// One kept list and when it was fetched.
#[derive(Debug)]
pub(crate) struct Fetched {
    pub(crate) at: i64,
    pub(crate) data: Value,
    /// It may no longer be right, whatever its age.
    is_stale: bool,
}

impl Fetched {
    pub(crate) fn is_old(&self) -> bool {
        self.is_stale || now_ms() - self.at >= REFRESH_AFTER_MS
    }
}

/// The file a list is kept in.
#[derive(Debug)]
pub(crate) struct FetchedFile {
    path: PathBuf,
}

impl FetchedFile {
    pub(crate) fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// The kept list, or None when there is none or it can't be read.
    pub(crate) async fn read(&self) -> Option<Fetched> {
        let bytes = match tokio::fs::read(&self.path).await {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
            Err(error) => {
                tracing::warn!("{} unreadable, fetching again: {error}", self.path.display());
                return None;
            }
        };
        let mut kept: Value = serde_json::from_slice(&bytes)
            .inspect_err(|error| tracing::warn!("{} unreadable, fetching again: {error}", self.path.display()))
            .ok()?;
        Some(Fetched {
            at: kept["fetchedAt"].as_f64()? as i64,
            is_stale: kept["stale"].as_bool().unwrap_or_default(),
            data: kept["data"].take(),
        })
    }

    /// Keeps `data` as fetched now.
    pub(crate) async fn write(&self, data: &Value) -> Result<()> {
        self.replace(&json!({ "fetchedAt": now_ms(), "data": data })).await
    }

    /// Makes the kept list old, so it is fetched again, and keeps its date.
    pub(crate) async fn mark_stale(&self) -> Result<()> {
        match self.read().await {
            Some(Fetched { at, data, .. }) => {
                self.replace(&json!({ "fetchedAt": at, "data": data, "stale": true }))
                    .await
            }
            None => Ok(()),
        }
    }

    /// Writes beside the old file, then renames over it, so none is read half-written.
    async fn replace(&self, kept: &Value) -> Result<()> {
        if let Some(folder) = self.path.parent() {
            tokio::fs::create_dir_all(folder).await?;
        }
        let temporary = PathBuf::from(format!("{}.tmp", self.path.display()));
        tokio::fs::write(&temporary, serde_json::to_vec(kept)?).await?;
        tokio::fs::rename(&temporary, &self.path).await?;
        Ok(())
    }
}
