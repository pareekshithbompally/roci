//! The asset rows and their files: create, claim, list, keep and delete rows; drain queued files; and at open, move old
//! folders in, write inline attachments out and sweep strays.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime};

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::library::{ASSETS_DIR, AssetId, OLD_DIRS};
use crate::meetings::{MeetingId, TodoId};
use crate::sessions::SessionId;
use crate::sessions::items::ItemCursor;
use crate::{Error, Result, new_id, now_ms};

/// The kind of a file you gave (an attachment, or a document in the library).
pub const FILE_KIND: &str = "file";
/// An image a tool made (or the old app's chat drew).
pub const IMAGE_KIND: &str = "image";
/// Audio a tool made.
pub const AUDIO_KIND: &str = "audio";
/// A reply read aloud and saved (the old app's Save in Read Aloud).
pub const SPEECH_KIND: &str = "speech";
/// A `file` row the index reads: PDF, text, JSON, Word, RTF, ODT or an image (OCR); `is_plain_text` splits them.
pub(crate) const DOCUMENT: &str = "(json_extract(meta, '$.mediaType') IN ('application/pdf', 'application/json',
    'application/rtf', 'application/msword', 'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
    'application/vnd.oasis.opendocument.text')
    OR json_extract(meta, '$.mediaType') LIKE 'text/%' OR json_extract(meta, '$.mediaType') LIKE 'image/%')";

/// Whether a document is read as it is (text, JSON), not by the document reader; RTF and HTML are converted.
pub(crate) fn is_plain_text(media_type: &str) -> bool {
    media_type == "application/json"
        || (media_type.starts_with("text/") && !matches!(media_type, "text/rtf" | "text/html"))
}

/// A file's own name (its path when it records none).
pub(crate) const FILE_NAME: &str = "COALESCE(json_extract(meta, '$.name'), path)";
/// How long an unclaimed asset or an untracked file waits for its owner (a save in flight, an import half done).
const UNCLAIMED_GRACE_MS: i64 = 24 * 60 * 60 * 1000;

/// A recording's path, from its file name.
pub fn build_recording_path(filename: &str) -> String {
    format!("{ASSETS_DIR}/{filename}")
}

/// A recording's file name, as the meeting screens and the audio core name it.
pub fn extract_recording_filename(path: &str) -> String {
    path.strip_prefix(ASSETS_DIR)
        .and_then(|rest| rest.strip_prefix('/'))
        .unwrap_or(path)
        .to_string()
}

pub fn insert_recording(
    conn: &Connection,
    id: &AssetId,
    meeting_id: &MeetingId,
    filename: &str,
    created_at: i64,
) -> Result<()> {
    conn.execute(
        "INSERT INTO assets (id, kind, path, meeting_id, created_at) VALUES (?1, 'recording', ?2, ?3, ?4)",
        rusqlite::params![id, build_recording_path(filename), meeting_id, created_at],
    )?;
    Ok(())
}

/// A file a feature just wrote: unclaimed until a chat save that references it claims it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct NewAsset {
    pub kind: String,
    pub path: String,
    pub preview_path: Option<String>,
    pub duration_seconds: Option<f64>,
    /// JSON the kind defines (an image: prompt, model, aspect ratio).
    pub meta: Option<String>,
    /// Kept in the Knowledge library: no parent ever claims it and no sweep takes it.
    #[serde(default)]
    pub kept: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct AssetRow {
    pub id: AssetId,
    pub kind: String,
    pub path: String,
    pub preview_path: Option<String>,
    pub meeting_id: Option<MeetingId>,
    pub chat_id: Option<SessionId>,
    pub duration_seconds: Option<f64>,
    pub meta: Option<String>,
    pub created_at: i64,
}

/// A scheduled to-do notice whose reminder was deleted with its parent; the app removes it from macOS.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct OwedNotice {
    pub id: i64,
    pub todo_id: TodoId,
}

/// `assets/name`: the only shape an asset path may take.
fn is_managed(path: &str) -> bool {
    let mut parts = Path::new(path).components();
    let folder = parts.next().and_then(|c| match c {
        Component::Normal(name) => name.to_str(),
        _ => None,
    });
    let name_ok = matches!(parts.next(), Some(Component::Normal(_)));
    name_ok && parts.next().is_none() && folder == Some(ASSETS_DIR)
}

pub fn create_asset(conn: &Connection, id: &AssetId, asset: &NewAsset, created_at: i64) -> Result<()> {
    let paths_ok = is_managed(&asset.path) && asset.preview_path.as_deref().is_none_or(is_managed);
    if asset.kind.is_empty() || !paths_ok {
        return Err(Error::InvalidInput(format!(
            "Refused asset {} ({})",
            asset.path, asset.kind
        )));
    }
    conn.execute(
        "INSERT INTO assets (id, kind, path, preview_path, duration_seconds, meta, created_at, kept) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        rusqlite::params![
            id,
            asset.kind,
            asset.path,
            asset.preview_path,
            asset.duration_seconds,
            asset.meta,
            created_at,
            asset.kept
        ],
    )?;
    Ok(())
}

