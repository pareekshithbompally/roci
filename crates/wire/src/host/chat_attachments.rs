//! From the backend's chat attachments types to the wire's, and back.

use super::*;
use crate::*;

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

impl From<roci_api::AttachItem> for AttachItem {
    fn from(kind: roci_api::AttachItem) -> Self {
        Self {
            kind: kind.kind.into(),
            extensions: kind.extensions,
        }
    }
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
