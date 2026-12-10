//! The library's files, and search over meetings, chats and documents.

use roci_core::library::{assets, gallery};
use roci_core::search as core_search;

use super::{ModelCredit, TextRange, convert_all};

/// One Gallery folder.
#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum GalleryKind {
    Image,
    Audio,
}

impl From<GalleryKind> for gallery::GalleryKind {
    fn from(kind: GalleryKind) -> Self {
        match kind {
            GalleryKind::Image => Self::Image,
            GalleryKind::Audio => Self::Audio,
        }
    }
}

impl From<gallery::GalleryKind> for GalleryKind {
    fn from(kind: gallery::GalleryKind) -> Self {
        match kind {
            gallery::GalleryKind::Image => Self::Image,
            gallery::GalleryKind::Audio => Self::Audio,
        }
    }
}

/// How an image was made.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ImageFacts {
    pub prompt: String,
    pub provider: String,
    pub model: String,
    pub aspect_ratio: String,
}

impl From<gallery::ImageFacts> for ImageFacts {
    fn from(facts: gallery::ImageFacts) -> Self {
        Self {
            prompt: facts.prompt,
            provider: facts.provider,
            model: facts.model,
            aspect_ratio: facts.aspect_ratio,
        }
    }
}

/// One Gallery item: an image with its facts, or audio with its words.
#[derive(Debug, Clone, uniffi::Record)]
pub struct GalleryItem {
    pub id: String,
    pub kind: GalleryKind,
    pub path: String,
    pub preview_path: Option<String>,
    pub chat_id: Option<String>,
    pub duration_seconds: Option<f64>,
    pub created_at: i64,
    /// Kept, so it can be deleted on its own; a chat's goes with its chat.
    pub deletable: bool,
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
}

impl From<roci_api::GalleryEntry> for GalleryItem {
    fn from(entry: roci_api::GalleryEntry) -> Self {
        let item = entry.item;
        Self {
            id: item.id.0,
            kind: item.kind.into(),
            path: item.path,
            preview_path: item.preview_path,
            chat_id: item.chat_id.map(|id| id.0),
            duration_seconds: item.duration_seconds,
            created_at: item.created_at,
            deletable: item.deletable,
            image: item.image.map(Into::into),
            model: entry.model.map(Into::into),
            text: item.text,
            voice: item.voice,
            marks: super::convert_all(item.marks),
            chat_title: item.chat_title,
        }
    }
}

/// A file a feature just wrote. `meta` is JSON text the kind defines.
#[derive(Debug, Clone, uniffi::Record)]
pub struct NewAsset {
    pub kind: String,
    pub path: String,
    pub preview_path: Option<String>,
    pub duration_seconds: Option<f64>,
    pub meta: Option<String>,
    /// Kept in the Knowledge library.
    pub kept: bool,
}

impl From<NewAsset> for assets::NewAsset {
    fn from(asset: NewAsset) -> Self {
        Self {
            kind: asset.kind,
            path: asset.path,
            preview_path: asset.preview_path,
            duration_seconds: asset.duration_seconds,
            meta: asset.meta,
            kept: asset.kept,
        }
    }
}

/// A document's name and its text page by page.
#[derive(Debug, Clone, uniffi::Record)]
pub struct DocumentPages {
    pub name: String,
    pub pages: Vec<String>,
}

impl From<core_search::DocumentPages> for DocumentPages {
    fn from(document: core_search::DocumentPages) -> Self {
        Self {
            name: document.name,
            pages: document.pages,
        }
    }
}

/// A meeting passage as search returns it.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SearchHit {
    pub meeting_id: String,
    pub meeting_title: String,
    pub chunk_text: String,
    pub chunk_type: String,
    pub score: f64,
    pub created_at: i64,
}

impl From<core_search::SearchHit> for SearchHit {
    fn from(hit: core_search::SearchHit) -> Self {
        Self {
            meeting_id: hit.meeting_id,
            meeting_title: hit.meeting_title,
            chunk_text: hit.chunk_text,
            chunk_type: hit.chunk_type,
            score: hit.score,
            created_at: hit.created_at,
        }
    }
}

/// A chat passage as search returns it.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ChatSearchHit {
    pub chat_id: String,
    pub chat_title: String,
    pub chunk_text: String,
    pub chunk_type: String,
    pub score: f64,
    pub last_message_at: i64,
}

impl From<core_search::ChatSearchHit> for ChatSearchHit {
    fn from(hit: core_search::ChatSearchHit) -> Self {
        Self {
            chat_id: hit.chat_id,
            chat_title: hit.chat_title,
            chunk_text: hit.chunk_text,
            chunk_type: hit.chunk_type,
            score: hit.score,
            last_message_at: hit.last_message_at,
        }
    }
}

