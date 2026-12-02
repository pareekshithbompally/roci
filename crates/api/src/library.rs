//! The library: files the user gave the app (attached to chats or kept in Knowledge), images tools made, saved speech.

use roci_core::library::assets::{self, AssetRow, NewAsset};
use roci_core::library::{self, AssetId};
use roci_core::search::DocumentPages;
use roci_core::sessions::items::ItemCursor;

use crate::{ApiResult, Backend};

impl Backend {
    /// Files of `kind` (`file`, `image`, `speech` …), or only the kept ones, newest first, `limit` after `before`.
    pub async fn list_assets(
        &self,
        kind: String,
        kept: bool,
        before: Option<ItemCursor>,
        limit: u32,
    ) -> ApiResult<Vec<AssetRow>> {
        Ok(self
            .store()
            .run_blocking(move |conn| assets::list_assets(conn, &kind, kept, before.as_ref(), limit))
            .await?)
    }

    pub async fn count_assets(&self, kind: String, kept: bool) -> ApiResult<i64> {
        Ok(self
            .store()
            .run_blocking(move |conn| assets::count_assets(conn, &kind, kept))
            .await?)
    }

    /// Whether a file is still kept; a chat shows "removed" where it isn't.
    pub async fn has_asset(&self, path: String) -> ApiResult<bool> {
        Ok(self
            .store()
            .run_blocking(move |conn| assets::has_asset(conn, &path))
            .await?)
    }

    /// Records a file a feature just wrote under app data; returns its id.
    pub async fn create_asset(&self, asset: NewAsset) -> ApiResult<String> {
        Ok(library::create_asset(self.store(), asset).await?.0)
    }

    /// Keep in Knowledge: the attached file at `path` joins the library.
    pub async fn keep_asset(&self, path: String) -> ApiResult<()> {
        Ok(library::keep_asset(self.store(), path).await?)
    }

    /// Deletes a kept file.
    pub async fn delete_asset(&self, id: String) -> ApiResult<()> {
        Ok(library::delete_asset(self.store(), AssetId(id)).await?)
    }

    /// A document's text, page by page.
    pub async fn get_document_pages(&self, path: String) -> ApiResult<DocumentPages> {
        Ok(self.inner.indexer.get_document_pages(path).await?)
    }
}
