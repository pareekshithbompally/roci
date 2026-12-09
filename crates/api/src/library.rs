//! The library: files the user gave the app (attached to chats or kept in Knowledge), images tools made, saved speech.

use std::path::PathBuf;

use roci_core::library::assets::{self, FILE_KIND, NewAsset, make_asset_path};
use roci_core::library::gallery::{self, GalleryItem, GalleryKind};
use roci_core::library::{self, AssetId};
use roci_core::models::registry::images::{credit_image_model, list_image_model_options};
use roci_core::search::{DocumentPages, KnowledgeFile, list_knowledge};
use roci_core::sessions::items::ItemCursor;
use roci_core::transcription::catalog::ModelCredit;
use serde_json::{Value, json};

use crate::{ApiError, ApiResult, Backend};

/// A Gallery item as the Gallery shows it: its stored item and, for an image, the credit for the model that made it.
#[derive(Debug)]
pub struct GalleryEntry {
    pub item: GalleryItem,
    pub model: Option<ModelCredit>,
}

/// A note's file type: Markdown, indexed like any text file.
const NOTE_MEDIA_TYPE: &str = "text/markdown";

/// Writes a file off the async runtime: `write` gets the target, its folder made first.
async fn write_file(
    target: PathBuf,
    write: impl FnOnce(&std::path::Path) -> std::io::Result<()> + Send + 'static,
) -> ApiResult<()> {
    tokio::task::spawn_blocking(move || {
        if let Some(folder) = target.parent() {
            std::fs::create_dir_all(folder)?;
        }
        write(&target)
    })
    .await
    .map_err(|e| ApiError::new("internal", e.to_string()))?
    .map_err(|e| ApiError::new("io", e.to_string()))
}

impl Backend {
    /// One page of a Gallery folder, newest first, `limit` after `before`; each image credits its model.
    pub async fn list_gallery(
        &self,
        kind: GalleryKind,
        before: Option<ItemCursor>,
        limit: u32,
    ) -> ApiResult<Vec<GalleryEntry>> {
        let items = self
            .store()
            .run_blocking(move |conn| gallery::list_gallery(conn, kind, before.as_ref(), limit))
            .await?;
        self.credit_gallery(items).await
    }

    /// The Gallery item at app path `path` (an image a chat shows), however old; None when it isn't one.
    pub async fn get_gallery_item(&self, path: String) -> ApiResult<Option<GalleryEntry>> {
        let item = self
            .store()
            .run_blocking(move |conn| gallery::get_gallery_item(conn, &path))
            .await?;
        Ok(self.credit_gallery(item.into_iter().collect()).await?.pop())
    }

    /// Each image with the credit for the model that made it, named as Default Models names it.
    async fn credit_gallery(&self, items: Vec<GalleryItem>) -> ApiResult<Vec<GalleryEntry>> {
        let (_, providers) = self.read_settings_and_providers().await?;
        let options = list_image_model_options(&self.inner.models_dev.get_catalog(), &providers);
        Ok(items
            .into_iter()
            .map(|item| GalleryEntry {
                model: item
                    .image
                    .as_ref()
                    .map(|facts| credit_image_model(&facts.provider, &facts.model, &options, &providers)),
                item,
            })
            .collect())
    }

    /// How many items a Gallery folder holds.
    pub async fn count_gallery(&self, kind: GalleryKind) -> ApiResult<i64> {
        Ok(self
            .store()
            .run_blocking(move |conn| gallery::count_gallery(conn, kind))
            .await?)
    }

    /// The files kept in Knowledge with their index state, newest first, at most `limit`.
    pub async fn list_knowledge(&self, limit: u32) -> ApiResult<Vec<KnowledgeFile>> {
        Ok(self
            .store()
            .run_blocking(move |conn| list_knowledge(conn, None, limit))
            .await?)
    }

    /// The file kept in Knowledge at `path`, however old; `None` when it isn't kept.
    pub async fn get_knowledge_file(&self, path: String) -> ApiResult<Option<KnowledgeFile>> {
        let mut found = self
            .store()
            .run_blocking(move |conn| list_knowledge(conn, Some(&path), 1))
            .await?;
        Ok(found.pop())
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

    /// Copies the file at `source` into Knowledge (kept, so indexed); returns its app path.
    pub async fn add_to_knowledge(&self, source: String, filename: String, media_type: String) -> ApiResult<String> {
        self.copy_file(source, filename, media_type, true).await
    }

    /// Copies the file at `source` into the app's files as a `file` asset, kept in Knowledge (one copy of the same
    /// content) or left for the chat that sends it to claim; returns its app path.
    pub(crate) async fn copy_file(
        &self,
        source: String,
        filename: String,
        media_type: String,
        kept: bool,
    ) -> ApiResult<String> {
        let mut meta = json!({ "name": filename, "mediaType": media_type });
        if kept {
            let (hash, copy) = library::find_kept_copy(self.store(), PathBuf::from(&source)).await?;
            if let Some(path) = copy {
                return Ok(path);
            }
            meta["sha256"] = json!(hash);
        }
        let path = make_asset_path(&filename);
        let target = self.store().paths().app_data.join(&path);
        write_file(target, move |to| std::fs::copy(source, to).map(|_| ())).await?;
        self.record_file(path, meta, kept).await
    }

    /// Saves `text` (an answer) as a Markdown note in Knowledge, kept and indexed; returns its app path.
    pub async fn save_to_knowledge(&self, title: String, text: String) -> ApiResult<String> {
        let path = make_asset_path("note.md");
        let target = self.store().paths().app_data.join(&path);
        write_file(target, move |to| std::fs::write(to, text)).await?;
        let meta = json!({ "name": format!("{}.md", title.trim()), "mediaType": NOTE_MEDIA_TYPE, "note": true });
        self.record_file(path, meta, true).await
    }

    /// An app path (`assets/…`, as the backend gave it) as the file on disk, for a viewer that opens it.
    pub fn resolve_file(&self, path: String) -> String {
        self.store().paths().app_data.join(path).display().to_string()
    }

    /// Records a file just written at `path` (announced, so it is indexed); returns its path.
    async fn record_file(&self, path: String, meta: Value, kept: bool) -> ApiResult<String> {
        let asset = NewAsset {
            kind: FILE_KIND.into(),
            path: path.clone(),
            preview_path: None,
            duration_seconds: None,
            meta: Some(meta.to_string()),
            kept,
        };
        library::create_asset(self.store(), asset).await?;
        Ok(path)
    }
}
