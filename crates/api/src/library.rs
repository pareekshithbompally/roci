//! The library: files the user gave the app (attached to chats or kept in Knowledge), images tools made, saved speech.

use std::collections::HashMap;
use std::path::PathBuf;

use roci_core::library::artifacts::runtime::find_runtime_file;
use roci_core::library::artifacts::{self, Artifact, ArtifactChange, ArtifactPage};
use roci_core::library::assets::{self, FILE_KIND, NewAsset, make_asset_path};
use roci_core::library::gallery::{self, GalleryItem, GalleryKind};
use roci_core::library::{self, AssetId, PageWord};
use roci_core::models::registry::images::{credit_image_model, list_image_model_options};
use roci_core::search::{
    DocumentPages, KnowledgeFile, KnowledgeShow, SearchKind, SearchParams, TextRange, count_knowledge,
    get_knowledge_file, list_knowledge, list_knowledge_files, search_text,
};
use roci_core::sessions::items::ItemCursor;
use roci_core::settings::markup::{MarkupStyle, read_markup_style};
use roci_core::settings::read_settings;
use roci_core::transcription::catalog::ModelCredit;
use serde_json::{Value, json};

use crate::{ApiError, ApiResult, Backend};

/// A kept file a Knowledge search found, with the matched words in its name.
#[derive(Debug, Clone)]
pub struct KnowledgeHit {
    pub file: KnowledgeFile,
    pub name_ranges: Vec<TextRange>,
}

