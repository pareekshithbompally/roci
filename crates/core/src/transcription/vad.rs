//! Speech detection (Silero VAD, bundled): only speech reaches a transcription model, which would invent text for silence.

use std::path::Path;
use std::time::Duration;

use parking_lot::Mutex;
use serde::Serialize;
use transcribe_cpp::{Backend, Model, ModelOptions, VadOptions, VadSession};

use super::audio::SAMPLE_RATE;
use super::engine::{init_logging, to_engine_error};
use crate::Result;

/// The bundled model's file name in `Paths::resources`.
pub const MODEL_RESOURCE: &str = "silero-vad-v6.2-F32.gguf";

/// A frame this likely to be speech is speech: 0.4 still hears a whisper at -43 dBFS and rejects a meeting's silence.
const THRESHOLD: f64 = 0.4;
/// Shorter speech is dropped: 160 ms keeps a short "Ok" and rejects clicks and keys.
const MIN_SPEECH_MS: i32 = 160;
/// Pauses shorter than this stay inside one span.
const MIN_SILENCE_MS: i32 = 800;
/// Audio kept on both sides of speech, so word edges aren't clipped.
const SPEECH_PAD_MS: i32 = 120;

/// One span of speech in samples of the input: `[start, end)`.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct SpeechSpan {
    pub start_sample: i64,
    pub end_sample: i64,
}

/// The detector, loaded on first use and kept (1 MB, on the CPU); calls are blocking and serialized.
#[derive(Default)]
pub(super) struct SpeechDetector {
    session: Mutex<Option<VadSession>>,
}

impl SpeechDetector {
    /// The speech spans in 16 kHz mono `pcm`, by the model at `path`.
    pub(super) fn find_spans(&self, path: &Path, pcm: &[f32]) -> Result<Vec<SpeechSpan>> {
        let mut slot = self.session.lock();
        let mut session = match slot.take() {
            Some(session) => session,
            None => load_detector(path)?,
        };
        let spans = detect_speech(&mut session, pcm);
        *slot = Some(session);
        spans
    }
}

/// Quiet this long ends a stretch of speech while someone is being listened to: its words are finished meanwhile.
const STRETCH_QUIET: Duration = Duration::from_millis(300);
/// Once speech is under way, a frame is quiet only below this: a word's soft end doesn't end it.
const QUIET_BELOW: f32 = 0.25;

/// What the newest audio changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SpeechChange {
    Started,
    /// It has been quiet for `quiet`.
    Ended {
        quiet: Duration,
    },
}

/// Finds speech in audio as it comes, for one listener.
pub(crate) struct SpeechWatch {
    session: VadSession,
    /// Samples in one of the model's frames.
    frame: u32,
    is_speech: bool,
    /// Frames in a row that say the opposite of `is_speech`.
    against: u32,
}

impl SpeechWatch {
    pub(crate) fn open(path: &Path) -> Result<Self> {
        let model = load_detector_model(path)?;
        let facts = model.vad_info().map_err(to_engine_error)?;
        let session = model.vad_session().map_err(to_engine_error)?;
        Ok(Self {
            session,
            frame: facts.frame_samples.unsigned_abs(),
            is_speech: false,
            against: 0,
        })
    }

    /// Takes 16 kHz mono `pcm`; at most one change is told for it.
    pub(crate) fn hear(&mut self, pcm: &[f32]) -> Result<Option<SpeechChange>> {
        let heard = self.session.stream_feed(pcm).map_err(to_engine_error)?;
        Ok(heard.probs.into_iter().filter_map(|speech| self.weigh(speech)).last())
    }

    fn weigh(&mut self, speech: f32) -> Option<SpeechChange> {
        let disagrees = if self.is_speech {
            speech < QUIET_BELOW
        } else {
            f64::from(speech) >= THRESHOLD
        };
        self.against = if disagrees { self.against + 1 } else { 0 };
        let lasted = Duration::from_secs_f64(f64::from(self.against * self.frame) / f64::from(SAMPLE_RATE));
        if self.is_speech && lasted >= STRETCH_QUIET {
            (self.is_speech, self.against) = (false, 0);
            return Some(SpeechChange::Ended { quiet: lasted });
        }
        if !self.is_speech && lasted >= Duration::from_millis(MIN_SPEECH_MS.unsigned_abs().into()) {
            (self.is_speech, self.against) = (true, 0);
            return Some(SpeechChange::Started);
        }
        None
    }
}

/// The CPU loads it in milliseconds and gives the reference results; a first Metal start can take seconds.
fn load_detector(path: &Path) -> Result<VadSession> {
    load_detector_model(path)?.vad_session().map_err(to_engine_error)
}

fn load_detector_model(path: &Path) -> Result<Model> {
    init_logging();
    Model::load_with(
        path,
        &ModelOptions {
            backend: Backend::Cpu,
            ..ModelOptions::default()
        },
    )
    .map_err(to_engine_error)
}

fn detect_speech(session: &mut VadSession, pcm: &[f32]) -> Result<Vec<SpeechSpan>> {
    let options = VadOptions {
        threshold: THRESHOLD,
        min_speech_ms: MIN_SPEECH_MS,
        min_silence_ms: MIN_SILENCE_MS,
        speech_pad_ms: SPEECH_PAD_MS,
        ..VadOptions::default()
    };
    let result = session.run(pcm, &options).map_err(to_engine_error)?;
    Ok(result
        .segments
        .iter()
        .map(|s| SpeechSpan {
            start_sample: s.start_sample,
            end_sample: s.end_sample,
        })
        .collect())
}
