//! Settings › Storage: where the data is, how long each kind is kept (and its purge, at launch, on change and when the
//! next item comes due), the space it takes, the search index, and the model catalog.

use std::collections::HashMap;
use std::time::Duration;

use tokio::sync::broadcast::error::RecvError;

use roci_core::events::Event;
use roci_core::settings::storage::{RETENTION_DAYS_OPTIONS, RetentionClass, StorageChange};
use roci_core::settings::{SettingKey, personalization::read_storage_retention, read_settings};
use roci_core::store::Store;
use roci_core::store::retention::purge_storage;
use roci_core::store::usage::get_storage_usage;
use roci_core::{now_ms, search::index::get_index_stats, sessions::items};

use crate::{ApiResult, Backend};

/// Settings › Storage, as it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageSettings {
    pub data_folder: String,
    pub retention: Vec<RetentionRow>,
    pub retention_days_options: Vec<u32>,
    pub database_bytes: u64,
    pub cache_bytes: u64,
    pub models_bytes: u64,
    /// Everything: the files of every kind, the database, the cache and the models.
    pub total_bytes: u64,
    pub index: Vec<IndexRow>,
}

/// One class's keeping period and what it holds now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetentionRow {
    pub class: RetentionClass,
    /// None: forever.
    pub days: Option<u32>,
    pub count: u64,
    /// The files' size, for a class of files (recordings, images).
    pub bytes: Option<u64>,
    /// The offered periods that would remove items now: shorter than the one set (Forever is the longest), so the app
    /// asks first.
    pub shorter_days: Vec<u32>,
}

/// What the search index holds for one kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexRow {
    pub meetings: bool,
    pub indexed: u64,
    pub total: u64,
    pub pieces: u64,
    /// Every item is indexed.
    pub synced: bool,
}

impl Backend {
    /// Settings › Storage.
    pub async fn get_storage_settings(&self) -> ApiResult<StorageSettings> {
        let usage = get_storage_usage(self.store()).await?;
        let retention = read_storage_retention(&read_settings(self.store()).await?);
        let (stats, counts) = self
            .store()
            .read_blocking(|conn| Ok((get_index_stats(conn)?, items::count_items(conn)?)))
            .await?;
        let asset = |kind: &str| usage.assets.iter().find(|a| a.kind == kind);
        let rows = RetentionClass::ALL
            .into_iter()
            .map(|class| {
                let (count, bytes) = match class {
                    RetentionClass::Meetings => (u64::from(usage.meetings), None),
                    RetentionClass::Chats => (u64::from(usage.chats), None),
                    RetentionClass::Dictations => (u64::from(usage.dictations), None),
                    RetentionClass::Recordings | RetentionClass::Images => {
                        let kind = asset(class.as_str());
                        (
                            kind.map_or(0, |k| u64::from(k.count)),
                            Some(kind.map_or(0, |k| k.bytes)),
                        )
                    }
                };
                let days = retention.days.get(class.as_str()).copied();
                RetentionRow {
                    class,
                    days,
                    count,
                    bytes,
                    shorter_days: RETENTION_DAYS_OPTIONS
                        .into_iter()
                        .filter(|option| days.is_none_or(|current| *option < current))
                        .collect(),
                }
            })
            .collect();
        let files: u64 = usage.assets.iter().map(|a| a.bytes).sum();
        let count = |n: i64| u64::try_from(n).unwrap_or(0);
        let index_row = |meetings: bool, indexed: i64, total: i64, pieces: i64| IndexRow {
            meetings,
            indexed: count(indexed),
            total: count(total),
            pieces: count(pieces),
            synced: indexed >= total,
        };
        Ok(StorageSettings {
            data_folder: self.store().paths().app_data.display().to_string(),
            retention: rows,
            retention_days_options: RETENTION_DAYS_OPTIONS.to_vec(),
            database_bytes: usage.database_bytes,
            cache_bytes: usage.cache_bytes,
            models_bytes: usage.models_bytes,
            total_bytes: files + usage.database_bytes + usage.cache_bytes + usage.models_bytes,
            index: vec![
                index_row(true, stats.indexed_meetings, counts.meetings, stats.transcript_pieces),
                index_row(false, stats.indexed_chats, counts.chats, stats.chat_pieces),
            ],
        })
    }

    /// Sets a class's keeping period; the purge follower removes what is now too old.
    pub async fn update_storage(&self, change: StorageChange) -> ApiResult<()> {
        roci_core::settings::update_storage(self.store(), change).await?;
        // Removed now, so the figures the screen reads next are current (the follower also re-arms its timer).
        purge(self.store()).await;
        Ok(())
    }

    /// Deletes everything of one class now (Delete All…), whatever its period.
    pub async fn delete_all(&self, class: RetentionClass) -> ApiResult<()> {
        purge_storage(self.store(), HashMap::from([(class.as_str().to_string(), 0)])).await?;
        Ok(())
    }

