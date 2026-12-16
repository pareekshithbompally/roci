//! Speech to text: the on-device transcribe.cpp engine (one warm model, windows cut at quiet moments, live dictation),
//! the bundled speech detector, the custom vocabulary, Apple's on-device speech (through `AppleSpeech`) and dictations.
//! The engines the app offers: the catalog's transcribe.cpp models, Apple speech, and Hex (`integrations::hex`).

pub mod adapters;
pub mod apple;
pub mod audio;
mod bands;
pub(crate) mod capture;
pub mod catalog;
pub mod dictation_session;
pub mod dictations;
pub mod echo;
pub(crate) mod engine;
pub mod format;
pub mod hex;
pub mod language;
mod live;
pub mod live_streams;
pub mod meeting;
pub mod meeting_live;
pub mod pipeline;
pub mod speakers;
pub mod streaming;
pub mod track;
pub mod turns;
pub mod types;
pub mod vad;
pub mod vocabulary;

use std::sync::Arc;

use parking_lot::Mutex;

use crate::events::{Event, Events};
use crate::models::catalog::{Kind, find_model_of_kind};
use crate::models::{ModelId, storage};
use crate::{Error, Paths, Result};

pub use apple::AppleSpeech;
pub use engine::{Timed, TimedText, decode_wav};
pub use live::LiveText;
pub use vad::SpeechSpan;
pub use vocabulary::{RecognitionBoost, VocabularyEntry};

use engine::Engine;
use language::SpeechLanguage;
use live::LiveSession;
use vad::SpeechDetector;

/// The warm engine, the speech detector and the live dictation, if one is running. Cheap to clone; every clone shares
/// the one engine.
#[derive(Clone)]
pub struct Transcription {
    inner: Arc<Inner>,
}

struct Inner {
    events: Events,
    engine: Arc<Engine>,
    detector: SpeechDetector,
    live: Mutex<Option<LiveSession>>,
}

impl std::fmt::Debug for Transcription {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Transcription").finish_non_exhaustive()
    }
}

impl Transcription {
    /// The engine, nothing loaded yet; live dictation reports on `events`.
    pub fn new(events: Events) -> Self {
        // Before any model loads: transcribe.cpp's and ggml's logs go to tracing, not stderr.
        crate::models::native_log::install_native_logging();
        Self {
            inner: Arc::new(Inner {
                events,
                engine: Arc::default(),
                detector: SpeechDetector::default(),
                live: Mutex::new(None),
            }),
        }
    }

    /// Transcribes one WAV (16 kHz mono 16-bit) with the downloaded speech model `model`, told `language`.
    pub async fn transcribe_audio(
        &self,
        paths: &Paths,
        model: &ModelId,
        language: &SpeechLanguage,
        wav: &[u8],
    ) -> Result<Timed> {
        let model = find_model_of_kind(model.as_str(), Kind::Speech)?;
        let language = language.clone();
        let path = storage::get_installed_path(paths, model, model.main_file())?;
        let pcm = engine::decode_wav(wav)?;

        let engine = Arc::clone(&self.inner.engine);
        let segments = tokio::task::spawn_blocking(move || {
            engine.touch(); // a pending idle unload must not fire mid-run
            engine.transcribe(model.id, &path, &pcm, &language)
        })
        .await
        .map_err(Error::from)
        .and_then(|result| result);

        // armed however the run ended: the touch above cancelled the earlier deadline
        self.schedule_idle_unload();
        segments
    }

    /// Loads the downloaded speech model `model` ahead of its first run; it unloads once idle, as after a run.
    pub async fn warm_model(&self, paths: &Paths, model: &ModelId) -> Result<()> {
        let model = find_model_of_kind(model.as_str(), Kind::Speech)?;
        let path = storage::get_installed_path(paths, model, model.main_file())?;
        let engine = Arc::clone(&self.inner.engine);
        let warmed = tokio::task::spawn_blocking(move || {
            engine.touch();
            engine.warm(model.id, &path)
        })
        .await
        .map_err(Error::from)
        .and_then(|result| result);
        self.schedule_idle_unload();
        warmed
    }

    /// The speech spans in one WAV (16 kHz mono 16-bit), by the bundled speech detector.
    pub async fn find_speech_spans(&self, paths: &Paths, wav: &[u8]) -> Result<Vec<SpeechSpan>> {
        let pcm = engine::decode_wav(wav)?;
        let path = paths.resources.join(vad::MODEL_RESOURCE);
        let this = self.clone();
        tokio::task::spawn_blocking(move || this.inner.detector.find_spans(&path, &pcm)).await?
    }

