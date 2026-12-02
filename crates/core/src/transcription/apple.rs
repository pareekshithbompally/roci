//! Apple's on-device speech (SpeechAnalyzer, macOS 26+). The Mac app implements `AppleSpeech` in Swift and hands it to
//! the backend (docs/adr/0002); without one, Apple speech is unavailable. Trait calls block, so they run off the async
//! runtime here.

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::engine::Timed;
use super::live::LiveText;
use crate::models::LANGUAGE;
use crate::{Error, Result};

/// Longest a call that answers at once (status, starting or feeding a live stream) may take before it is given up.
/// Transcribing a file, finishing a live stream, downloading a language and the permission prompt have no limit: long
/// recordings take minutes, and the prompt waits for the user.
const CALL_TIMEOUT: Duration = Duration::from_secs(120);

/// On-device speech-to-text. Each method blocks until Apple's frameworks answer.
pub trait AppleSpeech: Send + Sync {
    /// Whether Apple speech runs here, its permission, and whether `language`'s model is downloaded.
    fn get_status(&self, language: String) -> Result<AppleSpeechStatus, AppleSpeechError>;
    /// The Speech Recognition prompt (only while undecided); whether it's granted.
    fn request_access(&self) -> Result<bool, AppleSpeechError>;
    /// Downloads `language`'s speech model when missing.
    fn prepare_language(&self, language: String) -> Result<(), AppleSpeechError>;
    /// Transcribes the audio file at `path`: timed segments, and words when the analyzer gives them.
    fn transcribe_file(&self, path: String, language: String) -> Result<Timed, AppleSpeechError>;
    /// Starts live stream `stream_id` with its own analyzer, so several run at once (you and the call); a stream
    /// already running under that id is abandoned.
    fn start_live(&self, stream_id: u32, language: String) -> Result<(), AppleSpeechError>;
    /// Feeds stream `stream_id` 16 kHz mono samples; the text so far.
    fn feed_live(&self, stream_id: u32, pcm: Vec<f32>) -> Result<LiveText, AppleSpeechError>;
    /// Ends stream `stream_id` once its audio is transcribed; everything it heard.
    fn finish_live(&self, stream_id: u32) -> Result<String, AppleSpeechError>;
    /// Abandons stream `stream_id`, if it's running.
    fn cancel_live(&self, stream_id: u32);
}

/// Whether Apple speech can run for a language.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AppleSpeechStatus {
    pub available: bool,
    /// authorized · denied · not_determined · restricted
    pub authorization: String,
    /// The language's model is downloaded.
    pub installed: bool,
    /// The languages Apple speech transcribes on this device (BCP 47).
    pub languages: Vec<String>,
}

/// Why an Apple speech call failed, as the Swift side reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppleSpeechError {
    Unavailable(String),
    Timeout,
    /// Speech Recognition is off for the app.
    NotAuthorized,
    /// The language's speech model isn't downloaded.
    ModelNotReady,
    UnsupportedLanguage,
    Failed(String),
}

impl AppleSpeechError {
    /// A failure by the Swift side's kind (`not-authorized`, `model-not-ready`, …) and message.
    pub fn from_kind(kind: &str, message: String) -> Self {
        match kind {
            "unavailable" => Self::Unavailable(message),
            "timeout" => Self::Timeout,
            "not-authorized" => Self::NotAuthorized,
            "model-not-ready" => Self::ModelNotReady,
            "unsupported-language" => Self::UnsupportedLanguage,
            _ => Self::Failed(message),
        }
    }
}

impl From<AppleSpeechError> for Error {
    fn from(error: AppleSpeechError) -> Self {
        match error {
            AppleSpeechError::Unavailable(message) => Error::Unavailable(message),
            AppleSpeechError::Timeout => Error::Unavailable("Apple speech timed out".into()),
            AppleSpeechError::NotAuthorized => Error::Unavailable("Speech Recognition is off for this app".into()),
            AppleSpeechError::ModelNotReady => {
                Error::NotFound("the Apple speech model for this language isn't downloaded".into())
            }
            AppleSpeechError::UnsupportedLanguage => {
                Error::InvalidInput("Apple speech doesn't support this language".into())
            }
            AppleSpeechError::Failed(message) => Error::Internal(message),
        }
    }
}

