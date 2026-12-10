//! Search: the hybrid keyword and vector index over meetings, chats, documents and dictations, the indexer that keeps it in
//! step with saves, each source's index state and related sources, and the in-app search by words.

pub mod hybrid;
pub mod index;
pub mod indexer;
pub mod pieces;
pub mod sources;
pub mod strength;
pub mod text_search;

use std::sync::Arc;

use tokio::sync::broadcast;

pub use crate::store::schema::{DEFAULT_DIM, DEFAULT_MODEL};
pub use hybrid::{ChatSearchHit, ChunkHit, RRF_K, SearchHit, SearchQuery, hybrid_search};
pub use index::{ChunkData, FileHit, IndexStats, get_index_stats};
pub use indexer::{DocumentPages, Indexer, PICTURE_SECONDS_PER_PAGE, Scope};
pub use sources::{
    IndexState, KnowledgeFile, KnowledgeShow, RelatedSource, SourceState, SourceStatus, count_knowledge,
    get_knowledge_file, list_index_states, list_knowledge, list_knowledge_files, list_related_sources,
};
pub use strength::{MatchReport, MatchStrength, assess_match};
pub use text_search::{SearchKind, SearchPage, SearchParams, TextHit, TextRange, search_text};

use crate::Result;
use crate::events::Event;
use crate::library::DocumentReader;
use crate::models::embedder::is_search_embedder;
use crate::models::gpu::Priority;
use crate::models::{LocalEmbedder, LocalReranker, Models};
use crate::store::Store;

/// RRF score at or above which a hit is a strong match (the `find` tool's "high" confidence, and the floor it keeps).
pub const SCORE_HIGH: f64 = 0.025;
/// RRF score at or above which a hit is a fair match (the `find` tool's "medium" confidence).
pub const SCORE_MEDIUM: f64 = 0.012;
/// Store reads run at once when several meetings are loaded (bounds open file handles).
pub const IO_CONCURRENCY: usize = 5;

/// Search pieces, queries and pictures as unit vectors in one space, blocking, in a GPU turn at the given priority; `Unavailable` until the model is downloaded.
pub trait Embedder: Send + Sync {
    /// The pieces' vectors, in order.
    fn embed_passages(&self, passages: &[String], priority: Priority) -> Result<Vec<Vec<f32>>>;

    /// A search query's vector, in the model's query form (by default the query read as a piece).
    fn embed_query(&self, query: &str, priority: Priority) -> Result<Vec<f32>> {
        let mut vectors = self.embed_passages(&[query.to_owned()], priority)?;
        vectors
            .pop()
            .ok_or_else(|| crate::Error::Internal("the embedder gave no vector".into()))
    }

    /// A picture's vector (a rendered page or an image file's bytes), one per GPU turn.
    fn embed_picture(&self, _picture: &[u8], _priority: Priority) -> Result<Vec<f32>> {
        Err(crate::Error::Unavailable("this embedder reads no pictures".into()))
    }

    /// Whether the model is downloaded, so pending sources can get their vectors at launch.
    fn is_installed(&self) -> bool {
        true
    }
}

/// Scores how well each passage answers a query (0–1), reading the two together: what Refine results reorders a document
/// search by. core::models implements it with the local reranking model (`models::LocalReranker`). Blocking.
pub trait Reranker: Send + Sync {
    /// Each passage's score, in order, in a GPU turn at `priority`.
    fn rerank(&self, query: &str, passages: &[String], priority: Priority) -> Result<Vec<f64>>;

    /// Whether the model is downloaded: until it is, search keeps its own order.
    fn is_installed(&self) -> bool;
}

/// Starts search: the indexer over `store`, embedding with the local model in `models`, and a watch that tells it when
/// that model's download finishes (its pending sources then get their vectors). Call it inside the tokio runtime, in this
/// order:
/// 1. `let events = events.subscribe_events();` — before the store opens;
/// 2. `let store = Store::open_store(paths, events_sender, secrets).await?;`
/// 3. `let indexer = search::start_search(store, events, &models, reader);`
///
/// Subscribed after `Store::open_store`, the indexer misses `Event::StoreOpened` and launch indexing never runs. Without a
/// `reader`, PDFs are not indexed.
pub fn start_search(
    store: Store,
    events: broadcast::Receiver<Event>,
    models: &Models,
    reader: Option<Arc<dyn DocumentReader>>,
) -> Indexer {
    let downloads = store.events().subscribe_events();
    let embedder = Arc::new(LocalEmbedder::new(models));
    let reranker = Arc::new(LocalReranker::new(models));
    let indexer = Indexer::start_indexer(store, events, embedder, Some(reranker), reader);
    indexer.follow_downloads(downloads, is_search_embedder);
    indexer
}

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
