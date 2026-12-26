//! The library's files, and search over meetings, chats and documents.

use serde::{Deserialize, Serialize};

use crate::{ModelCredit, TextRange};

/// An artifact without its page: a live web page a chat made.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct Artifact {
    pub id: String,
    pub path: String,
    pub chat_id: Option<String>,
    pub title: String,
    pub tags: Vec<String>,
    pub version: u32,
    pub created_at: i64,
}

/// An earlier page of an artifact.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct ArtifactVersion {
    pub version: u32,
    pub created_at: i64,
}

/// An artifact with its page and its earlier pages, newest first.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct ArtifactPage {
    pub artifact: Artifact,
    pub content: String,
    pub shown: String,
    pub versions: Vec<ArtifactVersion>,
}

/// One Gallery folder.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, uniffi::Enum)]
pub enum GalleryKind {
    Image,
    Audio,
    Artifact,
}

/// How an image was made.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct ImageFacts {
    pub prompt: String,
    pub provider: String,
    pub model: String,
    pub aspect_ratio: String,
}

/// One Gallery item: an image with its facts, audio with its words, or an artifact with its title and tags.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct GalleryItem {
    pub id: String,
    pub kind: GalleryKind,
    pub path: String,
    pub preview_path: Option<String>,
    pub chat_id: Option<String>,
    pub duration_seconds: Option<f64>,
    pub created_at: i64,
    pub image: Option<ImageFacts>,
    /// The model that made an image.
    pub model: Option<ModelCredit>,
    /// Audio's words, and the voice it was spoken in.
    pub text: Option<String>,
    pub voice: Option<String>,
    /// When each sentence and word of `text` is spoken.
    pub marks: Vec<super::SpeechMark>,
    /// The title of the chat it came from.
    pub chat_title: Option<String>,
    /// An artifact's title, or none for another kind.
    pub title: Option<String>,
    /// An artifact's tags.
    pub tags: Vec<String>,
}

/// A document's name and its text page by page.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct DocumentPages {
    pub name: String,
    pub pages: Vec<String>,
}

/// A word OCR read on a scanned page: its line, from 0, and its box in the page's points from the bottom left.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct PageWord {
    pub text: String,
    pub line: u32,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct IndexStats {
    pub indexed_meetings: i64,
    pub indexed_chats: i64,
    pub transcript_pieces: i64,
    pub chat_pieces: i64,
}

/// A file kept in Knowledge: what it is, and how far its indexing got (none: its kind isn't indexed).
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct KnowledgeFile {
    pub id: String,
    pub path: String,
    pub name: String,
    pub media_type: String,
    pub is_note: bool,
    pub is_text: bool,
    pub pages: Option<i64>,
    pub added_at: i64,
    pub state: Option<SourceState>,
    pub error: Option<String>,
    pub pictures: bool,
    pub pictures_total: i64,
    pub pictures_done: i64,
}

/// Which kept files Knowledge shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum KnowledgeShow {
    All,
    Documents,
    Notes,
}

/// A kept file a Knowledge search found, with the matched words in its name.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct KnowledgeHit {
    pub file: KnowledgeFile,
    pub name_ranges: Vec<TextRange>,
}

/// One page of a Knowledge search, and the cursor of the next (none at the end).
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct KnowledgePage {
    pub hits: Vec<KnowledgeHit>,
    pub next: Option<String>,
}

/// One source's index state.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct SourceStatus {
    pub owner_id: String,
    pub state: SourceState,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum SourceState {
    Pending,
    Ready,
    Failed,
}

/// What a rebuild covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum Scope {
    All,
    Meetings,
    Chats,
}
