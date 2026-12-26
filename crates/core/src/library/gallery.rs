//! The Gallery: what the app made, by folder (images; audio; artifacts), newest first, with typed facts.

use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::Result;
use crate::library::AssetId;
use crate::library::artifacts::ArtifactFacts;
use crate::library::assets::{ARTIFACT_KIND, AUDIO_KIND, IMAGE_KIND, SPEECH_KIND};
use crate::sessions::SessionId;
use crate::sessions::items::ItemCursor;

/// One Gallery folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GalleryKind {
    Image,
    Audio,
    Artifact,
}

impl GalleryKind {
    const ALL: [Self; 3] = [Self::Image, Self::Audio, Self::Artifact];

    /// The asset kinds it lists: audio a tool made and replies saved from Read Aloud share one folder.
    fn asset_kinds(self) -> &'static [&'static str] {
        match self {
            Self::Image => &[IMAGE_KIND],
            Self::Audio => &[AUDIO_KIND, SPEECH_KIND],
            Self::Artifact => &[ARTIFACT_KIND],
        }
    }

    /// The folder an asset of `asset_kind` is in; none for a kind the Gallery doesn't list.
    fn find_folder(asset_kind: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.asset_kinds().contains(&asset_kind))
    }
}

/// How an image was made: an image asset's stored `meta` (its one shape; `roci_image` and MCP tools write it).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ImageFacts {
    pub prompt: String,
    pub provider: String,
    pub model: String,
    pub aspect_ratio: String,
}

/// What audio says: an audio or speech asset's stored `meta` (its one shape; `roci_audio` writes it).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioFacts {
    pub text: Option<String>,
    /// The voice it was spoken in ("Phonon", "gpt-4o-mini-tts · Coral"), as `Speech::describe_voice` names it.
    pub voice: Option<String>,
    /// When each sentence and word is spoken, ms from the file's start (none for audio saved before marks).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<crate::speech::SpeechMark>,
}

/// One Gallery item: its file, preview, chat and facts.
#[derive(Debug, Clone)]
pub struct GalleryItem {
    pub id: AssetId,
    pub kind: GalleryKind,
    pub path: String,
    pub preview_path: Option<String>,
    pub chat_id: Option<SessionId>,
    pub duration_seconds: Option<f64>,
    pub created_at: i64,
    /// An image's prompt, model and aspect ratio; None for another kind, or an image whose meta can't be read.
    pub image: Option<ImageFacts>,
    /// An artifact's title, tags and version; None for another kind.
    pub artifact: Option<ArtifactFacts>,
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
        let kind = GalleryKind::find_folder(&asset_kind).unwrap_or(GalleryKind::Audio);
        let audio: AudioFacts = read_facts(kind == GalleryKind::Audio, meta).unwrap_or_default();
        Ok(Self {
            id: row.get(0)?,
            kind,
            path: row.get(2)?,
            preview_path: row.get(3)?,
            chat_id: row.get(4)?,
            duration_seconds: row.get(5)?,
            created_at: row.get(6)?,
            chat_title: row.get(8)?,
            image: read_facts(kind == GalleryKind::Image, meta),
            artifact: read_facts(kind == GalleryKind::Artifact, meta),
            text: audio.text,
            voice: audio.voice,
            marks: audio.marks,
        })
    }
}

/// An item's columns, with its chat's title (`a`: the asset, `c`: its chat).
const COLUMNS: &str =
    "a.id, a.kind, a.path, a.preview_path, a.chat_id, a.duration_seconds, a.created_at, a.meta, c.title";
const FROM: &str = "assets a LEFT JOIN chats c ON c.id = a.chat_id";
/// A folder's items (`?1`: its asset kinds as a JSON list), and only those with the tag `?2` when one is given.
const IN_FOLDER: &str = "a.kind IN (SELECT value FROM json_each(?1)) AND CASE
     WHEN ?2 IS NULL THEN 1
     WHEN json_valid(a.meta) THEN EXISTS (SELECT 1 FROM json_each(a.meta, '$.tags') WHERE value = ?2)
     ELSE 0 END";

/// An item's stored facts when it `is_kind` they belong to; none when they can't be read.
fn read_facts<T: serde::de::DeserializeOwned>(is_kind: bool, meta: Option<&str>) -> Option<T> {
    meta.filter(|_| is_kind)
        .and_then(|meta| serde_json::from_str(meta).ok())
}

