//! The composer's + menu: the kinds of file a chat's model takes, the files each kind is, and how documents go.

use roci_ai::agent::r#loop::TEXT_FILE_EXTENSIONS;
use roci_core::models::registry::spine::Modality;

use crate::chat_tools::read_tool_choices;
use crate::meetings::{IMPORT_AUDIO_EXTENSIONS, IMPORT_TRANSCRIPT_EXTENSIONS};
use crate::{ApiResult, Backend};

/// The most files one message takes.
pub(crate) const MAX_ATTACHMENTS: usize = 10;

const IMAGE_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "heic"];
const AUDIO_EXTENSIONS: [&str; 6] = ["mp3", "wav", "m4a", "aac", "flac", "ogg"];
const VIDEO_EXTENSIONS: [&str; 3] = ["mp4", "mov", "webm"];

/// A kind of file the + menu offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentKind {
    Images,
    Pdfs,
    TextFiles,
    Audio,
    Video,
}

/// One + menu item: a kind and the file extensions its picker accepts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachItem {
    pub kind: AttachmentKind,
    pub extensions: Vec<String>,
}

/// What the + menu offers for a chat's next message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachOptions {
    /// The kinds the model takes, in menu order. PDFs and text are read as text when the model takes no files.
    pub kinds: Vec<AttachItem>,
    /// A document can be looked up instead of sent whole: the reply has the `find` and `read` tools.
    pub can_look_up: bool,
    /// Whether a screenshot can go (the model takes images).
    pub takes_images: bool,
    pub max_files: u32,
    /// The files Import Meeting takes: recordings, and transcripts.
    pub import_audio: Vec<String>,
    pub import_transcript: Vec<String>,
}

impl Backend {
    /// The + menu for chat `chat_id`'s next message (a new chat's when none).
    pub async fn get_attach_options(&self, chat_id: Option<String>) -> ApiResult<AttachOptions> {
        let next = self.read_next_reply(chat_id).await?;
        let input = next
            .model
            .as_ref()
            .map(|(_, profile)| profile.input.clone())
            .unwrap_or_default();
        let takes = |modality| input.contains(&modality);
        let kind = |kind, extensions: &[&str]| AttachItem {
            kind,
            extensions: to_strings(extensions),
        };
        let mut kinds = Vec::new();
        if takes(Modality::Image) {
            kinds.push(kind(AttachmentKind::Images, &IMAGE_EXTENSIONS));
        }
        kinds.push(kind(AttachmentKind::Pdfs, &["pdf"]));
        kinds.push(kind(AttachmentKind::TextFiles, &TEXT_FILE_EXTENSIONS));
        if takes(Modality::Audio) {
            kinds.push(kind(AttachmentKind::Audio, &AUDIO_EXTENSIONS));
        }
        if takes(Modality::Video) {
            kinds.push(kind(AttachmentKind::Video, &VIDEO_EXTENSIONS));
        }
        Ok(AttachOptions {
            kinds,
            can_look_up: next.takes_tools() && read_tool_choices(&next.settings).meetings,
            takes_images: takes(Modality::Image),
            max_files: u32::try_from(MAX_ATTACHMENTS).unwrap_or(u32::MAX),
            import_audio: to_strings(&IMPORT_AUDIO_EXTENSIONS),
            import_transcript: to_strings(&IMPORT_TRANSCRIPT_EXTENSIONS),
        })
    }
}

fn to_strings(extensions: &[&str]) -> Vec<String> {
    extensions.iter().map(|e| (*e).to_owned()).collect()
}