/// A document passage as search returns it.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FileHit {
    pub path: String,
    pub name: String,
    pub chunk_text: String,
    pub page: Option<i32>,
    pub score: f64,
}

impl From<core_search::FileHit> for FileHit {
    fn from(hit: core_search::FileHit) -> Self {
        Self {
            path: hit.path,
            name: hit.name,
            chunk_text: hit.chunk_text,
            page: hit.page,
            score: hit.score,
        }
    }
}

/// A source about the same thing as another, best first.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RelatedSource {
    /// `meeting`, `chat` or `file`.
    pub kind: String,
    pub id: String,
    pub title: String,
    /// Cosine similarity, 0–1.
    pub score: f64,
    pub at: i64,
}

impl From<core_search::RelatedSource> for RelatedSource {
    fn from(source: core_search::RelatedSource) -> Self {
        Self {
            kind: source.kind,
            id: source.id,
            title: source.title,
            score: source.score,
            at: source.at,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct IndexStats {
    pub indexed_meetings: i64,
    pub indexed_chats: i64,
    pub transcript_pieces: i64,
    pub chat_pieces: i64,
}

impl From<core_search::IndexStats> for IndexStats {
    fn from(stats: core_search::IndexStats) -> Self {
        Self {
            indexed_meetings: stats.indexed_meetings,
            indexed_chats: stats.indexed_chats,
            transcript_pieces: stats.transcript_pieces,
            chat_pieces: stats.chat_pieces,
        }
    }
}

/// A file kept in Knowledge: what it is, and how far its indexing got (none: its kind isn't indexed).
#[derive(Debug, Clone, uniffi::Record)]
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

impl From<core_search::KnowledgeFile> for KnowledgeFile {
    fn from(file: core_search::KnowledgeFile) -> Self {
        Self {
            id: file.id,
            path: file.path,
            name: file.name,
            media_type: file.media_type,
            is_note: file.is_note,
            is_text: file.is_text,
            pages: file.pages,
            added_at: file.added_at,
            state: file.state.map(Into::into),
            error: file.error,
            pictures: file.pictures,
            pictures_total: file.pictures_total,
            pictures_done: file.pictures_done,
        }
    }
}

/// Which kept files Knowledge shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum KnowledgeShow {
    All,
    Documents,
    Notes,
}

impl From<KnowledgeShow> for core_search::KnowledgeShow {
    fn from(show: KnowledgeShow) -> Self {
        match show {
            KnowledgeShow::All => Self::All,
            KnowledgeShow::Documents => Self::Documents,
            KnowledgeShow::Notes => Self::Notes,
        }
    }
}

/// A kept file a Knowledge search found, with the matched words in its name.
#[derive(Debug, Clone, uniffi::Record)]
pub struct KnowledgeHit {
    pub file: KnowledgeFile,
    pub name_ranges: Vec<TextRange>,
}

impl From<roci_api::KnowledgeHit> for KnowledgeHit {
    fn from(hit: roci_api::KnowledgeHit) -> Self {
        Self {
            file: hit.file.into(),
            name_ranges: convert_all(hit.name_ranges),
        }
    }
}

/// One page of a Knowledge search, and the cursor of the next (none at the end).
#[derive(Debug, Clone, uniffi::Record)]
pub struct KnowledgePage {
    pub hits: Vec<KnowledgeHit>,
    pub next: Option<String>,
}

impl From<roci_api::KnowledgePage> for KnowledgePage {
    fn from(page: roci_api::KnowledgePage) -> Self {
        Self {
            hits: convert_all(page.hits),
            next: page.next,
        }
    }
}

/// One source's index state.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SourceStatus {
    pub owner_id: String,
    pub state: SourceState,
    pub error: Option<String>,
}

impl From<core_search::SourceStatus> for SourceStatus {
    fn from(status: core_search::SourceStatus) -> Self {
        Self {
            owner_id: status.owner_id,
            state: status.state.into(),
            error: status.error,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum SourceState {
    Pending,
    Ready,
    Failed,
}

impl From<core_search::SourceState> for SourceState {
    fn from(state: core_search::SourceState) -> Self {
        match state {
            core_search::SourceState::Pending => Self::Pending,
            core_search::SourceState::Ready => Self::Ready,
            core_search::SourceState::Failed => Self::Failed,
        }
    }
}

/// What a rebuild covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Scope {
    All,
    Meetings,
    Chats,
}

impl From<Scope> for core_search::Scope {
    fn from(scope: Scope) -> Self {
        match scope {
            Scope::All => Self::All,
            Scope::Meetings => Self::Meetings,
            Scope::Chats => Self::Chats,
        }
    }
}
