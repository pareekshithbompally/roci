//! Recording and transcription: Record, the recorder's state, the live draft, dictations and speech models.

use serde::{Deserialize, Serialize};

use crate::Turn;

/// What Record needs.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct RecordInput {
    /// None: Settings › General's capture source.
    pub source: Option<CaptureSource>,
    pub title: String,
    /// The calendar event it records, when there is one (Rust keeps its id and details with the meeting).
    pub calendar_event: Option<super::CalendarEvent>,
}

/// What a recording captures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum CaptureSource {
    System,
    Microphone,
    SystemAndMicrophone,
}

/// How Record went: started, or a permission is missing (not asked yet, or refused).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum RecordingStart {
    Started {
        meeting_id: String,
    },
    MissingPermission {
        kind: PermissionKind,
        state: PermissionState,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum PermissionKind {
    Microphone,
    /// System Audio Recording for the process tap; Screen Recording also counts.
    SystemAudio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum PermissionState {
    Ready,
    /// macOS has not asked yet; asking shows its own prompt.
    NeedsRequest,
    /// Refused before: only System Settings can turn it on.
    NeedsSettings,
}

/// What the recorder is doing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum RecorderState {
    Idle,
    Recording {
        meeting_id: String,
        /// Time captured so far, pauses excluded.
        recorded_ms: u64,
        paused: bool,
        /// The in-call audio goes out as frames, not chunks.
        live_streaming: bool,
    },
}

/// Which source a track or live line is from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum MeetingSource {
    System,
    Microphone,
}

/// What a recording's page shows besides its words: the sources that dropped, and the in-app question's minutes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct RecordingNotices {
    pub dropped: Vec<MeetingSource>,
    pub asking: Option<u8>,
}

/// Whether a recording's capture source dropped or came back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum CaptureState {
    Dropped,
    Restored,
}

/// The in-call transcript as the screen shows it; after Stop it stays (`live` false) until the next recording.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct LiveDraft {
    pub meeting_id: Option<String>,
    /// The words heard so far as turns, by the final transcript's rule; the newest may still be revised.
    pub turns: Vec<Turn>,
    /// The recording is still running.
    pub live: bool,
    /// Why the live transcript stopped, when there is something to fix; empty while it carries on.
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct DictationRow {
    pub id: String,
    pub text: String,
    pub created_at: i64,
    pub duration_ms: Option<i64>,
    /// The model that wrote it; None when none was stored.
    pub model: Option<ModelCredit>,
}

/// A dictation as the device that made it holds it, until its computer has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct SpokenDictation {
    pub id: String,
    pub text: String,
    /// When it was said (Unix ms).
    pub created_at: i64,
    pub duration_ms: Option<i64>,
    /// The key of the model that wrote it.
    pub model: Option<String>,
}

/// One page of dictations and the opaque cursor of the next (none at the end).
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct DictationPage {
    pub items: Vec<DictationRow>,
    pub next: Option<String>,
}

/// A model that did some work, as the screens credit it: its provider and model, their names, and its tile's sources.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ModelCredit {
    pub provider: String,
    pub provider_title: String,
    pub model: String,
    /// Its readable name.
    pub label: String,
    /// Its provider's logo tile; None: the tile follows the provider.
    pub logo: Option<String>,
    /// The Hugging Face org that made it; None while Model Icons is off.
    pub maker: Option<String>,
}

/// Where a dictation is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum DictationState {
    /// The model is loading and the microphone opening.
    Starting,
    /// The microphone is delivering audio.
    Recording,
    /// The microphone is closed and the words are being finished.
    Transcribing,
}

/// A dictation's voice bands, dBFS: the newest reading, about 60 a second while it records.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct DictationLevels {
    pub id: String,
    pub low: f32,
    pub middle: f32,
    pub high: f32,
}

/// The dictation running now and where it is, since `changed_at` (Unix ms).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct DictationSnapshot {
    pub id: String,
    pub state: DictationState,
    pub changed_at: i64,
}

/// What Stop does with a dictation's words: puts them in the box, or sends them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum DictationIntent {
    Box,
    Send,
}

/// How a dictation ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum DictationEnding {
    Box,
    Send,
    /// Nothing was said.
    Empty,
    /// The model didn't load, the microphone never delivered, or transcription failed.
    Failed,
    /// Cancelled, or stopped before the microphone delivered.
    Cancelled,
}

/// Why a dictation ended `Failed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum DictationFailure {
    /// The microphone didn't open, or stopped before it delivered.
    MicUnavailable,
    /// The speech model didn't load.
    ModelUnavailable,
    /// The words couldn't be made from what was heard.
    TranscriptionFailed,
}

/// How Dictate went: started, or the microphone permission is missing (not asked yet, or refused).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum DictationStart {
    Started {
        id: String,
    },
    MissingPermission {
        kind: PermissionKind,
        state: PermissionState,
    },
}

/// One entry in the speech model picker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct SpeechModelOption {
    pub provider: String,
    /// Its provider's name, the menu group it shows under.
    pub provider_title: String,
    pub model: String,
    pub label: String,
    pub ready: bool,
    /// Known to stream.
    pub live: bool,
    /// What it needs when not ready.
    pub step: Option<super::models::SetupStep>,
    /// The Hugging Face org that made it, for its icon; None while Model Icons is off.
    pub maker: Option<String>,
    /// Its provider's logo tile; None: the neutral server glyph.
    pub logo: Option<String>,
    pub capabilities: super::ShownCapabilities,
    /// How it takes names and terms.
    pub terms: super::TermsUse,
    /// The audio leaves this Mac for its provider.
    pub sends_audio: bool,
}