/// One page of a folder, newest first, after `before` (the last item of the page before); only `tag`'s when given.
pub fn list_gallery(
    conn: &Connection,
    kind: GalleryKind,
    tag: Option<&str>,
    before: Option<&ItemCursor>,
    limit: u32,
) -> Result<Vec<GalleryItem>> {
    let (at, id) = before.map_or((i64::MAX, String::new()), |c| (c.at, c.id.clone()));
    let kinds = serde_json::to_string(kind.asset_kinds())?;
    let rows = conn
        .prepare(&format!(
            "SELECT {COLUMNS} FROM {FROM} WHERE {IN_FOLDER}
             AND (a.created_at < ?3 OR (a.created_at = ?3 AND a.id < ?4))
             ORDER BY a.created_at DESC, a.id DESC LIMIT ?5"
        ))?
        .query_map(rusqlite::params![kinds, tag, at, id, limit], GalleryItem::read)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// How many items a folder holds ("128 images"); only `tag`'s when given.
pub fn count_gallery(conn: &Connection, kind: GalleryKind, tag: Option<&str>) -> Result<i64> {
    let kinds = serde_json::to_string(kind.asset_kinds())?;
    Ok(conn.query_row(
        &format!("SELECT COUNT(*) FROM assets a WHERE {IN_FOLDER}"),
        rusqlite::params![kinds, tag],
        |row| row.get(0),
    )?)
}

/// The Gallery item at app path `path` (a file a chat shows), whichever page it is on; None when it isn't one.
pub fn get_gallery_item(conn: &Connection, path: &str) -> Result<Option<GalleryItem>> {
    let kinds: Vec<&str> = GalleryKind::ALL
        .iter()
        .flat_map(|kind| kind.asset_kinds())
        .copied()
        .collect();
    let kinds = serde_json::to_string(&kinds)?;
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

        let images = list_gallery(&conn, GalleryKind::Image, None, None, 10).unwrap();
        assert_eq!(images.iter().map(|i| i.id.0.as_str()).collect::<Vec<_>>(), ["i1", "i2"]);
        let facts = images[0].image.as_ref().unwrap();
        assert_eq!(
            (facts.prompt.as_str(), facts.aspect_ratio.as_str()),
            ("a lighthouse", "16:9")
        );
        assert!(images[1].image.is_none(), "unreadable meta is no facts, not an error");

        let audio = list_gallery(&conn, GalleryKind::Audio, None, None, 10).unwrap();
        assert_eq!(
            audio.iter().map(|i| i.text.as_deref()).collect::<Vec<_>>(),
            [Some("made"), Some("hello")],
            "a chat's audio and saved speech, newest first"
        );
        assert_eq!(count_gallery(&conn, GalleryKind::Audio, None).unwrap(), 2);
        assert_eq!(
            (audio[0].voice.as_deref(), audio[0].chat_title.as_deref()),
            (Some("Soprano 1.1"), Some("Kotlin")),
            "audio names its voice and the chat it came from"
        );

        let cursor = ItemCursor {
            at: images[0].created_at,
            id: images[0].id.0.clone(),
        };
        let next = list_gallery(&conn, GalleryKind::Image, None, Some(&cursor), 10).unwrap();
        assert_eq!(next.len(), 1, "the page after the cursor");
        assert_eq!(
            get_gallery_item(&conn, "assets/i1.png").unwrap().map(|i| i.id.0),
            Some("i1".into())
        );
    }

    #[test]
    fn the_artifacts_folder_lists_its_facts_and_filters_by_tag() {
        let conn = open_test_db();
        conn.execute_batch(
            r#"INSERT INTO assets (id, kind, path, meta, created_at) VALUES
                 ('p1', 'artifact', 'assets/p1.html', '{"title":"Orbit","tags":["physics","demo"],"version":3}', 2),
                 ('p2', 'artifact', 'assets/p2.html', '{"title":"Loan","tags":["money"],"version":1}', 1),
                 ('i1', 'image', 'assets/i1.png', 'not json', 3);"#,
        )
        .unwrap();

        let all = list_gallery(&conn, GalleryKind::Artifact, None, None, 10).unwrap();
        assert_eq!(all.iter().map(|i| i.id.0.as_str()).collect::<Vec<_>>(), ["p1", "p2"]);
        let facts = all[0].artifact.as_ref().unwrap();
        assert_eq!((facts.title.as_str(), facts.version), ("Orbit", 3));
        assert!(all[0].image.is_none() && all[0].text.is_none());

        let tagged = list_gallery(&conn, GalleryKind::Artifact, Some("money"), None, 10).unwrap();
        assert_eq!(tagged.iter().map(|i| i.id.0.as_str()).collect::<Vec<_>>(), ["p2"]);
        assert_eq!(count_gallery(&conn, GalleryKind::Artifact, Some("physics")).unwrap(), 1);
        assert_eq!(
            count_gallery(&conn, GalleryKind::Image, Some("physics")).unwrap(),
            0,
            "meta that can't be read has no tags"
        );
        let found = get_gallery_item(&conn, "assets/p1.html").unwrap().unwrap();
        assert_eq!(found.kind, GalleryKind::Artifact);
    }
}
