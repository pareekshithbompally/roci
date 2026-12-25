//! Kept files: each is one `assets` row and one file in `assets/`, and deleting the row is what deletes the file.

pub mod artifacts;
pub mod assets;
pub mod gallery;

use std::path::{Path, PathBuf};

use crate::events::Event;
use crate::store::Store;
use crate::{Result, define_id, new_id, now_ms};
use assets::{FILE_KIND, NewAsset};

define_id!(
    /// One kept file: an `assets` row.
    AssetId
);

/// The one folder every kept file lives in, relative to app data; a file there without a row is a stray and is swept.
pub const ASSETS_DIR: &str = "assets";
/// The folders files lived in by kind before v17, moved into `ASSETS_DIR` at the first open after the upgrade.
pub(crate) const OLD_DIRS: &[&str] = &["recordings", "images", "speech"];

/// A word OCR read on a scanned page: its line, from 0, and its box in the page's points from the bottom left.
#[derive(Debug, Clone, PartialEq)]
pub struct PageWord {
    pub text: String,
    pub line: u32,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Reads documents that aren't plain text (PDFKit, Vision, AppKit; docs/adr/0002); without one they aren't indexed.
pub trait DocumentReader: Send + Sync {
    /// A PDF's text, one string per page in order; a scanned page is read by OCR, a page with no text is empty.
    fn read_pdf_pages(&self, path: &Path) -> Result<Vec<String>>;
    /// What is written on each of a PDF's pages in notes and text boxes, in order; empty for a page with none.
    fn read_pdf_notes(&self, path: &Path) -> Result<Vec<String>>;
    /// The words OCR reads on a scanned PDF page (from 1), as `read_pdf_pages` has them; none for a page with text.
    fn read_page_words(&self, path: &Path, page: u32) -> Result<Vec<PageWord>>;
    /// Any other document's text whole: Word, RTF, HTML or OpenDocument converted, an image read by OCR.
    fn read_text(&self, path: &Path) -> Result<String>;
    /// A PDF page (from 1) or an image (`page` none) as a PNG whose longer side is at most `max_side` pixels.
    fn read_picture(&self, path: &Path, page: Option<u32>, max_side: u32) -> Result<Vec<u8>>;
}

/// The hash of the file at `source` (anywhere on disk), and the kept file with the same content if there is one.
pub async fn find_kept_copy(store: &Store, source: PathBuf) -> Result<(String, Option<String>)> {
    let hash = tokio::task::spawn_blocking(move || crate::models::storage::hash_file_sha256(&source))
        .await
        .map_err(|e| crate::Error::Io(std::io::Error::other(e)))??;
    let key = hash.clone();
    let kept = store
        .read_blocking(move |conn| assets::find_kept_by_hash(conn, &key))
        .await?;
    Ok((hash, kept))
}

/// Saves a file a feature just wrote (unclaimed until a chat save that references it claims it); returns its id.
pub async fn create_asset(store: &Store, asset: NewAsset) -> Result<AssetId> {
    let kind = asset.kind.clone();
    let id = store
        .write_blocking(move |conn| {
            let id = AssetId::new_random();
            assets::create_asset(conn, &id, &asset, now_ms())?;
            Ok(id)
        })
        .await?;
    if kind == FILE_KIND {
        store.events().send_event(Event::FileAdded {
            asset_id: id.to_string(),
        });
    }
    store.events().send_event(Event::AssetsChanged { kind });
    Ok(id)
}

/// A file the app made (a tool's image or audio, a reply read aloud), to keep: its row's fields and its bytes.
pub struct NewFile<'a> {
    /// Its asset kind (`IMAGE_KIND`, `AUDIO_KIND`, `SPEECH_KIND`, `ARTIFACT_KIND`).
    pub kind: &'a str,
    pub bytes: &'a [u8],
    pub media_type: &'a str,
    pub duration_seconds: Option<f64>,
    /// Its kind's one stored shape (`ImageFacts`, `AudioFacts`, `ArtifactFacts`) as JSON.
    pub meta: String,
    /// Kept on its own (a saved reply); else a chat claims it.
    pub kept: bool,
}

/// Writes a file the app made into the assets folder with its row (a file whose row failed goes); returns its id and app path.
pub async fn save_file(store: &Store, file: NewFile<'_>) -> Result<(AssetId, String)> {
    let name = format!("{}.{}", new_id(), file_extension(file.media_type));
    let folder = store.paths().app_data.join(ASSETS_DIR);
    tokio::fs::create_dir_all(&folder).await?;
    let path = folder.join(&name);
    tokio::fs::write(&path, file.bytes).await?;
    let asset = NewAsset {
        kind: file.kind.into(),
        path: format!("{ASSETS_DIR}/{name}"),
        preview_path: None,
        duration_seconds: file.duration_seconds,
        meta: Some(file.meta),
        kept: file.kept,
    };
    let app_path = asset.path.clone();
    match create_asset(store, asset).await {
        Ok(id) => Ok((id, app_path)),
        Err(error) => {
            let _ = tokio::fs::remove_file(&path).await;
            Err(error)
        }
    }
}

