//! Search: meetings, chats and documents by meaning and words, and the index behind it.

use roci_core::search::{
    ChatSearchHit, FileHit, IndexStats, RELATED_KINDS, RelatedSource, Scope, SearchHit, SearchKind, SearchPage,
    SearchParams, SourceStatus, get_index_stats, list_index_states, list_related_sources, search_text,
};
use roci_core::sessions::items::ItemKind;

use crate::{ApiResult, Backend};

impl Backend {
    /// Meetings, chats, dictations and Knowledge files of `kinds` (all when empty) matching every word of `query`, newest first, a page of
    /// `limit` after `cursor` (a page's `next`); each hit with its matched words' byte ranges.
    pub async fn search(
        &self,
        query: String,
        kinds: Vec<SearchKind>,
        cursor: Option<String>,
        limit: u32,
    ) -> ApiResult<SearchPage> {
        let params = SearchParams {
            query,
            kinds,
            cursor,
            limit,
        };
        Ok(self
            .store()
            .read_blocking(move |conn| search_text(conn, &params))
            .await?)
    }

    /// Meeting passages matching `query`, best first: the best of each meeting, or every match within `meeting_id`.
    pub async fn search_meetings(
        &self,
        query: String,
        limit: u32,
        meeting_id: Option<String>,
    ) -> ApiResult<Vec<SearchHit>> {
        Ok(self
            .inner
            .indexer
            .search_meetings(query, to_usize(limit), meeting_id.map(|id| vec![id]))
            .await?)
    }

    /// Chat passages matching `query`, best first.
    pub async fn search_chats(&self, query: String, limit: u32) -> ApiResult<Vec<ChatSearchHit>> {
        Ok(self.inner.indexer.search_chats(query, to_usize(limit)).await?)
    }

    /// Document passages matching `query`, within `paths` or the whole library.
    pub async fn search_documents(
        &self,
        query: String,
        limit: u32,
        paths: Option<Vec<String>>,
    ) -> ApiResult<Vec<FileHit>> {
        Ok(self
            .inner
            .indexer
            .search_documents(query, to_usize(limit), paths)
            .await?)
    }

    /// Meetings, chats and documents close in meaning to one of them.
    pub async fn list_related_sources(
        &self,
        kind: ItemKind,
        id: String,
        min_score: f64,
        limit: u32,
    ) -> ApiResult<Vec<RelatedSource>> {
        Ok(self
            .store()
            .read_blocking(move |conn| {
                list_related_sources(conn, kind, &id, &RELATED_KINDS, min_score, to_usize(limit))
            })
            .await?)
    }

    pub async fn get_index_stats(&self) -> ApiResult<IndexStats> {
        Ok(self.store().read_blocking(get_index_stats).await?)
    }

    /// Each source of `kind` with its index state.
    pub async fn list_index_states(&self, kind: ItemKind) -> ApiResult<Vec<SourceStatus>> {
        Ok(self
            .store()
            .read_blocking(move |conn| list_index_states(conn, kind))
            .await?)
    }

    /// Clears `scope`'s index and indexes it all again.
    pub async fn rebuild_index(&self, scope: Scope) -> ApiResult<()> {
        Ok(self.inner.indexer.rebuild_index(scope).await?)
    }
}

fn to_usize(n: u32) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}
