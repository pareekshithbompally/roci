//! Core's dictation types as the wire's, and back: a computer and a phone both dictate through core.

use roci_core::recording::permissions;
use roci_core::settings::personalization;
use roci_core::transcription as core_transcription;
use roci_core::transcription::{dictation_session, dictations, language};

use crate::*;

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

impl From<DictationLevels> for dictation_session::DictationLevels {
    fn from(levels: DictationLevels) -> Self {
        Self {
            id: levels.id,
            low: levels.low,
            middle: levels.middle,
            high: levels.high,
        }
    }
}

impl From<core_transcription::LiveText> for LiveText {
    fn from(text: core_transcription::LiveText) -> Self {
        Self {
            committed: text.committed,
            tentative: text.tentative,
        }
    }
}

convert_enum!(
    RecognitionBoost,
    personalization::RecognitionBoost,
    [Off, Light, Normal, Strong]
);

convert_enum!(SpeechScript, personalization::SpeechScript, [Native, Mixed]);

convert_enum!(LanguagesUse, language::LanguagesUse, [Fixed, Detects, Needs, First]);

impl From<language::LanguageView> for SpokenLanguage {
    fn from(view: language::LanguageView) -> Self {
        Self {
            code: view.code,
            spoken: view.spoken,
            supported: view.supported,
        }
    }
}

impl From<personalization::VocabularyEntry> for VocabularyTerm {
    fn from(entry: personalization::VocabularyEntry) -> Self {
        Self {
            term: entry.term,
            sounds_like: entry.sounds_like,
        }
    }
}

impl From<VocabularyTerm> for personalization::VocabularyEntry {
    fn from(term: VocabularyTerm) -> Self {
        Self {
            term: term.term,
            sounds_like: term.sounds_like,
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

impl From<dictations::DictationRow> for SpokenDictation {
    fn from(row: dictations::DictationRow) -> Self {
        Self {
            id: row.id.0,
            text: row.text,
            created_at: row.created_at,
            duration_ms: row.duration_ms,
            model: row.model,
        }
    }
}

impl From<SpokenDictation> for dictations::DictationRow {
    fn from(dictation: SpokenDictation) -> Self {
        Self {
            id: dictation.id.into(),
            text: dictation.text,
            created_at: dictation.created_at,
            duration_ms: dictation.duration_ms,
            model: dictation.model,
        }
    }
}