/// One page of a Knowledge search, and the cursor of the next (none at the end).
#[derive(Debug, Clone, Default)]
pub struct KnowledgePage {
    pub hits: Vec<KnowledgeHit>,
    pub next: Option<String>,
}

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
    /// One page of a Gallery folder, newest first, `limit` after `before`, only `tag`'s when given; each image credits its model.
    pub async fn list_gallery(
        &self,
        kind: GalleryKind,
        tag: Option<String>,
        before: Option<ItemCursor>,
        limit: u32,
    ) -> ApiResult<Vec<GalleryEntry>> {
        let items = self
            .store()
            .read_blocking(move |conn| gallery::list_gallery(conn, kind, tag.as_deref(), before.as_ref(), limit))
            .await?;
        self.credit_gallery(items).await
    }

    /// The Gallery item at app path `path` (a file a chat shows), however old; None when it isn't one.
    pub async fn get_gallery_item(&self, path: String) -> ApiResult<Option<GalleryEntry>> {
        let item = self
            .store()
            .read_blocking(move |conn| gallery::get_gallery_item(conn, &path))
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

    /// How many items a Gallery folder holds; only `tag`'s when given.
    pub async fn count_gallery(&self, kind: GalleryKind, tag: Option<String>) -> ApiResult<i64> {
        Ok(self
            .store()
            .read_blocking(move |conn| gallery::count_gallery(conn, kind, tag.as_deref()))
            .await?)
    }

    /// One page of the files kept in Knowledge that `show` picks, with their index state, newest first, after `before`.
    pub async fn list_knowledge(
        &self,
        show: KnowledgeShow,
        before: Option<ItemCursor>,
        limit: u32,
    ) -> ApiResult<Vec<KnowledgeFile>> {
        Ok(self
            .store()
            .read_blocking(move |conn| list_knowledge(conn, show, before.as_ref(), limit))
            .await?)
    }

    /// How many files `show` picks.
    pub async fn count_knowledge(&self, show: KnowledgeShow) -> ApiResult<i64> {
        Ok(self
            .store()
            .read_blocking(move |conn| count_knowledge(conn, show))
            .await?)
    }

    /// One page of the kept files matching `query` that `show` picks, best first, as rows with their matched words.
    pub async fn search_knowledge(
        &self,
        query: String,
        show: KnowledgeShow,
        cursor: Option<String>,
        limit: u32,
    ) -> ApiResult<KnowledgePage> {
        let params = SearchParams {
            query,
            kinds: vec![SearchKind::File],
            cursor,
            limit,
        };
        Ok(self
            .store()
            .read_blocking(move |conn| {
                let page = search_text(conn, &params)?;
                let ids: Vec<String> = page.hits.iter().map(|hit| hit.id.clone()).collect();
                let mut ranges: HashMap<String, Vec<TextRange>> =
                    page.hits.into_iter().map(|hit| (hit.id, hit.title_ranges)).collect();
                let hits = list_knowledge_files(conn, show, &ids)?
                    .into_iter()
                    .map(|file| KnowledgeHit {
                        name_ranges: ranges.remove(&file.id).unwrap_or_default(),
                        file,
                    })
                    .collect();
                Ok(KnowledgePage { hits, next: page.next })
            })
            .await?)
    }

    /// The file kept in Knowledge at `path`, however old; `None` when it isn't kept.
    pub async fn get_knowledge_file(&self, path: String) -> ApiResult<Option<KnowledgeFile>> {
        Ok(self
            .store()
            .read_blocking(move |conn| get_knowledge_file(conn, &path))
            .await?)
    }

    /// The copy in Knowledge of the file at `source` (anywhere on disk), by its content; None when it has none.
    pub async fn find_kept_file(&self, source: String) -> ApiResult<Option<String>> {
        Ok(library::find_kept_copy(self.store(), PathBuf::from(source)).await?.1)
    }

    /// Whether a file is still kept; a chat shows "removed" where it isn't.
    pub async fn has_asset(&self, path: String) -> ApiResult<bool> {
        Ok(self
            .store()
            .read_blocking(move |conn| assets::has_asset(conn, &path))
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

    /// The words on a scanned page (from 1) of the PDF at `path` and where they are; none for a page with text of its own.
    pub async fn read_page_words(&self, path: String, page: u32) -> ApiResult<Vec<PageWord>> {
        Ok(self.inner.indexer.read_page_words(path, page).await?)
    }

    /// Copies the file at `source` into Knowledge (kept, so indexed), its pages searched as pictures too when asked.
    pub async fn add_to_knowledge(
        &self,
        source: String,
        filename: String,
        media_type: String,
        pictures: bool,
    ) -> ApiResult<String> {
        self.copy_file(source, filename, media_type, true, pictures).await
    }

    /// Turns searching a kept file's pages (or the image) as pictures on or off.
    pub async fn set_file_pictures(&self, path: String, on: bool) -> ApiResult<()> {
        Ok(library::set_file_pictures(self.store(), path, on).await?)
    }

    /// Copies a file in as a `file` asset, kept in Knowledge (one copy per content) or left for its chat; returns its path.
    pub(crate) async fn copy_file(
        &self,
        source: String,
        filename: String,
        media_type: String,
        kept: bool,
        pictures: bool,
    ) -> ApiResult<String> {
        let (hash, copy) = library::find_kept_copy(self.store(), PathBuf::from(&source)).await?;
        // Already in Knowledge: that one copy is used, kept or not this time, its pictures turned on when asked.
        if let Some(path) = copy {
            if pictures {
                library::set_file_pictures(self.store(), path.clone(), true).await?;
            }
            return Ok(path);
        }
        let meta = json!({ "name": filename, "mediaType": media_type, "pictures": pictures, "sha256": hash });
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

    /// Saves `text` as the kept text file at `path` (edited in Knowledge); it is indexed again.
    pub async fn save_knowledge_text(&self, path: String, text: String) -> ApiResult<()> {
        Ok(library::save_file_text(self.store(), path, text).await?)
    }

    /// Where the app writes the marked-up PDF at `path`, for `commit_markup`.
    pub async fn make_draft_path(&self, path: String) -> ApiResult<String> {
        let draft = library::make_draft_path(self.store(), path).await?;
        Ok(draft.to_string_lossy().into_owned())
    }

    /// Puts the marked-up draft of the PDF at `path` in its place, whole or not at all; its notes are indexed again.
    pub async fn commit_markup(&self, path: String) -> ApiResult<()> {
        Ok(library::commit_markup(self.store(), path).await?)
    }

    /// The style a PDF was last marked up in.
    pub async fn get_markup_style(&self) -> ApiResult<MarkupStyle> {
        Ok(read_markup_style(&read_settings(self.store()).await?))
    }

    pub async fn save_markup_style(&self, style: MarkupStyle) -> ApiResult<()> {
        Ok(roci_core::settings::save_markup_style(self.store(), style).await?)
    }

    /// An artifact with its page and the earlier pages it keeps.
    pub async fn get_artifact(&self, id: String) -> ApiResult<ArtifactPage> {
        Ok(artifacts::read_artifact(self.store(), id.into()).await?)
    }

    /// The artifact a reply shows by its app path; none when it was deleted.
    pub async fn find_artifact(&self, path: String) -> ApiResult<Option<Artifact>> {
        Ok(artifacts::find_artifact(self.store(), path).await?)
    }

    /// A chat's artifacts, oldest first.
    pub async fn list_chat_artifacts(&self, chat_id: String) -> ApiResult<Vec<Artifact>> {
        Ok(artifacts::list_chat_artifacts(self.store(), chat_id.into()).await?)
    }

    /// Every tag an artifact carries.
    pub async fn list_artifact_tags(&self) -> ApiResult<Vec<String>> {
        Ok(artifacts::list_artifact_tags(self.store()).await?)
    }

    /// Saves the user's edit of a page, based on the version they edited; refused when it changed since.
    pub async fn save_artifact(&self, id: String, based_on: u32, content: String) -> ApiResult<Artifact> {
        let change = ArtifactChange::Content(content);
        Ok(artifacts::change_artifact(self.store(), id.into(), based_on, change, None).await?)
    }

    /// Makes an earlier page the current one; the page it replaces is kept.
    pub async fn restore_artifact(&self, id: String, based_on: u32, version: u32) -> ApiResult<Artifact> {
        Ok(artifacts::restore_artifact(self.store(), id.into(), based_on, version).await?)
    }

    pub async fn set_artifact_title(&self, id: String, title: String) -> ApiResult<()> {
        Ok(artifacts::set_artifact_title(self.store(), id.into(), &title).await?)
    }

    pub async fn set_artifact_tags(&self, id: String, tags: Vec<String>) -> ApiResult<()> {
        Ok(artifacts::set_artifact_tags(self.store(), id.into(), tags).await?)
    }

    /// The page as one standalone file's text, its libraries written into it.
    pub async fn export_artifact(&self, id: String) -> ApiResult<String> {
        Ok(artifacts::export_artifact(self.store(), id.into()).await?)
    }

    /// A bundled library a page loads, by its name; none for any other name.
    pub fn get_artifact_runtime_file(&self, name: String) -> Option<Vec<u8>> {
        find_runtime_file(&name).map(|file| file.bytes.to_vec())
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