    /// Removes the cache's files (temporary audio, downloaded data); they are fetched again when needed.
    pub async fn clear_cache(&self) -> ApiResult<()> {
        let cache = self.store().paths().app_data.join("cache");
        tokio::task::spawn_blocking(move || {
            let Ok(entries) = std::fs::read_dir(&cache) else {
                return Ok(());
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    std::fs::remove_dir_all(&path)?;
                } else {
                    std::fs::remove_file(&path)?;
                }
            }
            Ok::<(), std::io::Error>(())
        })
        .await
        .map_err(roci_core::Error::from)?
        .map_err(roci_core::Error::from)?;
        Ok(())
    }

    /// Fetches models.dev's catalog again; false when it couldn't be reached (the one in use stays).
    pub async fn refresh_model_catalog(&self) -> bool {
        self.inner.models_dev.fetch_catalog().await
    }
}

/// The longest a purge timer waits before checking again.
const MAX_PURGE_WAIT: Duration = Duration::from_secs(24 * 60 * 60);

/// Applies How Long to Keep at launch, whenever it changes, and when the next item comes due.
pub(crate) fn follow_retention(store: &Store) {
    let mut events = store.events().subscribe_events();
    let store = store.clone();
    tokio::spawn(async move {
        loop {
            let wait = match purge(&store).await {
                Some(at) => Duration::from_millis(u64::try_from(at - now_ms()).unwrap_or(0)).min(MAX_PURGE_WAIT),
                None => MAX_PURGE_WAIT,
            };
            let timer = tokio::time::sleep(wait);
            tokio::pin!(timer);
            loop {
                tokio::select! {
                    () = &mut timer => break,
                    event = events.recv() => match event {
                        Ok(Event::SettingChanged { key: SettingKey::StorageRetention }) | Err(RecvError::Lagged(_)) => {
                            break;
                        }
                        Ok(_) => {}
                        Err(RecvError::Closed) => return,
                    },
                }
            }
        }
    });
}

/// Purges by the saved periods; when the next item comes due.
async fn purge(store: &Store) -> Option<i64> {
    let retention = read_settings(store).await.ok().map(|s| read_storage_retention(&s))?;
    if retention.days.is_empty() {
        return None;
    }
    match purge_storage(store, retention.days.into_iter().collect()).await {
        Ok(result) => result.next_due_at,
        Err(error) => {
            tracing::error!("purging by How Long to Keep failed: {error}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::start_test_backend;

    const DAY_MS: i64 = 24 * 60 * 60 * 1000;

    // T1: a shorter period reaches the purge for each class: what is now older goes, what is newer stays.
    #[tokio::test]
    async fn a_shorter_period_purges_older_items_of_its_class() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_test_backend(dir.path()).await;
        let (old, new) = (now_ms() - 40 * DAY_MS, now_ms() - 5 * DAY_MS);
        backend
            .store()
            .write_now(|conn| {
                Ok(conn.execute_batch(&format!(
                    "INSERT INTO meetings (id, title, status, created_at, updated_at) VALUES
                         ('m-old', 'Old', 'ready', {old}, 0), ('m-new', 'New', 'ready', {new}, 0);
                     INSERT INTO transcripts (meeting_id, text, created_at) VALUES ('m-old', 't', 0), ('m-new', 't', 0);
                     INSERT INTO chats (id, title, created_at, last_message_at) VALUES
                         ('c-old', 'C', 0, {old}), ('c-new', 'C', 0, {new});
                     INSERT INTO assets (id, kind, path, meeting_id, created_at) VALUES
                         ('r-old', 'recording', 'recordings/old.wav', 'm-old', {old});
                     INSERT INTO assets (id, kind, path, chat_id, created_at) VALUES
                         ('i-old', 'image', 'images/old.png', 'c-old', {old});
                     INSERT INTO dictations (id, text, created_at) VALUES ('d-old', 'x', {old}), ('d-new', 'y', {new});"
                ))?)
            })
            .unwrap();
        let ids = |table: &str| -> Vec<String> {
            let sql = format!("SELECT id FROM {table} ORDER BY id");
            backend
                .store()
                .write_now(|conn| {
                    let mut query = conn.prepare(&sql)?;
                    let rows = query.query_map([], |r| r.get(0))?.collect::<Result<Vec<String>, _>>();
                    Ok(rows?)
                })
                .unwrap()
        };
        // Files first: a meeting's or chat's going takes its files with it.
        let cases = [
            (RetentionClass::Recordings, "assets", "r-old"),
            (RetentionClass::Images, "assets", "i-old"),
            (RetentionClass::Meetings, "meetings", "m-old"),
            (RetentionClass::Chats, "chats", "c-old"),
            (RetentionClass::Dictations, "dictations", "d-old"),
        ];
        for (class, table, gone) in cases {
            assert!(ids(table).contains(&gone.to_string()), "{class:?}");
            let change = StorageChange::SetRetention { class, days: Some(30) };
            backend.update_storage(change).await.unwrap();
            assert!(!ids(table).contains(&gone.to_string()), "{class:?}");
        }
        assert_eq!(ids("meetings"), ["m-new"]);
        assert_eq!(ids("chats"), ["c-new"]);
        assert_eq!(ids("dictations"), ["d-new"]);
    }
}