/// The extension a made file of `media_type` is saved with.
fn file_extension(media_type: &str) -> &'static str {
    match media_type {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "audio/wav" | "audio/x-wav" | "audio/wave" => "wav",
        "audio/mpeg" | "audio/mp3" => "mp3",
        "audio/ogg" => "ogg",
        "audio/aac" => "aac",
        "audio/flac" => "flac",
        "audio/mp4" => "m4a",
        "text/html" => "html",
        _ => "bin",
    }
}

/// Keep in Knowledge: the attached file at `path` joins the library (and its index, if it isn't there yet).
pub async fn keep_asset(store: &Store, path: String) -> Result<()> {
    let id = store
        .write_blocking(move |conn| assets::keep_asset(conn, &path))
        .await?;
    store.events().send_event(Event::FileAdded {
        asset_id: id.to_string(),
    });
    Ok(())
}

/// Turns searching a kept file as pictures on or off; it is indexed again (pictures added, or their pieces removed).
pub async fn set_file_pictures(store: &Store, path: String, on: bool) -> Result<()> {
    let id = store
        .write_blocking(move |conn| assets::set_file_pictures(conn, &path, on))
        .await?;
    store.events().send_event(Event::FileAdded {
        asset_id: id.to_string(),
    });
    Ok(())
}

/// Where a new version of the kept file at `target` is written before it takes its place.
fn draft_of(target: &Path) -> PathBuf {
    target.with_extension("saving")
}

/// Writes `text` beside `target`, then swaps it in, so a crash mid-write never leaves the file half written.
pub(crate) fn swap_file(target: &Path, text: &str) -> std::io::Result<()> {
    let draft = draft_of(target);
    std::fs::write(&draft, text)?;
    std::fs::rename(&draft, target)
}

/// Writes `text` over the kept text file at `path`.
pub async fn save_file_text(store: &Store, path: String, text: String) -> Result<()> {
    let draft = make_draft_path(store, path.clone()).await?;
    tokio::fs::write(draft, text).await?;
    let asset_id = commit_draft(store, path).await?.to_string();
    store.events().send_event(Event::FileAdded { asset_id });
    Ok(())
}

/// Keeps the marked-up draft of the PDF at `path`; only its notes are indexed again, as its own words can't have changed.
pub async fn commit_markup(store: &Store, path: String) -> Result<()> {
    let asset_id = commit_draft(store, path).await?.to_string();
    store.events().send_event(Event::FileMarked { asset_id });
    Ok(())
}

/// Where a new version of the kept file at `path` is written, to take its place whole.
pub async fn make_draft_path(store: &Store, path: String) -> Result<PathBuf> {
    let target = store.paths().app_data.join(&path);
    store.read_blocking(move |conn| assets::file_id(conn, &path)).await?;
    Ok(draft_of(&target))
}

/// Puts the draft of the kept file at `path` in its place, whole or not at all; its content hash follows.
async fn commit_draft(store: &Store, path: String) -> Result<AssetId> {
    let target = store.paths().app_data.join(&path);
    let hash = tokio::task::spawn_blocking(move || {
        std::fs::rename(draft_of(&target), &target)?;
        crate::models::storage::hash_file_sha256(&target)
    })
    .await
    .map_err(|e| crate::Error::Io(std::io::Error::other(e)))??;
    store
        .write_blocking(move |conn| assets::set_file_hash(conn, &path, &hash))
        .await
}

/// Deletes a file the person sees; a meeting's recording goes with its meeting.
pub async fn delete_asset(store: &Store, id: AssetId) -> Result<()> {
    let root = store.paths().app_data.clone();
    let deleted = store
        .write_blocking(move |conn| {
            let kind = assets::delete_shown_asset(conn, &id)?;
            if kind.is_some() {
                assets::remove_queued_files(conn, &root);
            }
            Ok(kind)
        })
        .await?;
    if let Some(kind) = deleted {
        store.events().send_event(Event::AssetsChanged { kind });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::testing::open_test_store_at;

    /// A save swaps in whole and follows with its hash; with no draft the file stays as it was.
    #[tokio::test]
    async fn a_draft_takes_the_files_place_or_leaves_it_alone() {
        let folder = tempfile::tempdir().unwrap();
        let store = open_test_store_at(folder.path().to_path_buf());
        let file = NewFile {
            kind: FILE_KIND,
            bytes: b"first",
            media_type: "text/html",
            duration_seconds: None,
            meta: r#"{"name":"Plan"}"#.into(),
            kept: true,
        };
        let (_, path) = save_file(&store, file).await.unwrap();
        let kept = folder.path().join(&path);
        assert!(commit_markup(&store, path.clone()).await.is_err());
        assert_eq!(std::fs::read(&kept).unwrap(), b"first");

        let draft = make_draft_path(&store, path.clone()).await.unwrap();
        std::fs::write(&draft, "second").unwrap();
        commit_markup(&store, path.clone()).await.unwrap();
        assert_eq!(std::fs::read(&kept).unwrap(), b"second");
        assert!(!draft.exists());
        let (_, copy) = find_kept_copy(&store, kept).await.unwrap();
        assert_eq!(copy, Some(path), "found again by what it holds now");
    }
}
