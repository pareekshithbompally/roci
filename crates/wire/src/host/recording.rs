//! From the backend's recording types to the wire's, and back.

use roci_core::recording as core_recording;
use roci_core::transcription::catalog;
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
