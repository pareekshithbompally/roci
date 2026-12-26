//! From the backend's library types to the wire's, and back.

use roci_core::library as core_library;
use roci_core::library::artifacts;
use roci_core::library::gallery;
use roci_core::search as core_search;

use super::*;
use crate::*;

impl From<artifacts::Artifact> for Artifact {
    fn from(artifact: artifacts::Artifact) -> Self {
        Self {
            id: artifact.id.0,
            path: artifact.path,
            chat_id: artifact.chat_id.map(|id| id.0),
            title: artifact.facts.title,
            tags: artifact.facts.tags,
            version: artifact.facts.version,
            created_at: artifact.created_at,
        }
    }
}

impl From<artifacts::ArtifactVersion> for ArtifactVersion {
    fn from(version: artifacts::ArtifactVersion) -> Self {
        Self {
            version: version.version,
            created_at: version.created_at,
        }
    }
}

impl From<artifacts::ArtifactPage> for ArtifactPage {
    fn from(page: artifacts::ArtifactPage) -> Self {
        Self {
            artifact: page.artifact.into(),
            content: page.content,
            shown: page.shown,
            versions: convert_all(page.versions),
        }
    }
}

impl From<GalleryKind> for gallery::GalleryKind {
    fn from(kind: GalleryKind) -> Self {
        match kind {
            GalleryKind::Image => Self::Image,
            GalleryKind::Audio => Self::Audio,
            GalleryKind::Artifact => Self::Artifact,
        }
    }
}

impl From<gallery::GalleryKind> for GalleryKind {
    fn from(kind: gallery::GalleryKind) -> Self {
        match kind {
            gallery::GalleryKind::Image => Self::Image,
            gallery::GalleryKind::Audio => Self::Audio,
            gallery::GalleryKind::Artifact => Self::Artifact,
        }
    }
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

impl From<roci_api::GalleryEntry> for GalleryItem {
    fn from(entry: roci_api::GalleryEntry) -> Self {
        let item = entry.item;
        let artifact = item.artifact.unwrap_or_default();
        Self {
            title: Some(artifact.title).filter(|title| !title.is_empty()),
            tags: artifact.tags,
            id: item.id.0,
            kind: item.kind.into(),
            path: item.path,
            preview_path: item.preview_path,
            chat_id: item.chat_id.map(|id| id.0),
            duration_seconds: item.duration_seconds,
            created_at: item.created_at,
            image: item.image.map(Into::into),
            model: entry.model.map(Into::into),
            text: item.text,
            voice: item.voice,
            marks: crate::convert_all(item.marks),
            chat_title: item.chat_title,
        }
    }
}

impl From<core_search::DocumentPages> for DocumentPages {
    fn from(document: core_search::DocumentPages) -> Self {
        Self {
            name: document.name,
            pages: document.pages,
        }
    }
}

impl From<core_library::PageWord> for PageWord {
    fn from(word: core_library::PageWord) -> Self {
        Self {
            text: word.text,
            line: word.line,
            x: word.x,
            y: word.y,
            width: word.width,
            height: word.height,
        }
    }
}

impl From<PageWord> for core_library::PageWord {
    fn from(word: PageWord) -> Self {
        Self {
            text: word.text,
            line: word.line,
            x: word.x,
            y: word.y,
            width: word.width,
            height: word.height,
        }
    }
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

impl From<KnowledgeShow> for core_search::KnowledgeShow {
    fn from(show: KnowledgeShow) -> Self {
        match show {
            KnowledgeShow::All => Self::All,
            KnowledgeShow::Documents => Self::Documents,
            KnowledgeShow::Notes => Self::Notes,
        }
    }
}

impl From<roci_api::KnowledgeHit> for KnowledgeHit {
    fn from(hit: roci_api::KnowledgeHit) -> Self {
        Self {
            file: hit.file.into(),
            name_ranges: convert_all(hit.name_ranges),
        }
    }
}

impl From<roci_api::KnowledgePage> for KnowledgePage {
    fn from(page: roci_api::KnowledgePage) -> Self {
        Self {
            hits: convert_all(page.hits),
            next: page.next,
        }
    }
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

impl From<core_search::SourceState> for SourceState {
    fn from(state: core_search::SourceState) -> Self {
        match state {
            core_search::SourceState::Pending => Self::Pending,
            core_search::SourceState::Ready => Self::Ready,
            core_search::SourceState::Failed => Self::Failed,
        }
    }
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
