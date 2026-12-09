//! Local models: the curated catalog, per-model storage and downloads, the in-process llama.cpp engine, llama-server,
//! GPU turns, engine readings, search's embedder, AI token usage and its prices; and every model's facts: models.dev's
//! catalog (`facts`) and the model registry (`registry`: keys, profiles, records, defaults, the Summary model).

pub mod catalog;
pub mod download;
pub mod embedder;
pub mod engine;
pub mod facts;
pub mod gpu;
pub mod llama_server;
pub mod native_log;
pub mod pricing;
pub mod readings;
pub mod registry;
pub mod reranker;
pub mod status;
pub mod storage;
pub mod tuning;
pub mod usage;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rusqlite::Connection;

use crate::events::Events;
use crate::settings::SettingKey;
use crate::settings::values::{SettingValues, get_setting_text, read_setting_values};
use crate::{Paths, Result};

pub use embedder::LocalEmbedder;
pub use reranker::LocalReranker;
pub use engine::LocalEngine;
pub use facts::{Catalog, ModelsDev};

crate::define_id!(
    /// A curated model's catalog id (`gemma-4-e4b`).
    ModelId
);

crate::define_id!(
    /// One recorded AI call in `usage_log`.
    UsageId
);

/// Minutes an unused model stays loaded before it's freed; 0 keeps it until the app quits. Settings sets it
/// (`modelIdleMinutes`); this default holds until then.
static IDLE_MINUTES: AtomicU64 = AtomicU64::new(5);

/// How long an unused model of any engine stays loaded; `None` keeps it until quit.
pub fn idle_after() -> Option<Duration> {
    match IDLE_MINUTES.load(Ordering::Relaxed) {
        0 => None,
        minutes => Some(Duration::from_secs(minutes * 60)),
    }
}

/// Applies the Settings idle time to models used from now on.
pub fn set_idle_minutes(minutes: u64) {
    IDLE_MINUTES.store(minutes, Ordering::Relaxed);
}

/// The read-aloud voices' language, and a transcription's when none is given.
pub const LANGUAGE: &str = "en";

/// The curated models' state, downloads and engines, over the app's paths and event stream. Cheap to clone; every clone
/// shares the same downloads and engine.
#[derive(Clone)]
pub struct Models {
    paths: Arc<Paths>,
    events: Events,
    downloads: Arc<download::Downloads>,
    client: reqwest::Client,
    engine: LocalEngine,
}

impl std::fmt::Debug for Models {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Models")
            .field("paths", &self.paths)
            .finish_non_exhaustive()
    }
}

impl Models {
    pub fn new(paths: Paths, events: Events) -> Self {
        let paths = Arc::new(paths);
        let engine = LocalEngine::new(Arc::clone(&paths), events.clone());
        Self {
            paths,
            events,
            downloads: Arc::default(),
            client: reqwest::Client::new(),
            engine,
        }
    }

    pub fn paths(&self) -> &Paths {
        &self.paths
    }

    pub fn events(&self) -> &Events {
        &self.events
    }

    /// The in-process llama.cpp engine (chat, embeddings, voices).
    pub fn engine(&self) -> &LocalEngine {
        &self.engine
    }

    /// Applies the Settings model directory (None: the app's own folder); refused when the folder can't be used, and the
    /// one in use stays. True when it changed: the engine then restarts with its models (search catches up when its model
    /// is there: the caller tells search).
    pub async fn set_model_directory(&self, dir: Option<PathBuf>) -> Result<bool> {
        tokio::task::spawn_blocking(move || {
            let changed = storage::set_model_directory(dir)?;
            if changed {
                llama_server::stop_server();
            }
            Ok(changed)
        })
        .await?
    }

    /// Once at launch: the system's memory-pressure signal frees every idle model the app holds itself (the in-process
    /// engine's). On the Mac, llama-server keeps its own models within its margin. Speech-to-text's engine is told by the
    /// caller's `also` (it lives in `transcription`).
    pub fn watch_memory_pressure(&self, also: impl Fn() + Send + Sync + 'static) {
        engine::watch_memory_pressure(self.engine.clone(), Box::new(also));
    }
}

/// Applies the saved model directory as the database opens, before anything lists, loads or indexes a model. A folder
/// that can't be used is logged and the app's own stays.
pub fn apply_saved_model_directory(conn: &Connection) -> Result<()> {
    let Some(dir) = read_saved_model_directory(conn) else {
        return Ok(());
    };
    if let Err(error) = storage::set_model_directory(Some(dir.clone())) {
        tracing::error!(
            "the saved model folder {} can't be used, the app's own stays: {error}",
            dir.display()
        );
    }
    Ok(())
}

/// The model directory Settings saved; None when it holds the app's own (never set, or cleared to `null`).
fn read_saved_model_directory(conn: &Connection) -> Option<PathBuf> {
    let settings = read_setting_values(conn)
        .inspect_err(|error| tracing::error!("the saved model folder couldn't be read: {error}"))
        .ok()?;
    read_model_directory(&settings)
}

/// The model directory in the saved settings; None: the app's own folder.
pub fn read_model_directory(settings: &SettingValues) -> Option<PathBuf> {
    get_setting_text(settings, SettingKey::ModelDirectory)
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
}
