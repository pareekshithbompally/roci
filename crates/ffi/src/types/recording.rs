//! Recording and transcription: Record, the recorder's state, the live draft, dictations and speech models.

use roci_core::recording::{self as core_recording, permissions};
use roci_core::transcription::{catalog, dictation_session, dictations, meeting_live};

use super::{Turn, convert_all};

/// What Record needs.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RecordInput {
    /// None: Settings › General's capture source.
    pub source: Option<CaptureSource>,
    pub title: String,
    /// The calendar event it records, when there is one (Rust keeps its id and details with the meeting).
    pub calendar_event: Option<super::CalendarEvent>,
}

impl From<RecordInput> for roci_api::RecordInput {
    fn from(input: RecordInput) -> Self {
        Self {
            source: input.source.map(Into::into),
            title: input.title,
            calendar_event: input.calendar_event.map(Into::into),
        }
    }
}

/// What a recording captures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum CaptureSource {
    System,
    Microphone,
    SystemAndMicrophone,
}

impl From<core_recording::CaptureSource> for CaptureSource {
    fn from(source: core_recording::CaptureSource) -> Self {
        match source {
            core_recording::CaptureSource::System => Self::System,
            core_recording::CaptureSource::Microphone => Self::Microphone,
            core_recording::CaptureSource::SystemAndMicrophone => Self::SystemAndMicrophone,
        }
    }
}

impl From<CaptureSource> for core_recording::CaptureSource {
    fn from(source: CaptureSource) -> Self {
        match source {
            CaptureSource::System => Self::System,
            CaptureSource::Microphone => Self::Microphone,
            CaptureSource::SystemAndMicrophone => Self::SystemAndMicrophone,
        }
    }
}

/// How Record went: started, or a permission is missing (not asked yet, or refused).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum RecordingStart {
    Started {
        meeting_id: String,
    },
    MissingPermission {
        kind: PermissionKind,
        state: PermissionState,
    },
}