/// Inside a chat save: the chat claims the unclaimed files its messages reference, and drops the ones they no longer do. A
/// file kept in the library stays the library's, whichever chats show it.
pub fn sync_chat_assets(tx: &Connection, chat_id: &SessionId, paths: &[String]) -> Result<()> {
    let paths_json = serde_json::to_string(paths)?;
    tx.execute(
        "UPDATE assets SET chat_id = ?1
         WHERE chat_id IS NULL AND meeting_id IS NULL AND kept = 0 AND path IN (SELECT value FROM json_each(?2))",
        rusqlite::params![chat_id, paths_json],
    )?;
    tx.execute(
        "DELETE FROM assets WHERE chat_id = ?1 AND path NOT IN (SELECT value FROM json_each(?2))",
        rusqlite::params![chat_id, paths_json],
    )?;
    Ok(())
}

/// One kind's files, newest first, after the cursor (each an index read on `idx_assets_listing`).
const PAGE: &str =
    "SELECT id, kind, path, preview_path, meeting_id, chat_id, duration_seconds, meta, created_at FROM assets
     WHERE kind = ?1 AND (created_at < ?2 OR (created_at = ?2 AND id < ?3)) ORDER BY created_at DESC, id DESC LIMIT ?4";
/// One kind's kept files (library documents, saved speech), newest first, after the cursor.
const KEPT_PAGE: &str = "SELECT id, kind, path, preview_path, meeting_id, chat_id, duration_seconds, meta, created_at FROM assets
     WHERE kind = ?1 AND kept = 1 AND (created_at < ?2 OR (created_at = ?2 AND id < ?3)) ORDER BY created_at DESC, id DESC LIMIT ?4";

/// One page of `kind`'s files (only the kept ones when `kept`), newest first, after `before` (the last row of the page
/// before): a Gallery folder or the Knowledge library.
pub fn list_assets(
    conn: &Connection,
    kind: &str,
    kept: bool,
    before: Option<&ItemCursor>,
    limit: u32,
) -> Result<Vec<AssetRow>> {
    let (at, id) = before.map_or((i64::MAX, String::new()), |c| (c.at, c.id.clone()));
    let rows = conn
        .prepare(if kept { KEPT_PAGE } else { PAGE })?
        .query_map(rusqlite::params![kind, at, id, limit], |row| {
            Ok(AssetRow {
                id: row.get(0)?,
                kind: row.get(1)?,
                path: row.get(2)?,
                preview_path: row.get(3)?,
                meeting_id: row.get(4)?,
                chat_id: row.get(5)?,
                duration_seconds: row.get(6)?,
                meta: row.get(7)?,
                created_at: row.get(8)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// The kept file whose content hash (meta `sha256`) is `hash`: Knowledge keeps one copy of the same file.
pub fn find_kept_by_hash(conn: &Connection, hash: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT path FROM assets WHERE kind = ?1 AND kept = 1 AND json_extract(meta, '$.sha256') = ?2 LIMIT 1",
            [FILE_KIND, hash],
            |row| row.get(0),
        )
        .optional()?)
}

/// How many files of `kind` there are, or only its kept ones (the Gallery's "N images").
pub fn count_assets(conn: &Connection, kind: &str, kept: bool) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM assets WHERE kind = ?1 AND (kept = 1 OR ?2 = 0)",
        rusqlite::params![kind, kept],
        |row| row.get(0),
    )?)
}

/// Which of `paths` still have their file (a row): a chat shows the rest as removed.
pub fn list_present_paths(conn: &Connection, paths: &[String]) -> Result<HashSet<String>> {
    let paths = serde_json::to_string(paths)?;
    let present = conn
        .prepare("SELECT path FROM assets WHERE path IN (SELECT value FROM json_each(?1))")?
        .query_map([paths], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(present)
}

/// Whether a file is still kept (its row exists); a chat shows "removed" where it isn't.
pub fn has_asset(conn: &Connection, path: &str) -> Result<bool> {
    Ok(conn.prepare("SELECT 1 FROM assets WHERE path = ?1")?.exists([path])?)
}

/// Deletes a file the person sees (a library document, a Gallery image or audio, a chat's too): its row goes, and the
/// triggers queue the file and take its passages and index state; a chat shows "removed" in its place. A meeting's
/// recording goes only with its meeting, so it is left alone here. Returns the kind that went.
pub fn delete_shown_asset(conn: &Connection, id: &AssetId) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "DELETE FROM assets WHERE id = ?1 AND meeting_id IS NULL RETURNING kind",
            [id],
            |row| row.get(0),
        )
        .optional()?)
}

/// Keeps a chat's attached file in the Knowledge library: no chat owns it any more, so it outlives the chat; the chats that
/// show it still do (its vectors are marked kept by trigger). Returns its id; not found when the path is no file (deleted).
pub fn keep_asset(conn: &Connection, path: &str) -> Result<AssetId> {
    let id: AssetId = conn.query_row(
        "SELECT id FROM assets WHERE path = ?1 AND kind = ?2",
        [path, FILE_KIND],
        |row| row.get(0),
    )?;
    conn.execute("UPDATE assets SET chat_id = NULL, kept = 1 WHERE id = ?1", [&id])?;
    Ok(id)
}

