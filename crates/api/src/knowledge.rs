//! Knowledge: the people, organizations and projects meetings mention, and how they relate.

use roci_core::knowledge::{self, EntityDetail, EntityHit, EntityId, GraphView};

use crate::{ApiResult, Backend};

impl Backend {
    /// Entities whose name matches `query`.
    pub async fn find_entities(&self, query: String, limit: i64) -> ApiResult<Vec<EntityHit>> {
        let found = self
            .store()
            .read_blocking(move |conn| knowledge::find_entities(conn, &query, limit))
            .await?;
        Ok(found.into_iter().map(|f| f.entity).collect())
    }

    /// One entity with its facts, relations and meetings; None when it is gone.
    pub async fn get_entity(&self, id: String) -> ApiResult<Option<EntityDetail>> {
        let id = EntityId(id);
        Ok(self
            .store()
            .read_blocking(move |conn| knowledge::get_entity(conn, &id))
            .await?)
    }

    /// The graph around `focus` (an entity id), or the whole graph's top `limit` nodes.
    pub async fn get_knowledge_graph(&self, focus: Option<String>, limit: i64) -> ApiResult<GraphView> {
        Ok(self
            .store()
            .read_blocking(move |conn| knowledge::get_knowledge_graph(conn, focus.as_deref(), limit))
            .await?)
    }
}