impl From<core_recording::RecordingStart> for RecordingStart {
    fn from(start: core_recording::RecordingStart) -> Self {
        match start {
            core_recording::RecordingStart::Started { meeting_id } => Self::Started {
                meeting_id: meeting_id.0,
            },
            core_recording::RecordingStart::MissingPermission { kind, state } => Self::MissingPermission {
                kind: kind.into(),
                state: state.into(),
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum PermissionKind {
    Microphone,
    /// System Audio Recording for the process tap; Screen Recording also counts.
    SystemAudio,
}

impl From<PermissionKind> for permissions::PermissionKind {
    fn from(kind: PermissionKind) -> Self {
        match kind {
            PermissionKind::Microphone => Self::Microphone,
            PermissionKind::SystemAudio => Self::SystemAudio,
        }
    }
}

impl From<permissions::PermissionKind> for PermissionKind {
    fn from(kind: permissions::PermissionKind) -> Self {
        match kind {
            permissions::PermissionKind::Microphone => Self::Microphone,
            permissions::PermissionKind::SystemAudio => Self::SystemAudio,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum PermissionState {
    Ready,
    /// macOS has not asked yet; asking shows its own prompt.
    NeedsRequest,
    /// Refused before: only System Settings can turn it on.
    NeedsSettings,
}

impl From<permissions::PermissionState> for PermissionState {
    fn from(state: permissions::PermissionState) -> Self {
        match state {
            permissions::PermissionState::Ready => Self::Ready,
            permissions::PermissionState::NeedsRequest => Self::NeedsRequest,
            permissions::PermissionState::NeedsSettings => Self::NeedsSettings,
        }
    }
}

/// What the recorder is doing.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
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

impl From<core_recording::RecorderState> for RecorderState {
    fn from(state: core_recording::RecorderState) -> Self {
        match state {
            core_recording::RecorderState::Idle => Self::Idle,
            core_recording::RecorderState::Recording {
                meeting_id,
                recorded_ms,
                paused,
                live_streaming,
            } => Self::Recording {
                meeting_id: meeting_id.0,
                recorded_ms,
                paused,
                live_streaming,
            },
        }
    }
}

/// Which source a track or live line is from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MeetingSource {
    System,
    Microphone,
}

/// What a recording's page shows besides its words: the sources that dropped, and the in-app question's minutes.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RecordingNotices {
    pub dropped: Vec<MeetingSource>,
    pub asking: Option<u8>,
}

impl From<roci_api::RecordingNotices> for RecordingNotices {
    fn from(notices: roci_api::RecordingNotices) -> Self {
        Self {
            dropped: notices.dropped.into_iter().map(Into::into).collect(),
            asking: notices.asking,
        }
    }
}

impl From<core_recording::MeetingSource> for MeetingSource {
    fn from(source: core_recording::MeetingSource) -> Self {
        match source {
            core_recording::MeetingSource::System => Self::System,
            core_recording::MeetingSource::Microphone => Self::Microphone,
        }
    }
}

/// Whether a recording's capture source dropped or came back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum CaptureState {
    Dropped,
    Restored,
}

impl From<core_recording::CaptureState> for CaptureState {
    fn from(state: core_recording::CaptureState) -> Self {
        match state {
            core_recording::CaptureState::Dropped => Self::Dropped,
            core_recording::CaptureState::Restored => Self::Restored,
        }
    }
}

/// The in-call transcript as the screen shows it; after Stop it stays (`live` false) until the next recording.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LiveDraft {
    pub meeting_id: Option<String>,
    /// The words heard so far as turns, by the final transcript's rule.
    pub turns: Vec<Turn>,
    /// The recording is still running.
    pub live: bool,
    /// Why the live transcript stopped, when there is something to fix; empty while it carries on.
    pub reason: String,
    pub partial: Vec<SidePartial>,
}

impl From<meeting_live::LiveDraft> for LiveDraft {
    fn from(draft: meeting_live::LiveDraft) -> Self {
        Self {
            turns: convert_all(draft.list_turns()),
            meeting_id: draft.meeting_id,
            live: draft.live,
            reason: draft.reason,
            partial: convert_all(draft.partial),
        }
    }
}

/// A streaming model's words still being revised on one side.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct SidePartial {
    /// Who is saying them: You or Others.
    pub speaker: String,
    pub text: String,
}

impl From<meeting_live::SidePartial> for SidePartial {
    fn from(partial: meeting_live::SidePartial) -> Self {
        Self {
            speaker: partial.speaker().to_string(),
            text: partial.text,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct DictationRow {
    pub id: String,
    pub text: String,
    pub created_at: i64,
    pub duration_ms: Option<i64>,
    /// The model that wrote it; None when none was stored.
    pub model: Option<ModelCredit>,
}

impl From<roci_api::DictationItem> for DictationRow {
    fn from(item: roci_api::DictationItem) -> Self {
        let row: dictations::DictationRow = item.row;
        Self {
            id: row.id.0,
            text: row.text,
            created_at: row.created_at,
            duration_ms: row.duration_ms,
            model: item.model.map(Into::into),
        }
    }
}

/// One page of dictations and the opaque cursor of the next (none at the end).
#[derive(Debug, Clone, uniffi::Record)]
pub struct DictationPage {
    pub items: Vec<DictationRow>,
    pub next: Option<String>,
}

impl From<roci_api::DictationPage> for DictationPage {
    fn from(page: roci_api::DictationPage) -> Self {
        Self {
            items: convert_all(page.items),
            next: page.next,
        }
    }
}

/// A model that did some work, as the screens credit it: its provider and model, their names, and its tile's sources.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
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

impl From<catalog::ModelCredit> for ModelCredit {
    fn from(credit: catalog::ModelCredit) -> Self {
        Self {
            provider: credit.provider,
            provider_title: credit.provider_title,
            model: credit.model,
            label: credit.label,
            logo: credit.logo,
            maker: credit.maker,
        }
    }
}

/// Where a dictation is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DictationState {
    /// The model is loading and the microphone opening.
    Starting,
    /// The microphone is delivering audio.
    Recording,
    /// The microphone is closed and the words are being finished.
    Transcribing,
}

impl From<dictation_session::DictationState> for DictationState {
    fn from(state: dictation_session::DictationState) -> Self {
        match state {
            dictation_session::DictationState::Starting => Self::Starting,
            dictation_session::DictationState::Recording => Self::Recording,
            dictation_session::DictationState::Transcribing => Self::Transcribing,
        }
    }
}

/// A dictation's voice bands, dBFS: the newest reading, about 60 a second while it records.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct DictationLevels {
    pub id: String,
    pub low: f32,
    pub middle: f32,
    pub high: f32,
}

impl From<dictation_session::DictationLevels> for DictationLevels {
    fn from(levels: dictation_session::DictationLevels) -> Self {
        Self {
            id: levels.id,
            low: levels.low,
            middle: levels.middle,
            high: levels.high,
        }
    }
}

/// The dictation running now and where it is, since `changed_at` (Unix ms).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DictationSnapshot {
    pub id: String,
    pub state: DictationState,
    pub changed_at: i64,
}

impl From<dictation_session::DictationSnapshot> for DictationSnapshot {
    fn from(snapshot: dictation_session::DictationSnapshot) -> Self {
        Self {
            id: snapshot.id,
            state: snapshot.state.into(),
            changed_at: snapshot.changed_at,
        }
    }
}

/// What Stop does with a dictation's words: puts them in the box, or sends them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DictationIntent {
    Box,
    Send,
}

impl From<DictationIntent> for dictation_session::DictationIntent {
    fn from(intent: DictationIntent) -> Self {
        match intent {
            DictationIntent::Box => Self::Box,
            DictationIntent::Send => Self::Send,
        }
    }
}

/// How a dictation ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DictationFailure {
    /// The microphone didn't open, or stopped before it delivered.
    MicUnavailable,
    /// The speech model didn't load.
    ModelUnavailable,
    /// The words couldn't be made from what was heard.
    TranscriptionFailed,
}

