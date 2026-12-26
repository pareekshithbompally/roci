//! Apple's on-device speech-to-text, which an app implements: the Mac's and the iPhone's alike (docs/adr/0020, 0046).

use std::sync::Arc;

use roci_core::transcription as core_transcription;
use roci_core::transcription::apple as apple_speech;
use uniffi::UnexpectedUniFFICallbackError;

use crate::*;

/// On-device speech-to-text (SpeechAnalyzer). Each method blocks until Apple's frameworks answer.
#[uniffi::export(foreign)]
pub trait AppleSpeech: Send + Sync {
    /// Whether Apple speech runs here, its permission, and whether `language`'s model is downloaded.
    fn get_status(&self, language: String) -> Result<AppleSpeechStatus, AppleSpeechError>;
    /// The Speech Recognition prompt (only while undecided); whether it's granted.
    fn request_access(&self) -> Result<bool, AppleSpeechError>;
    /// Downloads `language`'s speech model when missing.
    fn prepare_language(&self, language: String) -> Result<(), AppleSpeechError>;
    /// Transcribes the audio file at `path`.
    fn transcribe_file(&self, path: String, language: String) -> Result<Timed, AppleSpeechError>;
    /// Starts live stream `stream_id` with its own analyzer; one already running under that id is abandoned.
    fn start_live(&self, stream_id: u32, language: String) -> Result<(), AppleSpeechError>;
    /// Feeds stream `stream_id` 16 kHz mono samples; the text so far.
    fn feed_live(&self, stream_id: u32, pcm: Vec<f32>) -> Result<LiveText, AppleSpeechError>;
    /// Ends stream `stream_id` once its audio is transcribed; everything it heard.
    fn finish_live(&self, stream_id: u32) -> Result<String, AppleSpeechError>;
    /// Abandons stream `stream_id`, if it's running.
    fn cancel_live(&self, stream_id: u32);
}

/// The app's `AppleSpeech` as core's.
pub struct AppleSpeechAdapter(pub Arc<dyn AppleSpeech>);

impl apple_speech::AppleSpeech for AppleSpeechAdapter {
    fn get_status(&self, language: String) -> Result<apple_speech::AppleSpeechStatus, apple_speech::AppleSpeechError> {
        Ok(self.0.get_status(language)?.into())
    }

    fn request_access(&self) -> Result<bool, apple_speech::AppleSpeechError> {
        Ok(self.0.request_access()?)
    }

    fn prepare_language(&self, language: String) -> Result<(), apple_speech::AppleSpeechError> {
        Ok(self.0.prepare_language(language)?)
    }

    fn transcribe_file(
        &self,
        path: String,
        language: String,
    ) -> Result<core_transcription::Timed, apple_speech::AppleSpeechError> {
        Ok(self.0.transcribe_file(path, language)?.into())
    }

    fn start_live(&self, stream_id: u32, language: String) -> Result<(), apple_speech::AppleSpeechError> {
        Ok(self.0.start_live(stream_id, language)?)
    }

    fn feed_live(
        &self,
        stream_id: u32,
        pcm: Vec<f32>,
    ) -> Result<core_transcription::LiveText, apple_speech::AppleSpeechError> {
        Ok(self.0.feed_live(stream_id, pcm)?.into())
    }

    fn finish_live(&self, stream_id: u32) -> Result<String, apple_speech::AppleSpeechError> {
        Ok(self.0.finish_live(stream_id)?)
    }

    fn cancel_live(&self, stream_id: u32) {
        self.0.cancel_live(stream_id);
    }
}

/// Why an Apple speech call failed (`core::transcription::apple::AppleSpeechError`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum AppleSpeechError {
    #[error("unavailable: {message}")]
    Unavailable { message: String },
    #[error("timeout")]
    Timeout,
    /// Speech Recognition is off for the app.
    #[error("not authorized")]
    NotAuthorized,
    /// The language's speech model isn't downloaded.
    #[error("model not ready")]
    ModelNotReady,
    #[error("unsupported language")]
    UnsupportedLanguage,
    #[error("{message}")]
    Failed { message: String },
}

impl From<UnexpectedUniFFICallbackError> for AppleSpeechError {
    fn from(error: UnexpectedUniFFICallbackError) -> Self {
        Self::Failed { message: error.reason }
    }
}

impl From<AppleSpeechError> for apple_speech::AppleSpeechError {
    fn from(error: AppleSpeechError) -> Self {
        match error {
            AppleSpeechError::Unavailable { message } => Self::Unavailable(message),
            AppleSpeechError::Timeout => Self::Timeout,
            AppleSpeechError::NotAuthorized => Self::NotAuthorized,
            AppleSpeechError::ModelNotReady => Self::ModelNotReady,
            AppleSpeechError::UnsupportedLanguage => Self::UnsupportedLanguage,
            AppleSpeechError::Failed { message } => Self::Failed(message),
        }
    }
}

impl From<apple_speech::AppleSpeechStatus> for AppleSpeechStatus {
    fn from(status: apple_speech::AppleSpeechStatus) -> Self {
        Self {
            available: status.available,
            authorization: status.authorization,
            installed: status.installed,
            languages: status.languages,
        }
    }
}

impl From<AppleSpeechStatus> for apple_speech::AppleSpeechStatus {
    fn from(status: AppleSpeechStatus) -> Self {
        Self {
            available: status.available,
            authorization: status.authorization,
            installed: status.installed,
            languages: status.languages,
        }
    }
}

impl From<Timed> for core_transcription::Timed {
    fn from(timed: Timed) -> Self {
        Self {
            segments: convert_all(timed.segments),
            words: convert_all(timed.words),
        }
    }
}

impl From<TimedText> for core_transcription::TimedText {
    fn from(text: TimedText) -> Self {
        Self {
            text: text.text,
            start: text.start,
            end: text.end,
        }
    }
}

impl From<LiveText> for core_transcription::LiveText {
    fn from(text: LiveText) -> Self {
        Self {
            committed: text.committed,
            tentative: text.tentative,
        }
    }
}
