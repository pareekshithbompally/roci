//! Search: the hybrid keyword and vector index over meetings, chats and documents, the indexer that keeps it in step with
//! saves, each source's index state and related sources, and the ⌘K search over meetings and chats.

pub mod hybrid;
pub mod index;
pub mod indexer;
pub mod pieces;
pub mod session_search;
pub mod sources;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

pub use crate::store::schema::{DEFAULT_DIM, DEFAULT_MODEL};
pub use hybrid::{ChatSearchHit, ChunkHit, RRF_K, SearchHit, SearchQuery, hybrid_search};
pub use index::{ChunkData, FileHit, IndexStats, get_index_stats};
pub use indexer::{DocumentPages, Indexer, Scope};
pub use session_search::{SessionSearchHit, SessionSearchParams, search_sessions};
pub use sources::{IndexState, RelatedSource, SourceState, SourceStatus, list_index_states, list_related_sources};

use crate::Result;

/// RRF score at or above which a hit is a strong match (the `find` tool's "high" confidence, and the floor it keeps).
pub const SCORE_HIGH: f64 = 0.025;
/// RRF score at or above which a hit is a fair match (the `find` tool's "medium" confidence).
pub const SCORE_MEDIUM: f64 = 0.012;
/// Store reads run at once when several meetings are loaded (bounds open file handles).
pub const IO_CONCURRENCY: usize = 5;

/// Turns texts into vectors for search, one per text, in order, each `DEFAULT_DIM` long and unit length. core::models
/// implements it with the local embedding model (`DEFAULT_MODEL`). Blocking: the indexer calls it off the async runtime.
pub trait Embedder: Send + Sync {
    /// The texts' vectors. `Err(Error::Unavailable)` while the model isn't downloaded: search then matches words only,
    /// and sources stay pending until it is.
    fn embed_texts(&self, texts: &[String]) -> Result<Vec<Vec<f32>>>;

    /// Whether the model is downloaded, so pending sources can get their vectors at launch.
    fn is_installed(&self) -> bool {
        true
    }
}

/// What a search piece belongs to: a meeting, a chat, or a file you gave the app (kept in the library, or a chat's
/// attachment). Its name is the index's `owner_kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    Meeting,
    Chat,
    File,
}

impl SourceKind {
    /// Every kind the search index holds.
    pub const ALL: [SourceKind; 3] = [SourceKind::Meeting, SourceKind::Chat, SourceKind::File];

    /// The kind an `owner_kind` names; none for anything else.
    pub fn from_owner_kind(kind: &str) -> Option<SourceKind> {
        Self::ALL.into_iter().find(|k| k.as_str() == kind)
    }

    /// Its `owner_kind` in the search index.
    pub const fn as_str(self) -> &'static str {
        match self {
            SourceKind::Meeting => "meeting",
            SourceKind::Chat => "chat",
            SourceKind::File => "file",
        }
    }

    /// Whether the source with this id is still there (an indexer that read it may write after it was deleted).
    pub fn exists(self, conn: &Connection, id: &str) -> Result<bool> {
        let sql = match self {
            SourceKind::Meeting => "SELECT EXISTS (SELECT 1 FROM meetings WHERE id = ?1)",
            SourceKind::Chat => "SELECT EXISTS (SELECT 1 FROM chats WHERE id = ?1)",
            SourceKind::File => "SELECT EXISTS (SELECT 1 FROM assets WHERE id = ?1 AND kind = 'file')",
        };
        Ok(conn.query_row(sql, [id], |row| row.get(0))?)
    }
}

/// An `assets` row that is a document the index reads: a PDF, text or JSON.
pub(crate) const DOCUMENT: &str = "(json_extract(meta, '$.mediaType') = 'application/pdf'
    OR json_extract(meta, '$.mediaType') LIKE 'text/%' OR json_extract(meta, '$.mediaType') = 'application/json')";
/// A file's own name (its path when it records none).
pub(crate) const FILE_NAME: &str = "COALESCE(json_extract(meta, '$.name'), path)";

#[cfg(test)]
pub(crate) mod testing {
    use std::path::PathBuf;

    use rusqlite::Connection;

    use crate::events::Events;
    use crate::secrets::Secrets;
    use crate::store::Store;
    use crate::store::schema::DEFAULT_DIM;

    /// An in-memory store whose files live under `app_data`.
    pub(crate) fn open_test_store_at(app_data: PathBuf) -> Store {
        let paths = crate::Paths {
            database: app_data.join("test.db"),
            resources: app_data.join("resources"),
            logs: app_data.join("logs"),
            downloads: app_data.join("downloads"),
            llama_server: None,
            app_data,
        };
        Store::open_memory_store(paths, Events::new(), Secrets::from_key([7; 32])).unwrap()
    }

    /// An in-memory store for tests that read no files.
    pub(crate) fn open_test_store() -> Store {
        open_test_store_at(std::env::temp_dir().join("search-tests-no-files"))
    }

    /// A meeting row in `status`.
    pub(crate) fn insert_meeting(conn: &Connection, id: &str, status: &str) {
        conn.execute(
            "INSERT INTO meetings (id, title, status, created_at, updated_at) VALUES (?1, 'Seed', ?2, 1, 1)",
            [id, status],
        )
        .unwrap();
    }

    /// A unit vector leaning on axis `a`, with a little of axis `b` (`lean` of it), so similarity is easy to reason about.
    pub(crate) fn axis_vector(a: usize, b: usize, lean: f32) -> Vec<f32> {
        let mut v = vec![0.0; DEFAULT_DIM as usize];
        v[a] = 1.0;
        v[b] += lean;
        let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        v.into_iter().map(|x| x / norm).collect()
    }
}
