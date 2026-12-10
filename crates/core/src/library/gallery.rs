//! The Gallery: what the app made, by folder (images; audio), newest first, with typed facts and who may delete it.

use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::Result;
use crate::library::AssetId;
use crate::library::assets::{AUDIO_KIND, IMAGE_KIND, SPEECH_KIND};
use crate::sessions::SessionId;
use crate::sessions::items::ItemCursor;

/// One Gallery folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GalleryKind {
    Image,
    Audio,
}

impl GalleryKind {
    /// The asset kinds it lists: audio a tool made and replies saved from Read Aloud share one folder.
    fn asset_kinds(self) -> &'static [&'static str] {
        match self {
            Self::Image => &[IMAGE_KIND],
            Self::Audio => &[AUDIO_KIND, SPEECH_KIND],
        }
    }
}

/// How an image was made: an image asset's stored `meta` (its one shape; `generate_image` and MCP tools write it).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ImageFacts {
    pub prompt: String,
    pub provider: String,
    pub model: String,
    pub aspect_ratio: String,
}

/// What audio says: an audio or speech asset's stored `meta` (its one shape; `generate_audio` writes it).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioFacts {
    pub text: Option<String>,
    /// The voice it was spoken in ("Soprano 1.1 · Lily"), as `Speech::describe_voice` names it.
    pub voice: Option<String>,
    /// When each sentence and word is spoken, ms from the file's start (none for audio saved before marks).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<crate::speech::SpeechMark>,
}

/// One Gallery item: its file, preview, chat and facts; `deletable` when kept (a chat's goes with its chat).
#[derive(Debug, Clone)]
pub struct GalleryItem {
    pub id: AssetId,
    pub kind: GalleryKind,
    pub path: String,
    pub preview_path: Option<String>,
    pub chat_id: Option<SessionId>,
    pub duration_seconds: Option<f64>,
    pub created_at: i64,
    pub deletable: bool,
    /// An image's prompt, model and aspect ratio; None for audio, or an image whose meta can't be read.
    pub image: Option<ImageFacts>,
    /// Audio's words, and the voice it was spoken in.
    pub text: Option<String>,
    pub voice: Option<String>,
    /// When each sentence and word of `text` is spoken (a saved reply's; none for older audio).
    pub marks: Vec<crate::speech::SpeechMark>,
    /// The title of the chat it came from.
    pub chat_title: Option<String>,
}

impl GalleryItem {
    fn read(row: &Row) -> rusqlite::Result<Self> {
        let asset_kind: String = row.get(1)?;
        let meta: Option<String> = row.get(7)?;
        let meta = meta.as_deref();
        let kind = if asset_kind == IMAGE_KIND {
            GalleryKind::Image
        } else {
            GalleryKind::Audio
        };
        let (image, audio) = match kind {
            GalleryKind::Image => (meta.and_then(|m| serde_json::from_str(m).ok()), AudioFacts::default()),
            GalleryKind::Audio => (
                None,
                meta.and_then(|m| serde_json::from_str::<AudioFacts>(m).ok())
                    .unwrap_or_default(),
            ),
        };
        Ok(Self {
            id: row.get(0)?,
            kind,
            path: row.get(2)?,
            preview_path: row.get(3)?,
            chat_id: row.get(4)?,
            duration_seconds: row.get(5)?,
            created_at: row.get(6)?,
            deletable: row.get(8)?,
            chat_title: row.get(9)?,
            image,
            text: audio.text,
            voice: audio.voice,
            marks: audio.marks,
        })
    }
}

/// An item's columns, with its chat's title (`a`: the asset, `c`: its chat).
const COLUMNS: &str =
    "a.id, a.kind, a.path, a.preview_path, a.chat_id, a.duration_seconds, a.created_at, a.meta, a.kept, c.title";
const FROM: &str = "assets a LEFT JOIN chats c ON c.id = a.chat_id";

