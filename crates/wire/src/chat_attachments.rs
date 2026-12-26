//! The + menu (`roci_api::AttachOptions`), as the app shows it.

use serde::{Deserialize, Serialize};

/// A kind of file the + menu offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum AttachmentKind {
    Images,
    Pdfs,
    TextFiles,
    Audio,
    Video,
}

/// One + menu item: a kind and the file extensions its picker accepts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct AttachItem {
    pub kind: AttachmentKind,
    pub extensions: Vec<String>,
}

/// What the + menu offers for a chat's next message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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