/// Turns searching the file at `path` as pictures on or off and leaves it to be indexed again; returns its id.
pub fn set_file_pictures(conn: &Connection, path: &str, on: bool) -> Result<AssetId> {
    let id: AssetId = conn.query_row(
        "SELECT id FROM assets WHERE path = ?1 AND kind = ?2",
        [path, FILE_KIND],
        |row| row.get(0),
    )?;
    conn.execute(
        "UPDATE assets SET meta = json_set(COALESCE(meta, '{}'), '$.pictures', json(?2)) WHERE id = ?1",
        rusqlite::params![id, if on { "true" } else { "false" }],
    )?;
    conn.execute(
        "UPDATE index_state SET state = 'pending' WHERE owner_kind = 'file' AND owner_id = ?1",
        [&id],
    )?;
    Ok(id)
}

/// The id of the file asset at `path`; not found when no file is there.
pub fn file_id(conn: &Connection, path: &str) -> Result<AssetId> {
    Ok(conn.query_row(
        "SELECT id FROM assets WHERE path = ?1 AND kind = ?2",
        [path, FILE_KIND],
        |row| row.get(0),
    )?)
}

/// Records the new content hash of the file at `path` (its words were edited) and leaves it to be indexed again.
pub fn set_file_hash(conn: &Connection, path: &str, hash: &str) -> Result<AssetId> {
    let id = file_id(conn, path)?;
    conn.execute(
        "UPDATE assets SET meta = json_set(COALESCE(meta, '{}'), '$.sha256', ?2) WHERE id = ?1",
        rusqlite::params![id, hash],
    )?;
    conn.execute(
        "UPDATE index_state SET state = 'pending' WHERE owner_kind = 'file' AND owner_id = ?1",
        [&id],
    )?;
    Ok(id)
}

/// The scheduled to-do notices owed a cancel, their reminders deleted with their parents.
pub fn list_owed_notices(conn: &Connection) -> Result<Vec<OwedNotice>> {
    let rows = conn
        .prepare("SELECT id, ref FROM purge_queue WHERE kind = 'notice'")?
        .query_map([], |row| {
            Ok(OwedNotice {
                id: row.get(0)?,
                todo_id: row.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// The notices the app removed from macOS, no longer owed.
pub fn clear_notices(conn: &Connection, ids: &[i64]) -> Result<()> {
    let ids_json = serde_json::to_string(ids)?;
    conn.execute(
        "DELETE FROM purge_queue WHERE kind = 'notice' AND id IN (SELECT value FROM json_each(?1))",
        [ids_json],
    )?;
    Ok(())
}

/// An app-data path made only of plain names; anything absolute or climbing out is refused.
fn resolve_path(root: &Path, path: &str) -> Option<PathBuf> {
    let relative = Path::new(path);
    let plain = relative.components().all(|c| matches!(c, Component::Normal(_)));
    (plain && relative.components().count() >= 2).then(|| root.join(relative))
}

/// Removes one queued file. Gone already counts as removed; a path an asset owns again is left alone.
fn remove_queued_file(conn: &Connection, root: &Path, path: &str) -> bool {
    let owned = conn
        .query_row(
            "SELECT 1 FROM assets WHERE path = ?1 OR preview_path = ?1",
            [path],
            |_| Ok(()),
        )
        .optional()
        .unwrap_or(None)
        .is_some();
    let Some(file) = resolve_path(root, path).filter(|_| !owned) else {
        return true;
    };
    match std::fs::remove_file(&file) {
        Ok(()) => true,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
        Err(error) => {
            tracing::warn!("Kept {} queued for removal: {}", path, error);
            false
        }
    }
}

/// Removes queued files under `root`; a failure stays queued for the next drain. Returns how many were cleared.
pub fn drain_files(conn: &Connection, root: &Path) -> Result<usize> {
    let queued: Vec<(i64, String)> = conn
        .prepare("SELECT id, ref FROM purge_queue WHERE kind = 'file'")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut cleared = 0;
    for (id, path) in queued {
        if remove_queued_file(conn, root, &path) {
            conn.execute("DELETE FROM purge_queue WHERE id = ?1", [id])?;
            cleared += 1;
        }
    }
    Ok(cleared)
}

/// After a commit that deleted assets, their files go; a failure is logged and stays queued for the next drain.
pub fn remove_queued_files(conn: &Connection, root: &Path) {
    if let Err(error) = drain_files(conn, root) {
        tracing::warn!("Queued files not drained: {}", error);
    }
}

/// Strays this database may sweep: older than the grace period and newer than the database (older ones outlived a lost DB).
struct SweepWindow {
    before: SystemTime,
    after: SystemTime,
}

impl SweepWindow {
    fn read_window(conn: &Connection, now: i64) -> Self {
        let created_ms: i64 = conn
            .query_row("SELECT value FROM meta WHERE key = 'created_at'", [], |row| {
                row.get::<_, String>(0)
            })
            .optional()
            .unwrap_or(None)
            .and_then(|value| value.parse().ok())
            .unwrap_or(0);
        let at = |ms: i64| SystemTime::UNIX_EPOCH + Duration::from_millis(ms.max(0) as u64);
        Self {
            before: at(now - UNCLAIMED_GRACE_MS),
            after: at(created_ms),
        }
    }

    fn holds(&self, path: &Path) -> bool {
        std::fs::metadata(path)
            .and_then(|m| m.modified())
            .is_ok_and(|t| t < self.before && t > self.after)
    }
}

/// Every file an asset owns (its path and preview), read once so the sweep checks files in memory, not one query each.
fn list_owned_paths(conn: &Connection) -> Result<HashSet<String>> {
    let mut owned = HashSet::new();
    let mut stmt = conn.prepare("SELECT path, preview_path FROM assets")?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
    })?;
    for row in rows {
        let (path, preview) = row?;
        owned.insert(path);
        owned.extend(preview);
    }
    Ok(owned)
}

/// Strays in the window: files no asset owns, and track folders of deleted meetings (recovery reads only live ones).
fn find_strays(conn: &Connection, root: &Path, window: &SweepWindow) -> Result<Vec<PathBuf>> {
    let owned = list_owned_paths(conn)?;
    let mut meeting = conn.prepare("SELECT 1 FROM meetings WHERE id = ?1")?;
    let mut found = Vec::new();
    let Ok(entries) = std::fs::read_dir(root.join(ASSETS_DIR)) else {
        return Ok(found);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !window.holds(&path) {
            continue;
        }
        let stray = if path.is_dir() {
            !meeting.exists([&name])?
        } else {
            !owned.contains(&format!("{ASSETS_DIR}/{name}"))
        };
        if stray {
            found.push(path);
        }
    }
    Ok(found)
}

/// At the first open after v17: every file still in a by-kind folder (and a recording's track folder) moves into
/// `ASSETS_DIR` under its own name, then the emptied folder goes. The rows already point there (v17 rewrote them), so a
/// move half done finishes at the next open; a name already in `ASSETS_DIR` is left where it was and logged.
pub fn move_into_assets(root: &Path) {
    let target = root.join(ASSETS_DIR);
    for dir in OLD_DIRS {
        let Ok(entries) = std::fs::read_dir(root.join(dir)) else {
            continue;
        };
        if let Err(error) = std::fs::create_dir_all(&target) {
            tracing::error!("{} not made: {}", ASSETS_DIR, error);
            return;
        }
        for entry in entries.flatten() {
            let to = target.join(entry.file_name());
            let moved = if to.exists() {
                Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists))
            } else {
                std::fs::rename(entry.path(), &to)
            };
            if let Err(error) = moved {
                tracing::warn!("{:?} not moved into {}: {}", entry.path(), ASSETS_DIR, error);
            }
        }
        if std::fs::remove_dir(root.join(dir)).is_ok() {
            tracing::info!("{} moved into {}", dir, ASSETS_DIR);
        }
    }
}

fn remove_stray(path: &Path) {
    let removed = if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    };
    if let Err(error) = removed {
        tracing::warn!("Stray {:?} not removed: {}", path, error);
    }
}

