//! Search's embedder: the local embedding model (Qwen3 Embedding, `catalog::find_search_embedder`) on the in-process
//! engine, in a GPU turn at the caller's priority (a query someone waits for is Interactive, indexing Background).

use std::sync::Arc;

use super::gpu::Priority;
use super::{LocalEngine, Models, catalog, storage};
use crate::search::Embedder;
use crate::{Error, Paths, Result};

/// Why search matches words only.
const NOT_DOWNLOADED: &str = "search's embedding model isn't downloaded";

/// The local embedding model as search's `Embedder`. Cheap to clone.
#[derive(Clone)]
pub struct LocalEmbedder {
    engine: LocalEngine,
    paths: Arc<Paths>,
}

impl std::fmt::Debug for LocalEmbedder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalEmbedder").finish_non_exhaustive()
    }
}

impl LocalEmbedder {
    pub fn new(models: &Models) -> Self {
        LocalEmbedder {
            engine: models.engine().clone(),
            paths: Arc::clone(&models.paths),
        }
    }
}

/// Whether `model_id` is search's embedding model (its download finishing is what search waits for).
pub fn is_search_embedder(model_id: &str) -> bool {
    catalog::find_search_embedder().is_ok_and(|m| m.id == model_id)
}

impl Embedder for LocalEmbedder {
    /// `Error::Unavailable` until the model is downloaded (the engine's `NotFound` for a file gone since is read the
    /// same way).
    fn embed_texts(&self, texts: &[String], priority: Priority) -> Result<Vec<Vec<f32>>> {
        if !self.is_installed() {
            return Err(Error::Unavailable(NOT_DOWNLOADED.into()));
        }
        self.engine.embed_texts(texts, priority).map_err(|error| match error {
            Error::NotFound(_) => Error::Unavailable(NOT_DOWNLOADED.into()),
            other => other,
        })
    }

    fn is_installed(&self) -> bool {
        catalog::find_search_embedder().is_ok_and(|model| storage::is_installed(&self.paths, model))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::Events;

    #[test]
    fn without_its_model_search_is_told_to_match_words_only() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths {
            app_data: dir.path().to_path_buf(),
            database: dir.path().join("db.sqlite"),
            resources: dir.path().join("resources"),
            logs: dir.path().join("logs"),
            downloads: dir.path().join("downloads"),
            llama_server: None,
        };
        let embedder = LocalEmbedder::new(&Models::new(paths, Events::new()));
        assert!(!embedder.is_installed());
        assert!(matches!(
            embedder.embed_texts(&["hello".into()], Priority::Interactive),
            Err(Error::Unavailable(_))
        ));
        assert!(is_search_embedder("qwen3-embedding-0.6b"));
        assert!(!is_search_embedder("gemma-4-e4b"));
    }
}
