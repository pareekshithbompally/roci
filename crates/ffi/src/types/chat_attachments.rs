//! The + menu (`roci_api::AttachOptions`), as the app shows it.

use super::convert_all;

/// A kind of file the + menu offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum AttachmentKind {
    Images,
    Pdfs,
    TextFiles,
    Audio,
    Video,
}

impl From<roci_api::AttachmentKind> for AttachmentKind {
    fn from(kind: roci_api::AttachmentKind) -> Self {
        match kind {
            roci_api::AttachmentKind::Images => Self::Images,
            roci_api::AttachmentKind::Pdfs => Self::Pdfs,
            roci_api::AttachmentKind::TextFiles => Self::TextFiles,
            roci_api::AttachmentKind::Audio => Self::Audio,
            roci_api::AttachmentKind::Video => Self::Video,
        }
    }
}

/// One + menu item: a kind and the file extensions its picker accepts.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AttachItem {
    pub kind: AttachmentKind,
    pub extensions: Vec<String>,
}

impl From<roci_api::AttachItem> for AttachItem {
    fn from(kind: roci_api::AttachItem) -> Self {
        Self {
            kind: kind.kind.into(),
            extensions: kind.extensions,
        }
    }
}

/// What the + menu offers for a chat's next message.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AttachOptions {
    pub kinds: Vec<AttachItem>,
    /// A document can be looked up instead of sent whole.
    pub can_look_up: bool,
    pub takes_images: bool,
    pub max_files: u32,
    /// The files Import Meeting takes: recordings, and transcripts.
    pub import_audio: Vec<String>,
    pub import_transcript: Vec<String>,
}

impl From<roci_api::AttachOptions> for AttachOptions {
    fn from(options: roci_api::AttachOptions) -> Self {
        Self {
            kinds: convert_all(options.kinds),
            can_look_up: options.can_look_up,
            takes_images: options.takes_images,
            max_files: options.max_files,
            import_audio: options.import_audio,
            import_transcript: options.import_transcript,
        }
    }
}