/// At open: unclaimed rows and stray entries past the grace period go, then every queued file.
pub fn sweep_assets(conn: &Connection, root: &Path, now: i64) -> Result<()> {
    let unclaimed = conn.execute(
        "DELETE FROM assets WHERE meeting_id IS NULL AND chat_id IS NULL AND kept = 0 AND created_at < ?1",
        [now - UNCLAIMED_GRACE_MS],
    )?;
    let strays = find_strays(conn, root, &SweepWindow::read_window(conn, now))?;
    strays.iter().for_each(|path| remove_stray(path));
    let drained = drain_files(conn, root)?;
    tracing::info!(
        "Sweep: {} unclaimed assets, {} strays, {} queued files",
        unclaimed,
        strays.len(),
        drained
    );
    Ok(())
}

/// A `data:` URL's media type and bytes (base64 only: every attachment was written that way).
fn decode_data_url(url: &str) -> Option<(String, Vec<u8>)> {
    use base64::Engine;
    let (head, body) = url.strip_prefix("data:")?.split_once(',')?;
    let media_type = head.strip_suffix(";base64")?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(body).ok()?;
    Some((media_type.to_string(), bytes))
}

/// A new file's app path in the assets folder, keeping `name`'s extension.
pub fn make_asset_path(name: &str) -> String {
    format!("{ASSETS_DIR}/{}.{}", new_id(), find_extension(name))
}

/// A file's extension from its name ("plan.PDF" → "pdf"); `bin` when it has none (as a new attachment is named).
fn find_extension(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => ext.to_lowercase(),
        _ => "bin".into(),
    }
}

/// One message's attached files carried inside it as `data:` URLs, written out to `assets/`; each part then keeps its path.
/// Returns the files written (path, meta); a file that can't be written stays inline.
fn write_out_inline(root: &Path, message: &mut serde_json::Value) -> Vec<(String, String)> {
    let mut written = Vec::new();
    let Some(parts) = message.get_mut("parts").and_then(serde_json::Value::as_array_mut) else {
        return written;
    };
    for part in parts.iter_mut().filter(|part| part["type"] == "file") {
        let Some((media_type, bytes)) = part["url"].as_str().and_then(decode_data_url) else {
            continue;
        };
        let name = part["filename"].as_str().unwrap_or("attachment").to_string();
        let path = make_asset_path(&name);
        if let Err(error) = std::fs::write(root.join(&path), &bytes) {
            tracing::warn!("Attachment {} not written out: {}", name, error);
            continue;
        }
        part["url"] = serde_json::Value::String(path.clone());
        written.push((
            path,
            serde_json::json!({ "name": name, "mediaType": media_type }).to_string(),
        ));
    }
    written
}

