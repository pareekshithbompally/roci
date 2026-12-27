//! The warm engine: one model loaded at a time, dropped when idle; calls are blocking and serialized.

use std::io::Cursor;
use std::ops::Range;
use std::path::Path;
use std::sync::Once;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use transcribe_cpp::{
    Backend, DeviceType, Feature, Itn, Model, ModelOptions, RunOptions, Session, SessionOptions, Transcript,
};

use super::audio::{self, read_wav};
use super::language::SpeechLanguage;
use super::vocabulary::VocabularySlot;
use crate::models::catalog;
use crate::models::gpu::{self, Place, Priority};
use crate::models::readings::log_memory;
use crate::settings::personalization::SpeechScript;
use crate::{Error, Result};

/// The engine's input: 16 kHz mono (the pipeline sends 16-bit PCM WAV at this rate).
const SAMPLE_RATE: usize = audio::SAMPLE_RATE as usize;
/// A cut between windows lands on the quietest 20 ms in the window's last 3 s.
const CUT_FRAME: usize = SAMPLE_RATE / 50;
const CUT_SEARCH: usize = 3 * SAMPLE_RATE;

/// One timed piece of text, in seconds from the start of the audio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct TimedText {
    pub text: String,
    pub start: f64,
    pub end: f64,
}

/// What an engine heard: its timed segments, and each word's own time when the model gives them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Timed {
    pub segments: Vec<TimedText>,
    #[serde(default)]
    pub words: Vec<TimedText>,
}

pub(super) struct Loaded {
    id: &'static str,
    /// Where it was loaded, and so runs.
    pub(super) place: Place,
    pub(super) session: Session,
    /// Longest audio per run in samples; 0 = no limit (the family chunks itself).
    max_samples: usize,
    /// The model can transcribe audio while it's still arriving.
    pub(super) streams: bool,
    /// The model can pick the language among a few it is given; others detect among all they know.
    detects_among: bool,
    /// How runs take the custom vocabulary.
    vocabulary: VocabularySlot,
}

impl Loaded {
    /// Run options for `language` (spelled as the model lists it), given the `terms` that may be heard.
    pub(super) fn build_run_options(&self, language: &SpeechLanguage, terms: &[String]) -> RunOptions {
        let options = RunOptions {
            language: language.language.clone(),
            candidate_languages: if self.detects_among {
                language.candidates.clone()
            } else {
                Vec::new()
            },
            itn: match language.script {
                SpeechScript::Mixed => Itn::On,
                SpeechScript::Native => Itn::Default,
            },
            ..RunOptions::default()
        };
        self.vocabulary.add_vocabulary(options, terms)
    }
}

#[derive(Default)]
pub(crate) struct Engine {
    loaded: Mutex<Option<Loaded>>,
    /// Bumped by every call, so an idle timer only unloads if nothing ran since.
    generation: AtomicU64,
}

