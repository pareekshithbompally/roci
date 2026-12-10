//! The database: one SQLite file; one writer (`write_*`) and a pool of read-only readers (`read_*`) beside it, in WAL.

pub mod retention;
pub mod schema;
pub mod usage;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::{Connection, OpenFlags};

use crate::events::{Event, Events};
use crate::library::{ASSETS_DIR, assets};
use crate::secrets::Secrets;
use crate::{Error, Paths, Result, now_ms};

/// How many read-only connections read beside the writer.
const READERS: u32 = 4;
/// How long a connection waits for a lock (a checkpoint, the writer at open) before it fails busy.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// Where reads run: a `query_only` pool on the file, or the writer held `query_only` (an in-memory test store).
enum Readers {
    Pool(r2d2::Pool<SqliteConnectionManager>),
    Writer,
}

/// The open database, its event stream and its paths; cheap to clone, every clone shares the connections.
#[derive(Clone)]
pub struct Store {
    writer: Arc<Mutex<Connection>>,
    readers: Arc<Readers>,
    events: Events,
    paths: Arc<Paths>,
    secrets: Arc<Secrets>,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store")
            .field("paths", &self.paths)
            .finish_non_exhaustive()
    }
}

impl Store {
    /// Opens the database at `paths.database` (creating it and its folder if needed), brings its schema to this build's
    /// version and announces `Event::StoreOpened`. An existing database opens with its data unchanged.
    pub async fn open_store(paths: Paths, events: Events, secrets: Secrets) -> Result<Store> {
        let paths = Arc::new(paths);
        let secrets = Arc::new(secrets);
        let (writer, readers) = {
            let paths = Arc::clone(&paths);
            let secrets = Arc::clone(&secrets);
            tokio::task::spawn_blocking(move || -> Result<_> {
                let writer = open_writer(&paths, &secrets)?;
                // Opened once the schema is current, so every reader sees it as this build left it.
                Ok((writer, open_readers(&paths.database)?))
            })
            .await??
        };
        let store = Store {
            writer: Arc::new(Mutex::new(writer)),
            readers: Arc::new(Readers::Pool(readers)),
            events,
            paths,
            secrets,
        };
        store.events.send_event(Event::StoreOpened);
        Ok(store)
    }

    /// An in-memory database at the current schema, with the given paths for its files: for tests.
    pub fn open_memory_store(paths: Paths, events: Events, secrets: Secrets) -> Result<Store> {
        schema::register_extensions();
        let conn = Connection::open_in_memory()?;
        configure(&conn)?;
        schema::migrate_schema(&conn, &secrets)?;
        Ok(Store {
            writer: Arc::new(Mutex::new(conn)),
            readers: Arc::new(Readers::Writer),
            events,
            paths: Arc::new(paths),
            secrets: Arc::new(secrets),
        })
    }