/// Marks that the attachments older builds kept inside their messages were written out, so the scan runs once.
const INLINE_MOVED: &str = "inline_attachments_moved";

/// At the first open after v17: files attached before it sat inside their messages as `data:` URLs. Each is written out to
/// `assets/` as a `file` asset owned by its chat, and its message keeps the path, one message per transaction (a file written
/// for a message that then fails to update is a stray the sweep takes). Once every message is done, it never scans again.
/// Returns how many files were moved.
pub fn move_inline_attachments(conn: &Connection, root: &Path) -> Result<usize> {
    if conn
        .query_row("SELECT 1 FROM meta WHERE key = ?1", [INLINE_MOVED], |_| Ok(()))
        .optional()?
        .is_some()
    {
        return Ok(0);
    }
    let moved = write_out_all(conn, root)?;
    conn.execute(
        "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, '1')",
        [INLINE_MOVED],
    )?;
    Ok(moved)
}

fn write_out_all(conn: &Connection, root: &Path) -> Result<usize> {
    let messages: Vec<(String, String, String)> = conn
        .prepare("SELECT id, chat_id, data FROM chat_messages WHERE data LIKE '%\"url\":\"data:%'")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    std::fs::create_dir_all(root.join(ASSETS_DIR))?;
    let mut moved = 0;
    for (id, chat_id, data) in messages {
        let Ok(mut message) = serde_json::from_str::<serde_json::Value>(&data) else {
            continue;
        };
        let written = write_out_inline(root, &mut message);
        if written.is_empty() {
            continue;
        }
        let tx = conn.unchecked_transaction()?;
        for (path, meta) in &written {
            tx.execute(
                "INSERT INTO assets (id, kind, path, chat_id, meta, created_at) VALUES (?1, 'file', ?2, ?3, ?4, ?5)",
                rusqlite::params![new_id(), path, chat_id, meta, now_ms()],
            )?;
        }
        tx.execute(
            "UPDATE chat_messages SET data = ?1 WHERE id = ?2",
            rusqlite::params![message.to_string(), id],
        )?;
        tx.commit()?;
        moved += written.len();
    }
    Ok(moved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meetings::open_test_db;
    use crate::store::schema::DEFAULT_DIM;

    fn scratch() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join(ASSETS_DIR)).unwrap();
        root
    }

    fn asset(kind: &str, path: &str) -> NewAsset {
        NewAsset {
            kind: kind.into(),
            path: path.into(),
            preview_path: None,
            duration_seconds: None,
            meta: None,
            kept: false,
        }
    }

    /// A meeting and a chat holding every kind of child: deleting each parent leaves no row, no file and no live notice.
    #[test]
    fn deleting_parents_leaves_nothing_behind() {
        let conn = open_test_db();
        let dir = scratch();
        let root = dir.path();
        for file in ["assets/m1.wav", "assets/c1.png", "assets/c1.thumb.jpg"] {
            std::fs::write(root.join(file), b"x").unwrap();
        }
        conn.execute_batch(
            "INSERT INTO meetings (id, title, created_at, updated_at) VALUES ('m1', 'Standup', 0, 0);
             INSERT INTO transcripts (meeting_id, text, created_at) VALUES ('m1', 'hello', 0);
             INSERT INTO notes (id, meeting_id, text, created_at, updated_at) VALUES ('n1', 'm1', 'note', 0, 0);
             INSERT INTO todos (id, meeting_id, text, source, created_at) VALUES ('t1', 'm1', 'ship', 'ai', 0);
             INSERT INTO reminders (todo_id, notification_id, fire_at, status, created_at) VALUES ('t1', 42, 9, 'scheduled', 0);
             INSERT INTO assets (id, kind, path, meeting_id, created_at) VALUES ('a1', 'recording', 'assets/m1.wav', 'm1', 0);
             INSERT INTO chats (id, title, meeting_id, created_at, last_message_at) VALUES ('c1', 'Chat', 'm1', 0, 0);
             INSERT INTO chat_messages (id, chat_id, seq, role, created_at) VALUES ('msg1', 'c1', 0, 'user', 0);
             INSERT INTO assets (id, kind, path, preview_path, chat_id, created_at)
                 VALUES ('a2', 'image', 'assets/c1.png', 'assets/c1.thumb.jpg', 'c1', 0);",
        )
        .unwrap();

        crate::meetings::records::delete_meeting(&conn, &"m1".into()).unwrap();
        crate::sessions::chats::delete_chat(&conn, &"c1".into()).unwrap();
        drain_files(&conn, root).unwrap();

        let count = |sql: &str| -> i64 { conn.query_row(sql, [], |r| r.get(0)).unwrap() };
        for table in [
            "meetings",
            "transcripts",
            "notes",
            "todos",
            "reminders",
            "assets",
            "chats",
            "chat_messages",
        ] {
            assert_eq!(
                count(&format!("SELECT COUNT(*) FROM {table}")),
                0,
                "{table} left behind"
            );
        }
        assert_eq!(
            count("SELECT COUNT(*) FROM purge_queue WHERE kind = 'file'"),
            0,
            "files left queued"
        );
        let notices: Vec<String> = conn
            .prepare("SELECT ref FROM purge_queue WHERE kind = 'notice'")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(notices, vec!["t1".to_string()], "the scheduled notice is owed a cancel");
        for file in ["assets/m1.wav", "assets/c1.png", "assets/c1.thumb.jpg"] {
            assert!(!root.join(file).exists(), "{file} left on disk");
        }
    }

    /// A chat save owns exactly the files its messages reference: new ones are claimed, dropped ones are queued.
    #[test]
    fn a_chat_save_claims_referenced_files_and_drops_the_rest() {
        let conn = open_test_db();
        conn.execute_batch("INSERT INTO chats (id, title, created_at, last_message_at) VALUES ('c1', 'Chat', 0, 0);")
            .unwrap();
        create_asset(&conn, &"a1".into(), &asset("image", "assets/kept.png"), 0).unwrap();
        create_asset(&conn, &"a2".into(), &asset("image", "assets/dropped.png"), 0).unwrap();
        create_asset(&conn, &"a3".into(), &asset("image", "assets/other.png"), 0).unwrap();

        let c1 = SessionId::from("c1");
        sync_chat_assets(&conn, &c1, &["assets/kept.png".into(), "assets/dropped.png".into()]).unwrap();
        sync_chat_assets(&conn, &c1, &["assets/kept.png".into()]).unwrap();

        let owners: Vec<(String, Option<String>)> = conn
            .prepare("SELECT path, chat_id FROM assets ORDER BY path")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(
            owners,
            vec![
                ("assets/kept.png".into(), Some("c1".into())),
                ("assets/other.png".into(), None)
            ]
        );
        let queued: String = conn.query_row("SELECT ref FROM purge_queue", [], |r| r.get(0)).unwrap();
        assert_eq!(queued, "assets/dropped.png");
    }

    #[test]
    fn create_refuses_paths_outside_managed_folders() {
        let conn = open_test_db();
        assert!(create_asset(&conn, &"a".into(), &asset("image", "assets/x.png"), 0).is_ok());
        for bad in [
            "app.db",
            "assets/../app.db",
            "/etc/x",
            "cache/x.png",
            "assets/a/b.png",
            "images/x.png",
        ] {
            assert!(
                create_asset(&conn, &bad.into(), &asset("image", bad), 0).is_err(),
                "{bad} accepted"
            );
        }
    }

    #[test]
    fn resolve_refuses_paths_outside_app_data() {
        let root = Path::new("/data");
        assert_eq!(resolve_path(root, "assets/a.wav"), Some(root.join("assets/a.wav")));
        assert_eq!(resolve_path(root, "../a.wav"), None);
        assert_eq!(resolve_path(root, "/etc/passwd"), None);
        assert_eq!(resolve_path(root, "assets/../../a"), None);
        assert_eq!(resolve_path(root, "app.db"), None);
    }

    /// A file kept in the library is never swept as unclaimed and no chat save takes it; an unkept one is swept.
    #[test]
    fn a_kept_file_belongs_to_the_library() {
        let conn = open_test_db();
        let dir = scratch();
        conn.execute_batch(
            "INSERT INTO chats (id, title, created_at, last_message_at) VALUES ('c1', 'Chat', 0, 0);
             INSERT INTO assets (id, kind, path, created_at, kept) VALUES ('k', 'file', 'assets/k.pdf', 0, 1);
             INSERT INTO assets (id, kind, path, created_at) VALUES ('u', 'file', 'assets/u.pdf', 0);",
        )
        .unwrap();
        sync_chat_assets(&conn, &"c1".into(), &["assets/k.pdf".into()]).unwrap();
        sweep_assets(&conn, dir.path(), UNCLAIMED_GRACE_MS + 1).unwrap();
        let left: Vec<(String, Option<String>)> = conn
            .prepare("SELECT id, chat_id FROM assets")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(
            left,
            vec![("k".into(), None)],
            "the kept file stays the library's; the unclaimed one goes"
        );
    }

    /// The library lists only kept documents (not kept speech); deleting one takes its file, passages and index state,
    /// and leaves a meeting's recording be.
    #[test]
    fn a_library_file_is_listed_and_deleted_with_its_index() {
        let conn = open_test_db();
        let dir = scratch();
        let root = dir.path();
        std::fs::write(root.join("assets/k.pdf"), b"x").unwrap();
        conn.execute_batch(
            "INSERT INTO chats (id, title, created_at, last_message_at) VALUES ('c1', 'Chat', 0, 0);
             INSERT INTO meetings (id, title, created_at, updated_at) VALUES ('m1', 'Standup', 0, 0);
             INSERT INTO assets (id, kind, path, meeting_id, created_at) VALUES ('m', 'audio', 'assets/m.wav', 'm1', 0);
             INSERT INTO assets (id, kind, path, created_at, kept) VALUES ('k', 'file', 'assets/k.pdf', 0, 1);
             INSERT INTO assets (id, kind, path, chat_id, created_at) VALUES ('a', 'file', 'assets/a.pdf', 'c1', 0);
             INSERT INTO assets (id, kind, path, created_at, kept) VALUES ('s', 'speech', 'assets/s.wav', 0, 1);
             INSERT INTO chunks (owner_kind, owner_id, chunk_index, chunk_text, chunk_type) VALUES ('file', 'k', 0, 'Q3 pricing', 'text');
             INSERT INTO index_state (owner_kind, owner_id, version, state, attempted_at) VALUES ('file', 'k', 1, 'ready', 0);",
        )
        .unwrap();
        let vector = format!("[{}]", vec!["0.1"; DEFAULT_DIM as usize].join(","));
        conn.execute(
            "INSERT INTO vec_chunks (chunk_id, owner_kind, owner_id, kept, picture, embedding) SELECT id, 'file', 'k', 1, 0, ?1 FROM chunks",
            [&vector],
        )
        .unwrap();
        let listed: Vec<AssetId> = list_assets(&conn, FILE_KIND, true, None, 10)
            .unwrap()
            .into_iter()
            .map(|row| row.id)
            .collect();
        assert_eq!(listed, vec![AssetId::from("k")]);

        assert!(
            delete_shown_asset(&conn, &"m".into()).unwrap().is_none(),
            "a meeting's recording goes only with its meeting"
        );
        assert!(delete_shown_asset(&conn, &"k".into()).unwrap().is_some());
        drain_files(&conn, root).unwrap();

        let left = |sql: &str| conn.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!(left("SELECT COUNT(*) FROM chunks"), 0);
        assert_eq!(
            left("SELECT COUNT(*) FROM vec_chunks"),
            0,
            "its vectors go with its passages"
        );
        assert_eq!(left("SELECT COUNT(*) FROM index_state"), 0);
        assert_eq!(
            left("SELECT COUNT(*) FROM assets"),
            3,
            "the meeting's recording, the chat's file and the kept speech stay"
        );
        assert!(!root.join("assets/k.pdf").exists());
    }

    /// A chat's attachment goes with the chat unless it is kept in Knowledge; a kept one survives the chat.
    #[test]
    fn a_kept_attachment_survives_its_chat_and_an_unkept_one_goes_with_it() {
        let conn = open_test_db();
        conn.execute_batch(
            "INSERT INTO chats (id, title, created_at, last_message_at) VALUES ('c1', 'Chat', 0, 0);
             INSERT INTO assets (id, kind, path, chat_id, created_at) VALUES ('a', 'file', 'assets/a.pdf', 'c1', 0);
             INSERT INTO assets (id, kind, path, chat_id, created_at) VALUES ('b', 'file', 'assets/b.pdf', 'c1', 0);",
        )
        .unwrap();
        assert_eq!(keep_asset(&conn, "assets/a.pdf").unwrap(), AssetId::from("a"));
        assert!(
            keep_asset(&conn, "assets/none.pdf").is_err(),
            "keeping a file that is gone says so"
        );
        crate::sessions::chats::delete_chat(&conn, &"c1".into()).unwrap();
        let left: Vec<(String, i64)> = conn
            .prepare("SELECT id, kept FROM assets")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(left, vec![("a".to_string(), 1)]);
    }

    /// The first open after v17 moves every file and track folder out of the by-kind folders into `assets/`.
    #[test]
    fn old_folders_move_into_assets() {
        let dir = scratch();
        let root = dir.path();
        for folder in ["recordings/m1", "images"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        for file in ["recordings/m1.wav", "recordings/m1/mic.raw", "images/c1.png"] {
            std::fs::write(root.join(file), b"x").unwrap();
        }
        move_into_assets(root);
        for file in ["assets/m1.wav", "assets/m1/mic.raw", "assets/c1.png"] {
            assert!(root.join(file).exists(), "{file} not moved");
        }
        assert!(
            !root.join("recordings").exists() && !root.join("images").exists(),
            "old folders left"
        );
    }

    /// A file a message carried inline becomes a `file` asset its chat owns, written out byte for byte; the message keeps
    /// its path and the rest of the message is untouched.
    #[test]
    fn inline_attachments_move_out_of_their_messages() {
        use base64::Engine;
        let conn = open_test_db();
        let dir = scratch();
        let root = dir.path();
        let pdf = base64::engine::general_purpose::STANDARD.encode(b"%PDF-1.7");
        let data = format!(
            r#"{{"parts":[{{"type":"text","text":"read this"}},{{"type":"file","mediaType":"application/pdf","url":"data:application/pdf;base64,{pdf}","filename":"Plan.PDF"}}]}}"#
        );
        conn.execute_batch("INSERT INTO chats (id, title, created_at, last_message_at) VALUES ('c1', 'Chat', 0, 0);")
            .unwrap();
        conn.execute(
            "INSERT INTO chat_messages (id, chat_id, seq, role, data, created_at) VALUES ('q', 'c1', 0, 'user', ?1, 0)",
            [&data],
        )
        .unwrap();

        assert_eq!(move_inline_attachments(&conn, root).unwrap(), 1);
        assert_eq!(
            move_inline_attachments(&conn, root).unwrap(),
            0,
            "it ran once: a later open never scans the messages again"
        );
        let done: String = conn
            .query_row("SELECT value FROM meta WHERE key = ?1", [INLINE_MOVED], |r| r.get(0))
            .unwrap();
        assert_eq!(done, "1");

        let (path, chat): (String, String) = conn
            .query_row("SELECT path, chat_id FROM assets WHERE kind = 'file'", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert!(
            path.starts_with("assets/") && path.ends_with(".pdf") && chat == "c1",
            "{path} {chat}"
        );
        assert_eq!(std::fs::read(root.join(&path)).unwrap(), b"%PDF-1.7");
        let message: serde_json::Value = serde_json::from_str(
            &conn
                .query_row("SELECT data FROM chat_messages", [], |r| r.get::<_, String>(0))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(message["parts"][1]["url"], path.as_str());
        assert_eq!(message["parts"][0]["text"], "read this");
    }

    #[test]
    fn recording_filename_round_trips() {
        assert_eq!(extract_recording_filename(&build_recording_path("m1.wav")), "m1.wav");
    }

    #[test]
    fn drain_removes_files_and_keeps_failures_queued() {
        let conn = open_test_db();
        let dir = scratch();
        let file = dir.path().join("assets/gone.wav");
        std::fs::write(&file, b"x").unwrap();
        conn.execute_batch(
            "INSERT INTO purge_queue (kind, ref) VALUES ('file', 'assets/gone.wav'), ('file', 'assets/missing.wav');",
        )
        .unwrap();
        assert_eq!(drain_files(&conn, dir.path()).unwrap(), 2);
        assert!(!file.exists());
        let left: i64 = conn
            .query_row("SELECT COUNT(*) FROM purge_queue", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0);
    }

    #[test]
    fn drain_leaves_a_path_an_asset_owns_again() {
        let conn = open_test_db();
        let dir = scratch();
        let file = dir.path().join("assets/m1.wav");
        std::fs::write(&file, b"x").unwrap();
        conn.execute_batch(
            "INSERT INTO assets (id, kind, path, created_at) VALUES ('a1', 'recording', 'assets/m1.wav', 0);
             INSERT INTO purge_queue (kind, ref) VALUES ('file', 'assets/m1.wav');",
        )
        .unwrap();
        drain_files(&conn, dir.path()).unwrap();
        assert!(file.exists());
    }

    #[test]
    fn sweep_removes_old_unclaimed_rows_but_keeps_new_ones() {
        let conn = open_test_db();
        let dir = scratch();
        let now = 10 * UNCLAIMED_GRACE_MS;
        conn.execute_batch(&format!(
            "INSERT INTO assets (id, kind, path, created_at) VALUES ('old', 'recording', 'assets/old.wav', 0),
                                                                    ('new', 'recording', 'assets/new.wav', {now});"
        ))
        .unwrap();
        sweep_assets(&conn, dir.path(), now).unwrap();
        let ids: Vec<String> = conn
            .prepare("SELECT id FROM assets")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(ids, vec!["new".to_string()]);
    }

    /// Backdates `path` by `days`, as if it were written then.
    fn age(path: &Path, days: u64) {
        let file = std::fs::File::options()
            .write(true)
            .open(path)
            .or_else(|_| std::fs::File::open(path))
            .unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60))
            .unwrap();
    }

    #[test]
    fn sweep_keeps_files_that_outlived_a_lost_database() {
        let conn = open_test_db();
        let dir = scratch();
        let old = dir.path().join("assets/from-before.wav");
        std::fs::write(&old, b"x").unwrap();
        age(&old, 30);
        sweep_assets(&conn, dir.path(), now_ms()).unwrap();
        assert!(
            old.exists(),
            "a file older than the database is the user's, never swept"
        );
    }

    #[test]
    fn sweep_removes_this_databases_strays_and_dead_track_folders() {
        let conn = open_test_db();
        let dir = scratch();
        let root = dir.path();
        conn.execute_batch(&format!(
            "UPDATE meta SET value = '{}' WHERE key = 'created_at';
             INSERT INTO meetings (id, title, created_at, updated_at) VALUES ('live', 'Live', 0, 0);",
            now_ms() - 10 * UNCLAIMED_GRACE_MS
        ))
        .unwrap();
        let stray = root.join("assets/stray.wav");
        std::fs::write(&stray, b"x").unwrap();
        for folder in ["assets/gone", "assets/live"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
            std::fs::write(root.join(folder).join("system.wav"), b"x").unwrap();
            age(&root.join(folder), 2);
        }
        age(&stray, 2);

        sweep_assets(&conn, root, now_ms()).unwrap();

        assert!(!stray.exists(), "an untracked file this database made is swept");
        assert!(
            !root.join("assets/gone").exists(),
            "a deleted meeting's track folder is swept"
        );
        assert!(root.join("assets/live").is_dir(), "a meeting's own track folder stays");
    }

    #[test]
    fn sweep_keeps_fresh_untracked_files_and_folders() {
        let conn = open_test_db();
        let dir = scratch();
        let root = dir.path();
        let fresh = root.join("assets/importing.wav");
        std::fs::write(&fresh, b"x").unwrap();
        std::fs::create_dir_all(root.join("assets/rec_1_tracks")).unwrap();
        sweep_assets(&conn, root, 0).unwrap();
        assert!(fresh.exists());
        assert!(root.join("assets/rec_1_tracks").is_dir());
    }
}