impl Engine {
    /// Marks activity; the returned generation is what an idle timer checks.
    pub(super) fn touch(&self) -> u64 {
        self.generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub(super) fn unload_if_idle(&self, generation: u64) {
        if self.generation.load(Ordering::SeqCst) == generation {
            self.unload();
        }
    }

    fn unload(&self) {
        self.loaded.lock().take();
        log_memory("unloaded speech-to-text");
    }

    /// Frees the model under memory pressure, unless it is transcribing right now.
    pub(super) fn release_if_idle(&self) {
        if let Some(mut loaded) = self.loaded.try_lock()
            && loaded.take().is_some()
        {
            log_memory("memory pressure: unloaded speech-to-text");
        }
    }

    /// Lets go of a model about to be deleted (no-op when another is warm).
    pub(super) fn forget(&self, id: &str) {
        let mut loaded = self.loaded.lock();
        if loaded.as_ref().is_some_and(|l| l.id == id) {
            loaded.take();
        }
    }

    /// Frees a model on a GPU that can't be used now; one still loading or running frees itself, waited for up to `limit`.
    /// False when it is still busy then.
    pub(super) fn release_misplaced(&self, limit: Duration) -> bool {
        let Some(mut loaded) = self.loaded.try_lock_for(limit) else {
            tracing::warn!("the speech model was still busy after {limit:?}");
            return false;
        };
        drop_misplaced(&mut loaded);
        true
    }

    /// Runs `work` on the model at `path` (loaded where it belongs now, if needed), holding the engine for the whole call.
    pub(super) fn with_loaded<R>(
        &self,
        id: &'static str,
        path: &Path,
        work: impl FnOnce(&mut Loaded) -> Result<R>,
    ) -> Result<R> {
        let mut guard = self.loaded.lock();
        let place = gpu::get_place();
        if guard.as_ref().map(|l| (l.id, l.place)) != Some((id, place)) {
            guard.take();
            *guard = Some(load_model(id, path, place)?);
        }
        let worked = work(
            guard
                .as_mut()
                .ok_or_else(|| Error::NotFound(format!("the model {id} isn't downloaded")))?,
        );
        drop_misplaced(&mut guard);
        worked
    }

    /// Loads the model at `path` if another (or none) is warm, so the next run finds it ready.
    pub(super) fn warm(&self, id: &'static str, path: &Path) -> Result<()> {
        self.with_loaded(id, path, |_| Ok(()))
    }

    /// Transcribes 16 kHz mono samples, holding the engine then the GPU one window at a time so live chunks get in between.
    pub(crate) fn transcribe(
        &self,
        id: &'static str,
        path: &Path,
        pcm: &[f32],
        language: &SpeechLanguage,
        terms: &[String],
    ) -> Result<Timed> {
        let max_samples = self.with_loaded(id, path, |loaded| Ok(loaded.max_samples))?;
        let mut out = Timed::default();
        for window in cut_windows(pcm, max_samples) {
            let span = (to_seconds(window.start), to_seconds(window.end));
            let transcript = self.run_window(id, path, &pcm[window], language, terms)?;
            let heard = to_timed(keep_heard(transcript, span)?, span);
            out.segments.extend(heard.segments);
            out.words.extend(heard.words);
        }
        Ok(out)
    }

    /// One window's run; one whose model lost the GPU while it waited runs again where the model belongs then.
    fn run_window(
        &self,
        id: &'static str,
        path: &Path,
        pcm: &[f32],
        language: &SpeechLanguage,
        terms: &[String],
    ) -> Result<transcribe_cpp::Result<Transcript>> {
        loop {
            let ran = self.with_loaded(id, path, |loaded| {
                let options = loaded.build_run_options(language, terms);
                Ok(gpu::run_in_place(loaded.place, Priority::Realtime, || {
                    loaded.session.run(pcm, &options)
                }))
            })?;
            if let Some(ran) = ran {
                return Ok(ran);
            }
        }
    }
}

/// Lets go of a model whose place can't be used now.
fn drop_misplaced(loaded: &mut Option<Loaded>) {
    if loaded.take_if(|loaded| !gpu::may_run_in(loaded.place)).is_some() {
        log_memory("left the GPU: unloaded speech-to-text");
    }
}

/// 16-bit PCM WAV at the engine's rate, mono → samples in [-1, 1]; any other shape is refused before it is read.
pub fn decode_wav(bytes: &[u8]) -> Result<Vec<f32>> {
    let invalid = |e: hound::Error| Error::InvalidInput(e.to_string());
    let spec = hound::WavReader::new(Cursor::new(bytes)).map_err(invalid)?.spec();
    if spec.channels != 1 || spec.sample_rate != audio::SAMPLE_RATE || spec.bits_per_sample != 16 {
        return Err(Error::InvalidInput(format!(
            "expected 16 kHz mono 16-bit, got {spec:?}"
        )));
    }
    Ok(read_wav(bytes).map_err(invalid)?.0)
}

fn load_model(id: &'static str, path: &Path, place: Place) -> Result<Loaded> {
    init_logging();
    let options = ModelOptions {
        backend: match place {
            Place::Gpu => Backend::Auto,
            Place::Cpu => Backend::CpuAccel,
        },
        ..ModelOptions::default()
    };
    let model = Model::load_with(path, &options).map_err(to_engine_error)?;
    let capabilities = model.capabilities().map_err(to_engine_error)?;
    let max_ms = find_run_limit_ms(
        capabilities.max_audio_ms,
        catalog::find_model(id).ok().and_then(|m| m.max_run_ms),
    );
    // On a GPU only the decoder runs on the CPU; extra ggml worker threads would spin and stall it.
    let on_gpu = model
        .device()
        .is_ok_and(|d| matches!(d.device_type, DeviceType::Gpu | DeviceType::Igpu));
    let session_options = SessionOptions {
        n_threads: if on_gpu { 1 } else { 0 },
        ..SessionOptions::default()
    };
    let session = model.session_with(&session_options).map_err(to_engine_error)?;
    let vocabulary = VocabularySlot::of_model(&model);
    let detects_among = model.supports(Feature::CandidateLanguages);
    tracing::info!("loaded {id} on {} (max {max_ms} ms per run)", model.backend());
    log_memory(&format!("loaded {id}"));
    Ok(Loaded {
        id,
        place,
        session,
        max_samples: max_ms * SAMPLE_RATE / 1000,
        streams: capabilities.supports_streaming,
        detects_among,
        vocabulary,
    })
}

/// The longest audio per run, ms: the model's own limit, lowered to the clip length the catalog says it was trained on; 0 = none.
fn find_run_limit_ms(reported: i64, trained: Option<usize>) -> usize {
    let reported = usize::try_from(reported.max(0)).unwrap_or_default();
    match trained {
        Some(trained) if reported == 0 || trained < reported => trained,
        _ => reported,
    }
}

/// Routes transcribe.cpp's logging into the app log, once, before its first model loads.
pub(super) fn init_logging() {
    static LOGGING: Once = Once::new();
    LOGGING.call_once(transcribe_cpp::init_logging);
}

pub(super) fn to_engine_error(error: transcribe_cpp::Error) -> Error {
    Error::Internal(error.to_string())
}

/// A window's run → what it heard: stopped early (repeating, at its output cap) keeps its text; too short is silence.
fn keep_heard(result: transcribe_cpp::Result<Transcript>, (start, end): (f64, f64)) -> Result<Transcript> {
    match result {
        Err(
            transcribe_cpp::Error::OutputRepetition {
                message,
                partial: Some(partial),
            }
            | transcribe_cpp::Error::OutputTruncated {
                message,
                partial: Some(partial),
            },
        ) => {
            tracing::warn!(
                start,
                end,
                "speech-to-text stopped early, kept what it heard: {message}"
            );
            Ok(*partial)
        }
        Err(transcribe_cpp::Error::InputTooShort(_)) => Ok(Transcript::default()),
        result => result.map_err(to_engine_error),
    }
}

fn to_seconds(sample: usize) -> f64 {
    sample as f64 / SAMPLE_RATE as f64
}

/// Timed segments and words shifted onto the audio's clock; untimed text gives one segment spanning its window.
fn to_timed(transcript: Transcript, (start, end): (f64, f64)) -> Timed {
    let at = |ms: i64| start + ms as f64 / 1000.0;
    let words = transcript
        .words
        .into_iter()
        .filter(|w| !w.text.trim().is_empty())
        .map(|w| TimedText {
            text: w.text.trim().to_string(),
            start: at(w.t0_ms.max(0)),
            end: at(w.t1_ms.max(w.t0_ms).max(0)),
        })
        .collect();
    let mut segments: Vec<TimedText> = transcript
        .segments
        .into_iter()
        .filter(|s| s.t1_ms > s.t0_ms && !s.text.trim().is_empty())
        .map(|s| TimedText {
            text: s.text.trim().to_string(),
            start: at(s.t0_ms),
            end: at(s.t1_ms),
        })
        .collect();
    let text = transcript.text.trim();
    if segments.is_empty() && !text.is_empty() {
        segments.push(TimedText {
            text: text.to_string(),
            start,
            end,
        });
    }
    Timed { segments, words }
}

/// The audio as runs the model accepts: whole, or windows of at most `max` samples cut at quiet moments.
#[allow(
    clippy::single_range_in_vec_init,
    reason = "a list of windows that may hold just one"
)]
pub(super) fn cut_windows(pcm: &[f32], max: usize) -> Vec<Range<usize>> {
    if max == 0 || pcm.len() <= max {
        return vec![0..pcm.len()];
    }
    let mut out = Vec::new();
    let mut start = 0;
    while pcm.len() - start > max {
        let end = find_quietest_cut(pcm, start + max.saturating_sub(CUT_SEARCH).max(1), start + max);
        out.push(start..end);
        start = end;
    }
    out.push(start..pcm.len());
    out
}

