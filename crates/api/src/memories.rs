//! Memories: lasting facts about the user and the people and projects in their work.

use roci_core::memories::{self, MemoryGraph, MemoryId, MemoryInput, MemoryRow};

use crate::{ApiResult, Backend};

impl Backend {
    /// Every memory and the entities they are about.
    pub async fn get_memory_graph(&self) -> ApiResult<MemoryGraph> {
        Ok(self
            .store()
            .run_blocking(|conn| memories::get_memory_graph(conn))
            .await?)
    }

    /// Saves a new memory or a memory's changes.
    pub async fn save_memory(&self, input: MemoryInput) -> ApiResult<MemoryRow> {
        Ok(self
            .store()
            .run_blocking(move |conn| memories::save_memory(conn, &input, roci_core::now_ms()))
            .await?)
    }

    pub async fn delete_memory(&self, id: String) -> ApiResult<()> {
        let id = MemoryId(id);
        Ok(self
            .store()
            .run_blocking(move |conn| memories::delete_memory(conn, &id))
            .await?)
    }

    pub async fn delete_all_memories(&self) -> ApiResult<()> {
        Ok(self
            .store()
            .run_blocking(|conn| memories::delete_all_memories(conn))
            .await?)
    }
}
