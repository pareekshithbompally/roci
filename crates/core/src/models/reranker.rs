//! Search's reranker (Settings › Default Models › Refine results): the local reranking model (Qwen3 Reranker,
//! `catalog::find_search_reranker`) on the in-process engine, in a GPU turn at the caller's priority.

use std::sync::Arc;

use super::gpu::Priority;
use super::{LocalEngine, Models, catalog, storage};
use crate::search::Reranker;
use crate::{Paths, Result};

/// The local reranking model as search's `Reranker`. Cheap to clone.
#[derive(Clone)]
pub struct LocalReranker {
    engine: LocalEngine,
    paths: Arc<Paths>,
}

impl std::fmt::Debug for LocalReranker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalReranker").finish_non_exhaustive()
    }
}

impl LocalReranker {
    pub fn new(models: &Models) -> Self {
        LocalReranker {
            engine: models.engine().clone(),
            paths: Arc::clone(&models.paths),
        }
    }
}

impl Reranker for LocalReranker {
    fn rerank(&self, query: &str, passages: &[String], priority: Priority) -> Result<Vec<f64>> {
        self.engine.rerank_texts(query, passages, priority)
    }

    fn is_installed(&self) -> bool {
        catalog::find_search_reranker().is_ok_and(|model| storage::is_installed(&self.paths, model))
    }
}