    /// Runs `work` on the writer, on tokio's blocking pool: anything that writes, or reads inside a transaction.
    pub async fn write_blocking<T, F>(&self, work: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T> + Send + 'static,
    {
        let writer = Arc::clone(&self.writer);
        tokio::task::spawn_blocking(move || work(&mut writer.lock())).await?
    }

    /// Runs `work` on the writer on the calling thread: for code already off the async runtime.
    pub fn write_now<T>(&self, work: impl FnOnce(&mut Connection) -> Result<T>) -> Result<T> {
        work(&mut self.writer.lock())
    }

    /// Runs `work`, which only reads, on a read-only connection on tokio's blocking pool; it never waits for the writer.
    pub async fn read_blocking<T, F>(&self, work: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> Result<T> + Send + 'static,
    {
        let store = self.clone();
        tokio::task::spawn_blocking(move || store.read_now(work)).await?
    }

    /// Runs `work`, which only reads, on a read-only connection on the calling thread; a write in it fails.
    pub fn read_now<T>(&self, work: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        match self.readers.as_ref() {
            Readers::Pool(pool) => {
                let conn = pool
                    .get()
                    .map_err(|e| Error::Database(format!("no read connection: {e}")))?;
                read_in_snapshot(&conn, work)
            }
            Readers::Writer => {
                let conn = self.writer.lock();
                conn.pragma_update(None, "query_only", true)?;
                let read = read_in_snapshot(&conn, work);
                conn.pragma_update(None, "query_only", false)?;
                read
            }
        }
    }

    pub fn events(&self) -> &Events {
        &self.events
    }

    pub fn paths(&self) -> &Paths {
        &self.paths
    }

    pub fn secrets(&self) -> &Secrets {
        &self.secrets
    }
}

/// Runs `work` in one read transaction, so its every query sees the same committed state.
fn read_in_snapshot<T>(conn: &Connection, work: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
    let snapshot = conn.unchecked_transaction()?;
    let read = work(&snapshot);
    snapshot.finish()?;
    read
}

/// What every connection, writer or reader, sets as it opens (extensions come from `schema::register_extensions`).
fn configure(conn: &Connection) -> rusqlite::Result<()> {
    conn.busy_timeout(BUSY_TIMEOUT)?;
    conn.pragma_update(None, "foreign_keys", true)
}

/// The readers on `database`, `query_only` (GraphQLite's set-up as each opens fails a `READ_ONLY` open).
fn open_readers(database: &Path) -> Result<r2d2::Pool<SqliteConnectionManager>> {
    let manager = SqliteConnectionManager::file(database)
        .with_flags(OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX)
        .with_init(|conn| {
            configure(conn)?;
            conn.pragma_update(None, "query_only", true)
        });
    // Kept open for the app's life: a connection holds GraphQLite's per-connection cache.
    r2d2::Pool::builder()
        .max_size(READERS)
        .idle_timeout(None)
        .max_lifetime(None)
        .build(manager)
        .map_err(|e| Error::Database(format!("open read connections: {e}")))
}

/// The writer, in WAL and at the current schema; then the kept files are put in order, never failing the open.
fn open_writer(paths: &Paths, secrets: &Secrets) -> Result<Connection> {
    let database = &paths.database;
    if let Some(folder) = database.parent() {
        std::fs::create_dir_all(folder)?;
    }
    tracing::info!("opening database at {}", database.display());
    schema::register_extensions();
    let conn = Connection::open(database)?;
    configure(&conn)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    schema::migrate_schema(&conn, secrets)?;
    // Files from the by-kind folders join `assets/` (their rows already point there) before the sweep looks for strays.
    let app_data = &paths.app_data;
    assets::move_into_assets(app_data);
    match assets::move_inline_attachments(&conn, app_data) {
        Ok(0) => {}
        Ok(moved) => tracing::info!("{} attachments moved out of their messages into {}", moved, ASSETS_DIR),
        Err(error) => tracing::error!("Attachments not moved out of their messages: {}", error),
    }
    if let Err(error) = assets::sweep_assets(&conn, app_data, now_ms()) {
        tracing::error!("Sweep at open failed: {}", error);
    }
    tracing::info!("Database initialized successfully");
    Ok(conn)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::knowledge::graph::run_cypher;
    use crate::store::schema::DEFAULT_DIM;

    fn paths_in(dir: &Path) -> Paths {
        Paths {
            app_data: dir.to_path_buf(),
            database: dir.join("roci.db"),
            resources: dir.join("resources"),
            logs: dir.join("logs"),
            downloads: dir.join("downloads"),
            llama_server: None,
        }
    }

    fn add_dictation(conn: &mut Connection) -> Result<()> {
        conn.execute(
            "INSERT INTO dictations (id, text, created_at) VALUES ('d1', 'hello world', 1)",
            [],
        )?;
        Ok(())
    }

    // T1: on the database file, a reader sees what the writer committed, can't write, and runs every extension's reads.
    #[tokio::test]
    async fn readers_see_commits_cannot_write_and_run_every_extension() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open_store(paths_in(dir.path()), Events::new(), Secrets::from_key([7; 32]))
            .await
            .unwrap();
        store.write_blocking(add_dictation).await.unwrap();
        let text: String = store
            .read_blocking(|conn| Ok(conn.query_row("SELECT text FROM dictations WHERE id = 'd1'", [], |r| r.get(0))?))
            .await
            .unwrap();
        assert_eq!(text, "hello world");
        let write = store
            .read_blocking(|conn| Ok(conn.execute("DELETE FROM dictations", [])?))
            .await;
        assert!(write.is_err(), "a reader is read-only");
        let zeros = format!("[{}]", vec!["0"; DEFAULT_DIM as usize].join(","));
        store
            .read_blocking(move |conn| {
                run_cypher(conn, "MATCH (e:Person) RETURN e.id AS id", serde_json::json!({}))?;
                conn.query_row(
                    "SELECT COUNT(*) FROM (SELECT chunk_id FROM vec_chunks WHERE embedding MATCH ?1 AND k = 1)",
                    [&zeros],
                    |r| r.get::<_, i64>(0),
                )?;
                conn.query_row(
                    "SELECT COUNT(*) FROM chunks_fts WHERE chunks_fts MATCH 'hello'",
                    [],
                    |r| r.get::<_, i64>(0),
                )?;
                Ok(())
            })
            .await
            .unwrap();
    }

    // T2: a test's in-memory store holds the writer read-only while it reads, then writes again.
    #[test]
    fn the_memory_store_reads_read_only_then_writes_again() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open_memory_store(paths_in(dir.path()), Events::new(), Secrets::from_key([7; 32])).unwrap();
        assert!(
            store
                .read_now(|conn| Ok(conn.execute("DELETE FROM dictations", [])?))
                .is_err()
        );
        store.write_now(add_dictation).unwrap();
    }
}
