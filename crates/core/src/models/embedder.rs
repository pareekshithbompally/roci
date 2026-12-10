//! Search's embedder: EmbeddingGemma 2 on the in-process engine, owning the model's prompt forms (pictures go in as they are).

use std::sync::Arc;

use super::gpu::Priority;
use super::{LocalEngine, Models, catalog, storage};
use crate::search::Embedder;
use crate::{Error, Paths, Result};

/// Why search matches words only.
const NOT_DOWNLOADED: &str = "search's embedding model isn't downloaded";
/// A query's form for EmbeddingGemma 2's search task.
const QUERY_FORM: &str = "task: search result | query: ";
/// A piece's form: its title is already in its own first line (`pieces`), so the form's title is none.
const PASSAGE_FORM: &str = "title: none | text: ";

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

impl LocalEmbedder {
    /// Runs `embed`, or `Unavailable` until the model is downloaded (a file gone since reads the same).
    fn check_installed<T>(&self, embed: impl FnOnce() -> Result<T>) -> Result<T> {
        if !self.is_installed() {
            return Err(Error::Unavailable(NOT_DOWNLOADED.into()));
        }
        embed().map_err(|error| match error {
            Error::NotFound(_) => Error::Unavailable(NOT_DOWNLOADED.into()),
            other => other,
        })
    }
}

impl Embedder for LocalEmbedder {
    fn embed_passages(&self, passages: &[String], priority: Priority) -> Result<Vec<Vec<f32>>> {
        let formed: Vec<String> = passages.iter().map(|p| format!("{PASSAGE_FORM}{p}")).collect();
        self.check_installed(|| self.engine.embed_texts(&formed, priority))
    }

    fn embed_query(&self, query: &str, priority: Priority) -> Result<Vec<f32>> {
        let formed = [format!("{QUERY_FORM}{query}")];
        let mut vectors = self.check_installed(|| self.engine.embed_texts(&formed, priority))?;
        vectors
            .pop()
            .ok_or_else(|| Error::Internal("the embedder gave no vector".into()))
    }

    fn embed_picture(&self, picture: &[u8], priority: Priority) -> Result<Vec<f32>> {
        self.check_installed(|| self.engine.embed_picture(picture, priority))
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
            embedder.embed_passages(&["hello".into()], Priority::Interactive),
            Err(Error::Unavailable(_))
        ));
        assert!(is_search_embedder("embeddinggemma-2"));
        assert!(!is_search_embedder("gemma-4-e4b"));
    }
}