    /// Drops the warm model once nothing has run for Settings' idle time (never when kept until quit).
    fn schedule_idle_unload(&self) {
        let generation = self.inner.engine.touch();
        let Some(idle) = crate::models::idle_after() else {
            return;
        };
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            tracing::warn!("no runtime to unload the speech-to-text model when idle");
            return;
        };
        let engine = Arc::clone(&self.inner.engine);
        runtime.spawn(async move {
            tokio::time::sleep(idle).await;
            engine.unload_if_idle(generation);
        });
    }

    /// Begins live dictation with a model that streams (ends any running one).
    pub async fn start_live_dictation(&self, paths: &Paths, model: &ModelId, language: &SpeechLanguage) -> Result<()> {
        let model = find_model_of_kind(model.as_str(), Kind::Speech)?;
        let path = storage::get_installed_path(paths, model, model.main_file())?;
        self.inner.live.lock().take();
        let engine = Arc::clone(&self.inner.engine);
        let events = self.inner.events.clone();
        let language = language.clone();
        let started = tokio::task::spawn_blocking(move || LiveSession::start(engine, events, model.id, path, language))
            .await
            .map_err(Error::from)
            .and_then(|result| result);
        let session = started.inspect_err(|_| self.schedule_idle_unload())?;
        *self.inner.live.lock() = Some(session);
        Ok(())
    }

    /// Feeds 16 kHz mono samples; answers with the text so far (also sent as `Event::LiveTextUpdated`).
    pub async fn feed_live_dictation(&self, pcm: &[f32]) -> Result<LiveText> {
        // A handle of its own, so waiting for the engine never holds the lock that cancel and finish take.
        let session = self
            .inner
            .live
            .lock()
            .clone()
            .ok_or_else(|| Error::InvalidInput("no live dictation".into()))?;
        let pcm = pcm.to_vec();
        tokio::task::spawn_blocking(move || session.feed(pcm)).await?
    }

    /// Ends live dictation; answers with the final text.
    pub async fn finish_live_dictation(&self) -> Result<LiveText> {
        let session = self.inner.live.lock().take();
        let session = session.ok_or_else(|| Error::InvalidInput("no live dictation".into()))?;
        let text = tokio::task::spawn_blocking(move || session.finish()).await??;
        self.schedule_idle_unload();
        Ok(text)
    }

    /// Abandons live dictation, if one is running; the model unloads once idle, as after a finish.
    pub fn cancel_live_dictation(&self) {
        self.inner.live.lock().take();
        self.schedule_idle_unload();
    }

    /// Frees the model under memory pressure, unless it is transcribing right now (`Models::watch_memory_pressure`'s
    /// `also`).
    pub fn release_idle_model(&self) {
        self.inner.engine.release_if_idle();
    }

    /// Lets go of a speech model about to be deleted (no-op when another is warm). Call it before
    /// `Models::delete_model` deletes a speech model's files.
    pub fn forget_model(&self, model: &ModelId) {
        self.inner.engine.forget(model.as_str());
    }
}

/// Sets the custom vocabulary and recognition boost runs read from now on (Settings › Personalization › Speech & Vocabulary).
pub fn set_vocabulary(entries: Vec<VocabularyEntry>, boost: RecognitionBoost) {
    vocabulary::apply_vocabulary(entries, boost);
}

/// 16 kHz mono f32 samples from their little-endian bytes (how the old webview sent them).
pub fn read_f32_samples(bytes: &[u8]) -> Result<Vec<f32>> {
    if !bytes.len().is_multiple_of(4) {
        return Err(Error::InvalidInput("audio isn't whole f32 samples".into()));
    }
    Ok(bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect())
}

/// An error as one plain sentence for the user (a failed meeting step, a live transcript's gap): its message without the
/// kind's prefix.
pub(crate) fn describe_error(error: &Error) -> String {
    match error {
        Error::NotFound(m)
        | Error::Conflict(m)
        | Error::InvalidInput(m)
        | Error::Constraint(m)
        | Error::Database(m)
        | Error::Network(m)
        | Error::ChecksumMismatch(m)
        | Error::Keychain(m)
        | Error::Unavailable(m)
        | Error::SetupRequired { message: m, .. }
        | Error::Internal(m) => m.clone(),
        Error::Io(_) | Error::Cancelled | Error::InvalidAddress(_) | Error::MicBusy(_) => error.to_string(),
    }
}

/// Sends the live text as an event (dictation: no meeting).
fn send_live_text(events: &Events, text: &LiveText) {
    events.send_event(Event::LiveTextUpdated {
        meeting_id: None,
        committed: text.committed.clone(),
        tentative: text.tentative.clone(),
    });
}

#[cfg(test)]
mod tests {
    use super::read_f32_samples;

    #[test]
    fn reads_little_endian_f32() {
        let bytes: Vec<u8> = [0.5f32, -1.0].iter().flat_map(|v| v.to_le_bytes()).collect();
        assert_eq!(read_f32_samples(&bytes).unwrap(), vec![0.5, -1.0]);
        assert!(read_f32_samples(&bytes[..3]).is_err());
    }
}
