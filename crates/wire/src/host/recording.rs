//! From the backend's recording types to the wire's, and back.

use roci_core::recording as core_recording;
use roci_core::recording::permissions;
use roci_core::transcription::catalog;
use roci_core::transcription::dictation_session;
use roci_core::transcription::dictations;
use roci_core::transcription::meeting_live;

use super::*;
use crate::*;

impl From<RecordInput> for roci_api::RecordInput {
    fn from(input: RecordInput) -> Self {
        Self {
            source: input.source.map(Into::into),
            title: input.title,
            calendar_event: input.calendar_event.map(Into::into),
        }
    }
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

impl From<permissions::PermissionState> for PermissionState {
    fn from(state: permissions::PermissionState) -> Self {
        match state {
            permissions::PermissionState::Ready => Self::Ready,
            permissions::PermissionState::NeedsRequest => Self::NeedsRequest,
            permissions::PermissionState::NeedsSettings => Self::NeedsSettings,
        }
    }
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

impl From<core_recording::CaptureState> for CaptureState {
    fn from(state: core_recording::CaptureState) -> Self {
        match state {
            core_recording::CaptureState::Dropped => Self::Dropped,
            core_recording::CaptureState::Restored => Self::Restored,
        }
    }
}

impl From<meeting_live::LiveDraft> for LiveDraft {
    fn from(draft: meeting_live::LiveDraft) -> Self {
        Self {
            turns: convert_all(draft.list_turns()),
            meeting_id: draft.meeting_id,
            live: draft.live,
            reason: draft.reason,
        }
    }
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

impl From<roci_api::DictationPage> for DictationPage {
    fn from(page: roci_api::DictationPage) -> Self {
        Self {
            items: convert_all(page.items),
            next: page.next,
        }
    }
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

impl From<dictation_session::DictationState> for DictationState {
    fn from(state: dictation_session::DictationState) -> Self {
        match state {
            dictation_session::DictationState::Starting => Self::Starting,
            dictation_session::DictationState::Recording => Self::Recording,
            dictation_session::DictationState::Transcribing => Self::Transcribing,
        }
    }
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

impl From<dictation_session::DictationSnapshot> for DictationSnapshot {
    fn from(snapshot: dictation_session::DictationSnapshot) -> Self {
        Self {
            id: snapshot.id,
            state: snapshot.state.into(),
            changed_at: snapshot.changed_at,
        }
    }
}

impl From<DictationIntent> for dictation_session::DictationIntent {
    fn from(intent: DictationIntent) -> Self {
        match intent {
            DictationIntent::Box => Self::Box,
            DictationIntent::Send => Self::Send,
        }
    }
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