impl From<dictation_session::DictationFailure> for DictationFailure {
    fn from(failure: dictation_session::DictationFailure) -> Self {
        match failure {
            dictation_session::DictationFailure::MicUnavailable => Self::MicUnavailable,
            dictation_session::DictationFailure::ModelUnavailable => Self::ModelUnavailable,
            dictation_session::DictationFailure::TranscriptionFailed => Self::TranscriptionFailed,
        }
    }
}

/// How Dictate went: started, or the microphone permission is missing (not asked yet, or refused).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum DictationStart {
    Started {
        id: String,
    },
    MissingPermission {
        kind: PermissionKind,
        state: PermissionState,
    },
}

impl From<dictation_session::DictationStart> for DictationStart {
    fn from(start: dictation_session::DictationStart) -> Self {
        match start {
            dictation_session::DictationStart::Started { id } => Self::Started { id },
            dictation_session::DictationStart::MissingPermission { kind, state } => Self::MissingPermission {
                kind: kind.into(),
                state: state.into(),
            },
        }
    }
}

impl From<dictation_session::DictationEnding> for DictationEnding {
    fn from(ending: dictation_session::DictationEnding) -> Self {
        match ending {
            dictation_session::DictationEnding::Box => Self::Box,
            dictation_session::DictationEnding::Send => Self::Send,
            dictation_session::DictationEnding::Empty => Self::Empty,
            dictation_session::DictationEnding::Failed => Self::Failed,
            dictation_session::DictationEnding::Cancelled => Self::Cancelled,
        }
    }
}

/// One entry in the speech model picker.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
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

impl From<catalog::SpeechModelOption> for SpeechModelOption {
    fn from(option: catalog::SpeechModelOption) -> Self {
        Self {
            provider_title: option.provider_title,
            provider: option.provider,
            model: option.model,
            label: option.label,
            ready: option.ready,
            live: option.live,
            step: option.step.map(Into::into),
            maker: option.maker,
            logo: option.logo,
            capabilities: option.capabilities.into(),
            terms: option.terms.into(),
            sends_audio: option.sends_audio,
        }
    }
}