/// One page of a folder, newest first, after `before` (the last item of the page before).
pub fn list_gallery(
    conn: &Connection,
    kind: GalleryKind,
    before: Option<&ItemCursor>,
    limit: u32,
) -> Result<Vec<GalleryItem>> {
    let (at, id) = before.map_or((i64::MAX, String::new()), |c| (c.at, c.id.clone()));
    let kinds = serde_json::to_string(kind.asset_kinds())?;
    let rows = conn
        .prepare(&format!(
            "SELECT {COLUMNS} FROM {FROM} WHERE a.kind IN (SELECT value FROM json_each(?1))
             AND (a.created_at < ?2 OR (a.created_at = ?2 AND a.id < ?3))
             ORDER BY a.created_at DESC, a.id DESC LIMIT ?4"
        ))?
        .query_map(rusqlite::params![kinds, at, id, limit], GalleryItem::read)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// How many items a folder holds ("128 images").
pub fn count_gallery(conn: &Connection, kind: GalleryKind) -> Result<i64> {
    let kinds = serde_json::to_string(kind.asset_kinds())?;
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM assets WHERE kind IN (SELECT value FROM json_each(?1))",
        [kinds],
        |row| row.get(0),
    )?)
}

/// The Gallery item at app path `path` (an image a chat shows), whichever page it is on; None when it isn't one.
pub fn get_gallery_item(conn: &Connection, path: &str) -> Result<Option<GalleryItem>> {
    let kinds = serde_json::to_string(&[IMAGE_KIND, AUDIO_KIND, SPEECH_KIND])?;
    Ok(conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM {FROM} WHERE a.path = ?1 AND a.kind IN (SELECT value FROM json_each(?2))"),
            rusqlite::params![path, kinds],
            GalleryItem::read,
        )
        .optional()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meetings::open_test_db;

    /// Old-app rows load: typed facts, unreadable meta as none, both audio kinds in one folder, paging after a cursor.
    #[test]
    fn folders_list_their_kinds_with_typed_facts() {
        let conn = open_test_db();
        conn.execute_batch(
            r#"INSERT INTO assets (id, kind, path, meta, created_at) VALUES
                 ('i1', 'image', 'assets/i1.png', '{"prompt":"a lighthouse","provider":"gemini","model":"imagen-4","aspectRatio":"16:9"}', 2),
                 ('i2', 'image', 'assets/i2.png', 'not json', 1),
                 ('a1', 'audio', 'assets/a1.wav', '{"text":"made","voice":"Soprano 1.1"}', 4);
               INSERT INTO chats (id, title, created_at, last_message_at) VALUES ('c1', 'Kotlin', 0, 0);
               UPDATE assets SET chat_id = 'c1' WHERE id = 'a1';
               INSERT INTO assets (id, kind, path, meta, created_at, kept) VALUES
                 ('s1', 'speech', 'assets/s1.wav', '{"text":"hello"}', 3, 1);"#,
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

        let audio = list_gallery(&conn, GalleryKind::Audio, None, 10).unwrap();
        assert_eq!(
            audio
                .iter()
                .map(|i| (i.text.as_deref(), i.deletable))
                .collect::<Vec<_>>(),
            [(Some("made"), false), (Some("hello"), true)],
            "a chat's audio goes with its chat; saved speech is deletable"
        );
        assert_eq!(count_gallery(&conn, GalleryKind::Audio).unwrap(), 2);
        assert_eq!(
            (audio[0].voice.as_deref(), audio[0].chat_title.as_deref()),
            (Some("Soprano 1.1"), Some("Kotlin")),
            "audio names its voice and the chat it came from"
        );

        let cursor = ItemCursor {
            at: images[0].created_at,
            id: images[0].id.0.clone(),
        };
        let next = list_gallery(&conn, GalleryKind::Image, Some(&cursor), 10).unwrap();
        assert_eq!(next.len(), 1, "the page after the cursor");
        assert_eq!(
            get_gallery_item(&conn, "assets/i1.png").unwrap().map(|i| i.id.0),
            Some("i1".into())
        );
    }
}
