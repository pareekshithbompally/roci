//! The database: one SQLite file with sqlite-vec and GraphQLite, opened once and used through one connection. Work on it
//! runs on tokio's blocking pool (`run_blocking`), as the old store ran it on Tauri's.

pub mod retention;
pub mod schema;
pub mod usage;

use std::sync::Arc;

use parking_lot::Mutex;
use rusqlite::Connection;

use crate::events::{Event, Events};
use crate::library::{ASSETS_DIR, assets};
use crate::secrets::Secrets;
use crate::{Paths, Result, now_ms};

/// The open database, with the event stream its writes announce on and the paths its files live under.
/// Cheap to clone; every clone uses the same connection.
#[derive(Clone)]
pub struct Store {
    conn: Arc<Mutex<Connection>>,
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
        let conn = {
            let paths = Arc::clone(&paths);
            let secrets = Arc::clone(&secrets);
            tokio::task::spawn_blocking(move || open_connection(&paths, &secrets)).await??
        };
        let store = Store {
            conn: Arc::new(Mutex::new(conn)),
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
        conn.execute_batch("PRAGMA foreign_keys=ON;")?;
        schema::migrate_schema(&conn, &secrets)?;
        Ok(Store {
            conn: Arc::new(Mutex::new(conn)),
            events,
            paths: Arc::new(paths),
            secrets: Arc::new(secrets),
        })
    }

    /// Runs `work` on the connection, on tokio's blocking pool.
    pub async fn run_blocking<T, F>(&self, work: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T> + Send + 'static,
    {
        let conn = Arc::clone(&self.conn);
        tokio::task::spawn_blocking(move || work(&mut conn.lock())).await?
    }

    /// Runs `work` on the connection on the calling thread: for code already off the async runtime.
    pub fn run_now<T>(&self, work: impl FnOnce(&mut Connection) -> Result<T>) -> Result<T> {
        work(&mut self.conn.lock())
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

/// The database file opened with the pragmas every connection uses, at the current schema; then the kept files are put
/// in order (old folders moved in, inline attachments written out, strays swept), each logged and never failing the open.
fn open_connection(paths: &Paths, secrets: &Secrets) -> Result<Connection> {
    let database = &paths.database;
    if let Some(folder) = database.parent() {
        std::fs::create_dir_all(folder)?;
    }
    tracing::info!("opening database at {}", database.display());
    schema::register_extensions();
    let conn = Connection::open(database)?;
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;")?;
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