/// The start of the lowest-energy frame in `from..to`.
fn find_quietest_cut(pcm: &[f32], from: usize, to: usize) -> usize {
    (from..to.saturating_sub(CUT_FRAME).max(from + 1))
        .step_by(CUT_FRAME)
        .min_by(|&a, &b| measure_energy(&pcm[a..a + CUT_FRAME]).total_cmp(&measure_energy(&pcm[b..b + CUT_FRAME])))
        .unwrap_or(to)
}

fn measure_energy(frame: &[f32]) -> f32 {
    frame.iter().map(|s| s * s).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One window stuck repeating keeps what it heard, so the meeting around it is never lost.
    #[test]
    fn a_window_stopped_early_keeps_what_it_heard() {
        let heard = Transcript {
            text: "we ship on friday".into(),
            ..Default::default()
        };
        let stopped = Err(transcribe_cpp::Error::OutputRepetition {
            message: "output repetition".into(),
            partial: Some(Box::new(heard)),
        });
        assert_eq!(keep_heard(stopped, (0.0, 30.0)).unwrap().text, "we ship on friday");
        let short = Err(transcribe_cpp::Error::InputTooShort("too short".into()));
        assert!(keep_heard(short, (0.0, 0.1)).unwrap().text.is_empty());
        let failed = Err(transcribe_cpp::Error::Aborted {
            message: "aborted".into(),
            partial: None,
        });
        assert!(keep_heard(failed, (0.0, 30.0)).is_err());
    }

    fn wav(rate: u32, channels: u16) -> Vec<u8> {
        let spec = hound::WavSpec {
            channels,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut out = Cursor::new(Vec::new());
        let mut writer = hound::WavWriter::new(&mut out, spec).unwrap();
        for sample in [0i16, i16::MAX, -i16::MAX, 0] {
            writer.write_sample(sample).unwrap();
        }
        writer.finalize().unwrap();
        out.into_inner()
    }

    #[test]
    fn decodes_16k_mono_only() {
        let full = f32::from(i16::MAX) / 32_768.0;
        assert_eq!(decode_wav(&wav(16_000, 1)).unwrap(), vec![0.0, full, -full, 0.0]);
        assert!(decode_wav(&wav(48_000, 1)).is_err());
        assert!(decode_wav(&wav(16_000, 2)).is_err());
    }

    #[test]
    fn a_trained_clip_length_lowers_the_run_limit() {
        assert_eq!(find_run_limit_ms(400_000, Some(30_000)), 30_000);
        assert_eq!(find_run_limit_ms(0, Some(30_000)), 30_000);
        assert_eq!(find_run_limit_ms(20_000, Some(30_000)), 20_000);
        assert_eq!(find_run_limit_ms(400_000, None), 400_000);
        assert_eq!(find_run_limit_ms(-1, None), 0);
    }

    #[test]
    #[allow(clippy::single_range_in_vec_init, reason = "one window")]
    fn short_audio_is_one_window() {
        assert_eq!(cut_windows(&[0.0; 100], 0), vec![0..100]);
        assert_eq!(cut_windows(&[0.0; 100], 200), vec![0..100]);
    }

    #[test]
    fn long_audio_is_cut_at_the_quiet_moment() {
        let max = 10 * SAMPLE_RATE;
        let mut pcm = vec![0.5f32; 25 * SAMPLE_RATE];
        let silence = 8 * SAMPLE_RATE;
        pcm[silence..silence + CUT_FRAME].fill(0.0);
        let windows = cut_windows(&pcm, max);
        assert_eq!(windows[0], 0..silence);
        assert!(windows.iter().all(|w| w.len() <= max));
        assert_eq!(windows.last().unwrap().end, pcm.len());
    }

    /// A downloaded speech model transcribes a recording through the warm engine.
    #[test]
    #[ignore = "needs a downloaded speech model"]
    fn the_warm_engine_transcribes_a_recording() {
        let pcm = decode_wav(&std::fs::read(std::env::var("ROCI_STT_WAV").unwrap()).unwrap()).unwrap();
        let id = catalog::find_model(&std::env::var("ROCI_STT_ID").unwrap()).unwrap().id;
        let path = std::env::var("ROCI_STT_GGUF").unwrap();
        let heard = Engine::default()
            .transcribe(id, Path::new(&path), &pcm, &SpeechLanguage::told("en"), &[])
            .unwrap();
        println!("{heard:?}");
        assert!(!heard.segments.is_empty());
    }

    /// Both engines in one process on the one ggml: Parakeet transcribes a recording.
    #[test]
    #[ignore = "needs downloaded models"]
    fn speech_and_chat_share_one_process() {
        use std::ffi::{CStr, CString, c_char, c_void};
        extern "C" fn collect(user: *mut c_void, event: *const c_char) {
            // SAFETY: `user` is the test's Mutex<String>; `event` is valid for this call.
            let (text, event) = unsafe { (&*(user as *const std::sync::Mutex<String>), CStr::from_ptr(event)) };
            let event: serde_json::Value = serde_json::from_slice(event.to_bytes()).unwrap();
            text.lock()
                .unwrap()
                .push_str(event["text"].as_str().unwrap_or_default());
        }
        let pcm = decode_wav(&std::fs::read(std::env::var("ROCI_STT_WAV").unwrap()).unwrap()).unwrap();
        let model = Model::load(std::env::var("ROCI_STT_GGUF").unwrap()).unwrap();
        let mut session = model.session_with(&SessionOptions::default()).unwrap();
        let heard = session
            .run(&pcm[..pcm.len().min(SAMPLE_RATE * 20)], &RunOptions::default())
            .unwrap();
        println!("PARAKEET: {}", heard.text);
        assert!(!heard.text.trim().is_empty());
        let path = CString::new(std::env::var("ROCI_LLAMA_GGUF").unwrap()).unwrap();
        let mut error = std::ptr::null_mut();
        // SAFETY: a valid C string; the handle is closed below.
        let chat = unsafe { llama_shim_sys::llama_shim_chat_open(path.as_ptr(), 2048, &mut error) };
        assert!(!chat.is_null(), "open failed");
        let body = serde_json::json!({ "stream_id": 1, "max_tokens": 32, "messages": [{ "role": "user", "content": "What is the capital of France? One word." }] });
        let body = CString::new(body.to_string()).unwrap();
        let text = std::sync::Mutex::new(String::new());
        // SAFETY: `text` outlives the call; the result string is freed below.
        let result = unsafe {
            llama_shim_sys::llama_shim_chat_reply(chat, body.as_ptr(), collect, &text as *const _ as *mut c_void)
        };
        // SAFETY: the shim's own string and handle, each freed once.
        unsafe { llama_shim_sys::llama_shim_free_string(result) };
        unsafe { llama_shim_sys::llama_shim_chat_close(chat) };
        let text = text.into_inner().unwrap();
        println!("LLAMA: {text}");
        assert!(text.contains("Paris"), "got: {text}");
    }
}