/// The Mac app's implementation, or unavailable.
fn require(speech: Option<&Arc<dyn AppleSpeech>>) -> Result<Arc<dyn AppleSpeech>> {
    speech
        .cloned()
        .ok_or_else(|| Error::Unavailable("Apple speech isn't available here".into()))
}

/// Runs a blocking trait call off the async runtime.
async fn run_call<T: Send + 'static>(work: impl FnOnce() -> Result<T, AppleSpeechError> + Send + 'static) -> Result<T> {
    Ok(tokio::task::spawn_blocking(work).await??)
}

/// `run_call`, given up after `CALL_TIMEOUT`.
async fn run_timed_call<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, AppleSpeechError> + Send + 'static,
) -> Result<T> {
    tokio::time::timeout(CALL_TIMEOUT, run_call(work))
        .await
        .map_err(|_| Error::from(AppleSpeechError::Timeout))?
}

pub async fn get_apple_speech_status(
    speech: Option<&Arc<dyn AppleSpeech>>,
    language: &str,
) -> Result<AppleSpeechStatus> {
    let speech = require(speech)?;
    let language = language.to_string();
    run_timed_call(move || speech.get_status(language)).await
}

/// The Speech Recognition prompt (only while undecided); whether it's granted.
pub async fn request_apple_speech_access(speech: Option<&Arc<dyn AppleSpeech>>) -> Result<bool> {
    let speech = require(speech)?;
    run_call(move || speech.request_access()).await
}

/// Downloads the language's speech model when missing.
pub async fn prepare_apple_speech(speech: Option<&Arc<dyn AppleSpeech>>, language: &str) -> Result<()> {
    let speech = require(speech)?;
    let language = language.to_string();
    run_call(move || speech.prepare_language(language)).await
}

/// Transcribes one WAV (`en` when no language is given) via a temp file, since SpeechAnalyzer reads files.
pub async fn transcribe_with_apple_speech(
    speech: Option<&Arc<dyn AppleSpeech>>,
    wav: &[u8],
    language: Option<&str>,
) -> Result<Timed> {
    let speech = require(speech)?;
    let language = language.unwrap_or(LANGUAGE).to_string();
    let wav = wav.to_vec();
    tokio::task::spawn_blocking(move || {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        let path = std::env::temp_dir().join(format!("apple-speech-{}-{stamp}.wav", std::process::id()));
        std::fs::write(&path, &wav)?;
        let result = speech.transcribe_file(path.to_string_lossy().into_owned(), language);
        let _ = std::fs::remove_file(&path);
        Ok(result?)
    })
    .await?
}

/// Starts live stream `stream_id` (the caller's): its own analyzer, so several run at once.
pub async fn start_apple_live_speech(
    speech: Option<&Arc<dyn AppleSpeech>>,
    stream_id: u32,
    language: &str,
) -> Result<()> {
    let speech = require(speech)?;
    let language = language.to_string();
    run_timed_call(move || speech.start_live(stream_id, language)).await
}

/// Feeds live stream `stream_id` 16 kHz mono samples; answers with the text so far.
pub async fn feed_apple_live_speech(
    speech: Option<&Arc<dyn AppleSpeech>>,
    stream_id: u32,
    pcm: &[f32],
) -> Result<LiveText> {
    let speech = require(speech)?;
    let pcm = pcm.to_vec();
    run_timed_call(move || speech.feed_live(stream_id, pcm)).await
}

/// Ends live stream `stream_id` once its audio is transcribed; answers with everything it heard.
pub async fn finish_apple_live_speech(speech: Option<&Arc<dyn AppleSpeech>>, stream_id: u32) -> Result<String> {
    let speech = require(speech)?;
    run_call(move || speech.finish_live(stream_id)).await
}

/// Abandons live stream `stream_id`, if it's running.
pub fn cancel_apple_live_speech(speech: Option<&Arc<dyn AppleSpeech>>, stream_id: u32) {
    if let Some(speech) = speech {
        speech.cancel_live(stream_id);
    }
}
