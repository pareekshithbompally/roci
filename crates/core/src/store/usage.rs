//! Settings › Storage figures: counts from the database, sizes measured from disk each time, never stored.

use std::path::Path;

use rusqlite::Connection;
use serde::Serialize;

use crate::Result;
use crate::store::Store;

/// What the database's write-ahead log and shared memory add to its file name.
const DATABASE_SUFFIXES: &[&str] = &["", "-wal", "-shm"];
const CACHE_DIR: &str = "cache";
const MODELS_DIR: &str = "models";

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct KindUsage {
    pub kind: String,
    pub count: u32,
    pub bytes: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct StorageUsage {
    pub meetings: u32,
    pub chats: u32,
    pub dictations: u32,
    /// One entry per asset kind that has any.
    pub assets: Vec<KindUsage>,
    pub database_bytes: u64,
    pub cache_bytes: u64,
    pub models_bytes: u64,
}

fn measure_file(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |m| m.len())
}

fn measure_dir(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else { return 0 };
    entries
        .flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => measure_dir(&entry.path()),
            Ok(kind) if kind.is_file() => measure_file(&entry.path()),
            _ => 0,
        })
        .sum()
}

fn count_rows(conn: &Connection, table: &str) -> Result<u32> {
    Ok(conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| row.get(0))?)
}

/// What the database knows, read under the lock: counts and every asset's files.
pub struct StorageRows {
    meetings: u32,
    chats: u32,
    dictations: u32,
    assets: Vec<(String, String, Option<String>)>,
}

pub fn read_storage_rows(conn: &Connection) -> Result<StorageRows> {
    let assets = conn
        .prepare("SELECT kind, path, preview_path FROM assets ORDER BY kind")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(StorageRows {
        meetings: count_rows(conn, "meetings")?,
        chats: count_rows(conn, "chats")?,
        dictations: count_rows(conn, "dictations")?,
        assets,
    })
}

/// Each asset kind's count and bytes (file plus preview), in kind order; measured from disk, outside the lock.
fn measure_assets(assets: Vec<(String, String, Option<String>)>, root: &Path) -> Vec<KindUsage> {
    let mut usage: Vec<KindUsage> = Vec::new();
    for (kind, path, preview) in assets {
        let bytes = measure_file(&root.join(&path)) + preview.map_or(0, |p| measure_file(&root.join(p)));
        match usage.last_mut().filter(|last| last.kind == kind) {
            Some(last) => {
                last.count += 1;
                last.bytes += bytes;
            }
            None => usage.push(KindUsage { kind, count: 1, bytes }),
        }
    }
    usage
}

/// The figures, with sizes measured under app data `root` and from the database file `database` and its companions.
pub fn measure_storage(rows: StorageRows, root: &Path, database: &Path) -> StorageUsage {
    StorageUsage {
        meetings: rows.meetings,
        chats: rows.chats,
        dictations: rows.dictations,
        assets: measure_assets(rows.assets, root),
        database_bytes: DATABASE_SUFFIXES
            .iter()
            .map(|suffix| {
                let mut file = database.as_os_str().to_owned();
                file.push(suffix);
                measure_file(Path::new(&file))
            })
            .sum(),
        cache_bytes: measure_dir(&root.join(CACHE_DIR)),
        models_bytes: measure_dir(&root.join(MODELS_DIR)),
    }
}

/// The figures Settings › Storage shows: rows read on the connection, sizes measured from disk off it.
pub async fn get_storage_usage(store: &Store) -> Result<StorageUsage> {
    let root = store.paths().app_data.clone();
    let database = store.paths().database.clone();
    let rows = store.run_blocking(|conn| read_storage_rows(conn)).await?;
    Ok(tokio::task::spawn_blocking(move || measure_storage(rows, &root, &database)).await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meetings::open_test_db;

    #[test]
    fn sizes_come_from_disk_per_kind() {
        let conn = open_test_db();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for folder in ["recordings", "images", "cache/api", "models/m1"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        std::fs::write(root.join("recordings/a.wav"), [0u8; 10]).unwrap();
        std::fs::write(root.join("images/b.png"), [0u8; 4]).unwrap();
        std::fs::write(root.join("images/b.thumb.jpg"), [0u8; 1]).unwrap();
        std::fs::write(root.join("cache/api/x.json"), [0u8; 3]).unwrap();
        std::fs::write(root.join("models/m1/w.bin"), [0u8; 7]).unwrap();
        conn.execute_batch(
            "INSERT INTO assets (id, kind, path, created_at) VALUES ('a', 'recording', 'recordings/a.wav', 0),
                                                                  ('gone', 'recording', 'recordings/gone.wav', 0);
             INSERT INTO assets (id, kind, path, preview_path, created_at) VALUES ('b', 'image', 'images/b.png', 'images/b.thumb.jpg', 0);",
        )
        .unwrap();

        let usage = measure_storage(read_storage_rows(&conn).unwrap(), root, &root.join("store.db"));
        let kinds: Vec<(String, u32, u64)> = usage.assets.into_iter().map(|k| (k.kind, k.count, k.bytes)).collect();
        assert_eq!(kinds, vec![("image".into(), 1, 5), ("recording".into(), 2, 10)]);
        assert_eq!((usage.cache_bytes, usage.models_bytes), (3, 7));
    }
}
