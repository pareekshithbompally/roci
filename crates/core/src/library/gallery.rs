//! The Gallery: what the app made, by kind, newest first. Images are every image a chat made (they go with their chat);
//! speech is only what you kept from Read Aloud. Each row's `meta` is read here, so callers get typed facts.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::Result;
use crate::library::AssetId;
use crate::library::assets::{self, AssetRow};
use crate::sessions::SessionId;
use crate::sessions::items::ItemCursor;

/// One Gallery folder: an asset kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GalleryKind {
    Image,
    Speech,
}

impl GalleryKind {
    fn asset_kind(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Speech => "speech",
        }
    }

    /// Images are all listed; speech only when kept (a reply read aloud and not saved is no one's).
    fn kept_only(self) -> bool {
        self == Self::Speech
    }
}

/// How an image was made, from its `meta`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ImageFacts {
    pub prompt: String,
    pub provider: String,
    pub model: String,
    pub aspect_ratio: String,
}

/// Saved speech's `meta`: the words read aloud.
#[derive(Deserialize)]
struct SpeechMeta {
    text: Option<String>,
}

/// One Gallery item: its file, its preview (when written), the chat it came from, and its kind's facts.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct GalleryItem {
    pub id: AssetId,
    pub kind: GalleryKind,
    pub path: String,
    pub preview_path: Option<String>,
    pub chat_id: Option<SessionId>,
    pub duration_seconds: Option<f64>,
    pub created_at: i64,
    /// An image's prompt, model and aspect ratio; None for speech, or an image whose meta can't be read.
    pub image: Option<ImageFacts>,
    /// Speech's words.
    pub text: Option<String>,
}

impl GalleryItem {
    fn from_row(kind: GalleryKind, row: AssetRow) -> Self {
        let meta = row.meta.as_deref();
        let (image, text) = match kind {
            GalleryKind::Image => (meta.and_then(|m| serde_json::from_str(m).ok()), None),
            GalleryKind::Speech => (
                None,
                meta.and_then(|m| serde_json::from_str::<SpeechMeta>(m).ok())
                    .and_then(|m| m.text),
            ),
        };
        Self {
            id: row.id,
            kind,
            path: row.path,
            preview_path: row.preview_path,
            chat_id: row.chat_id,
            duration_seconds: row.duration_seconds,
            created_at: row.created_at,
            image,
            text,
        }
    }
}

/// One page of a folder, newest first, after `before` (the last item of the page before).
pub fn list_gallery(
    conn: &Connection,
    kind: GalleryKind,
    before: Option<&ItemCursor>,
    limit: u32,
) -> Result<Vec<GalleryItem>> {
    let rows = assets::list_assets(conn, kind.asset_kind(), kind.kept_only(), before, limit)?;
    Ok(rows.into_iter().map(|row| GalleryItem::from_row(kind, row)).collect())
}

/// How many items a folder holds ("128 images").
pub fn count_gallery(conn: &Connection, kind: GalleryKind) -> Result<i64> {
    assets::count_assets(conn, kind.asset_kind(), kind.kept_only())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meetings::open_test_db;

    #[test]
    fn folders_list_their_rule_with_typed_facts() {
        let conn = open_test_db();
        conn.execute_batch(
            r#"INSERT INTO assets (id, kind, path, meta, created_at) VALUES
                 ('i1', 'image', 'assets/i1.png', '{"prompt":"a lighthouse","provider":"gemini","model":"imagen-4","aspectRatio":"16:9"}', 2),
                 ('i2', 'image', 'assets/i2.png', 'not json', 1);
               INSERT INTO assets (id, kind, path, meta, created_at, kept) VALUES
                 ('s1', 'speech', 'assets/s1.wav', '{"text":"hello"}', 3, 1),
                 ('s2', 'speech', 'assets/s2.wav', NULL, 4, 0);"#,
        )
        .unwrap();

        let images = list_gallery(&conn, GalleryKind::Image, None, 10).unwrap();
        assert_eq!(images.iter().map(|i| i.id.0.as_str()).collect::<Vec<_>>(), ["i1", "i2"]);
        let facts = images[0].image.as_ref().unwrap();
        assert_eq!(
            (facts.prompt.as_str(), facts.aspect_ratio.as_str()),
            ("a lighthouse", "16:9")
        );
        assert!(images[1].image.is_none(), "unreadable meta is no facts, not an error");

        let speech = list_gallery(&conn, GalleryKind::Speech, None, 10).unwrap();
        assert_eq!(speech.len(), 1, "only kept speech");
        assert_eq!(speech[0].text.as_deref(), Some("hello"));
        assert_eq!(count_gallery(&conn, GalleryKind::Speech).unwrap(), 1);
        assert_eq!(count_gallery(&conn, GalleryKind::Image).unwrap(), 2);

        let cursor = ItemCursor {
            at: images[0].created_at,
            id: images[0].id.0.clone(),
        };
        let next = list_gallery(&conn, GalleryKind::Image, Some(&cursor), 10).unwrap();
        assert_eq!(next.len(), 1, "the page after the cursor");
    }
}
