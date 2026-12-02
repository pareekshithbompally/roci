//! Kept files (recordings, images, attachments, library documents): one `assets` row and one folder.
//!
//! Every kept file is one `assets` row in one folder, `assets/`, named by its row: its `kind` (recording, image, speech,
//! video, file) says what it is, never its folder. A row has at most one parent (a meeting or a chat), or is `kept` in the
//! Knowledge library; deleting the row queues the file, `assets::drain_files` removes it.
//!
//! The `assets` functions take a connection; the ones here take the store, for writes that announce an event or remove
//! files after their commit.

pub mod assets;

use std::path::Path;

use crate::events::Event;
use crate::store::Store;
use crate::{Result, define_id, now_ms};
use assets::{FILE_KIND, NewAsset};

define_id!(
    /// One kept file: an `assets` row.
    AssetId
);

/// The one folder every kept file lives in, relative to app data; a file there without a row is a stray and is swept.
/// A folder inside it is a recording's tracks.
pub const ASSETS_DIR: &str = "assets";
/// The folders files lived in by kind before v17, moved into `ASSETS_DIR` at the first open after the upgrade.
pub(crate) const OLD_DIRS: &[&str] = &["recordings", "images", "speech"];

/// Reads a PDF's text, one string per page. The Mac app implements it with PDFKit (docs/adr/0002); without one,
/// PDFs are not indexed.
pub trait DocumentReader: Send + Sync {
    /// The text of each page, in order; a page with no text layer is an empty string.
    fn read_pdf_pages(&self, path: &Path) -> Result<Vec<String>>;
}

/// Saves a file a feature just wrote (unclaimed until a chat save that references it claims it); returns its id. A file
/// you gave (kind `file`) is announced, for the index.
pub async fn create_asset(store: &Store, asset: NewAsset) -> Result<AssetId> {
    let file = asset.kind == FILE_KIND;
    let id = store
        .run_blocking(move |conn| {
            let id = AssetId::new_random();
            assets::create_asset(conn, &id, &asset, now_ms())?;
            Ok(id)
        })
        .await?;
    if file {
        store.events().send_event(Event::FileAdded {
            asset_id: id.to_string(),
        });
    }
    Ok(id)
}

/// Keep in Knowledge: the attached file at `path` joins the library (and its index, if it isn't there yet).
pub async fn keep_asset(store: &Store, path: String) -> Result<()> {
    let id = store.run_blocking(move |conn| assets::keep_asset(conn, &path)).await?;
    store.events().send_event(Event::FileAdded {
        asset_id: id.to_string(),
    });
    Ok(())
}

/// Deletes a kept file (a library document, saved speech; its file after commit); files a meeting or chat owns go with
/// their parent.
pub async fn delete_asset(store: &Store, id: AssetId) -> Result<()> {
    let root = store.paths().app_data.clone();
    store
        .run_blocking(move |conn| {
            if assets::delete_kept_asset(conn, &id)? {
                assets::remove_queued_files(conn, &root);
            }
            Ok(())
        })
        .await
}
