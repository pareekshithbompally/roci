//! Read aloud: markdown as sentence chunks spoken by system voices, a voice model or a cloud model, one reply at a time.

pub mod marks;
mod measure;
mod playback;
#[cfg(target_os = "macos")]
mod system;
pub mod text;
pub mod voice_model;
mod voices;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::Mutex;
use serde::Serialize;

use crate::events::{Event, Events};
use crate::models::catalog::{Kind, LocalModel};
use crate::models::registry::keys::ModelRef;
use crate::models::{LANGUAGE, LocalEngine, ModelId, llama_server, storage};
use crate::transcription::audio::{encode_wav_at, resample};
use crate::{Error, Paths, Result};

pub use marks::{SpeechMark, SpokenChunk};
pub use measure::WordTimer;
use playback::Progress;
pub use voice_model::samples_of;
pub use voices::CloudVoice;
use voices::VoiceEngine;

/// The system voices' engine (its id predates iPhone support).
pub const SYSTEM_VOICES: &str = "macos";
/// Why a cloud voice can't speak in a build without cloud voices (the CLI, tests).
const NO_CLOUD_VOICES: &str = "Cloud voices aren't available here";

/// Makes one chunk's sound and marks.
type Synthesize = Box<dyn FnMut(&str) -> Result<SpokenChunk>>;

/// A reply rendered without playing it: one WAV file and its marks on the file's clock.
#[derive(Debug, Clone, PartialEq)]
pub struct SpeechFile {
    pub wav: Vec<u8>,
    pub marks: Vec<SpeechMark>,
}

/// A voice an engine can speak in: `id` is passed back to speak with it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct VoiceOption {
    pub id: String,
    pub name: String,
    /// A quality note (Premium, Enhanced) where the system reports one.
    pub detail: Option<&'static str>,
}

/// Where downloaded voice models run: the bundled llama-server's speech endpoint (the Mac's until now), or llama.cpp
/// in-process (docs/adr/0010). The app picks one at startup.
#[derive(Debug, Clone)]
pub enum VoiceRunner {
    Server,
    InProcess(LocalEngine),
}

/// Stops one reply's speech: a flag read between chunks, and a wake-up for whatever is waiting on that reply.
#[derive(Default)]
pub struct Halt {
    stopped: AtomicBool,
    wakers: Mutex<Vec<Box<dyn Fn() + Send>>>,
}

impl Halt {
    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
    }

    fn stop(&self) {
        let wakers = {
            let mut wakers = self.wakers.lock();
            self.stopped.store(true, Ordering::Release);
            std::mem::take(&mut *wakers)
        };
        wakers.iter().for_each(|wake| wake());
    }

    /// Runs `wake` once the reply is stopped (at once if it already is), so waiting code blocks instead of polling.
    pub fn on_stop(&self, wake: impl Fn() + Send + 'static) {
        let mut wakers = self.wakers.lock();
        if self.is_stopped() {
            drop(wakers);
            wake();
        } else {
            wakers.push(Box::new(wake));
        }
    }
}

/// The media type of what `render_speech` makes.
pub const WAV_MEDIA_TYPE: &str = "audio/wav";

/// How long a WAV file plays, in seconds (a rendered reply's length, for its row); None when it isn't one.
pub fn measure_wav_seconds(wav: &[u8]) -> Option<f64> {
    let reader = hound::WavReader::new(std::io::Cursor::new(wav)).ok()?;
    let rate = reader.spec().sample_rate;
    (rate > 0).then(|| f64::from(reader.duration()) / f64::from(rate))
}

/// Spoken chunks as one 16-bit mono WAV file, at the first chunk's rate.
fn build_wav(chunks: &[SpokenChunk]) -> Result<Vec<u8>> {
    let rate = chunks
        .iter()
        .map(|chunk| chunk.rate)
        .find(|rate| *rate > 0)
        .ok_or_else(|| Error::Internal("No sound was made".into()))?;
    let mut samples = Vec::new();
    for chunk in chunks {
        samples.extend(resample(&chunk.samples, chunk.rate, rate)?);
    }
    encode_wav_at(&samples, rate)
}

/// Read-aloud: the reply speaking now, and where voice models run. Cheap to clone; every clone shares the one reply.
#[derive(Clone)]
pub struct Speech {
    inner: Arc<Inner>,
}

struct Inner {
    paths: Arc<Paths>,
    events: Events,
    runner: VoiceRunner,
    cloud: Option<Arc<dyn CloudVoice>>,
    /// The reply speaking now.
    current: Mutex<Option<Arc<Halt>>>,
}

impl std::fmt::Debug for Speech {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Speech").finish_non_exhaustive()
    }
}

impl Speech {
    pub fn new(paths: Arc<Paths>, events: Events, runner: VoiceRunner, cloud: Option<Arc<dyn CloudVoice>>) -> Self {
        Self {
            inner: Arc::new(Inner {
                paths,
                events,
                runner,
                cloud,
                current: Mutex::new(None),
            }),
        }
    }

    /// Stops whatever is speaking and returns the new reply's halt.
    fn begin_reply(&self) -> Arc<Halt> {
        let halt = Arc::new(Halt::default());
        if let Some(previous) = self.inner.current.lock().replace(Arc::clone(&halt)) {
            previous.stop();
        }
        halt
    }

    /// Stops the reply speaking now, if any.
    pub fn stop_speech(&self) {
        if let Some(current) = self.inner.current.lock().take() {
            current.stop();
        }
    }

    /// Stops speaking before the voice model `model` is deleted (whatever speaks: as before, the reply isn't checked
    /// for the model). Call it before `Models::delete_model` deletes a voice model's files; that call frees the
    /// in-process engine's voice.
    pub fn forget_model(&self, model: &ModelId) {
        tracing::debug!("stopping read-aloud: {model} is being deleted");
        self.stop_speech();
    }

    /// Speaks a reply in `engine` and `voice` (`timer` times words a voice doesn't), sending its chunk, mark and finish events.
    pub async fn speak_reply(
        &self,
        request_id: u64,
        text: &str,
        engine: &str,
        voice: Option<String>,
        timer: Option<WordTimer>,
    ) -> Result<()> {
        let speakable = text::to_speakable_text(text);
        if speakable.is_empty() {
            return Ok(());
        }
        let stop = self.begin_reply();
        let events = self.inner.events.clone();
        let report = move |progress: Progress| events.send_event(make_progress_event(request_id, progress));
        let engine = engine.to_string();
        let this = self.clone();
        let runtime = tokio::runtime::Handle::current();
        let spoken = tokio::task::spawn_blocking(move || {
            let (chunks, synthesize) = this.prepare_voice(runtime, &engine, &speakable, voice, timer)?;
            playback::play_chunks(chunks, stop, report, synthesize)
        })
        .await
        .map_err(Error::from)
        .and_then(|result| result);
        self.touch_voice_model();
        self.inner.events.send_event(Event::SpeechFinished { request_id });
        spoken
    }

    /// A reply rendered in `engine` and `voice` into one WAV file with its marks, unplayed (Save audio, `generate_audio`).
    pub async fn render_speech(
        &self,
        text: &str,
        engine: &str,
        voice: Option<String>,
        timer: Option<WordTimer>,
    ) -> Result<SpeechFile> {
        let speakable = text::to_speakable_text(text);
        if speakable.is_empty() {
            return Err(Error::InvalidInput("There's nothing to read in this reply".into()));
        }
        let engine = engine.to_string();
        let this = self.clone();
        let runtime = tokio::runtime::Handle::current();
        let file = tokio::task::spawn_blocking(move || {
            let (chunks, mut synthesize) = this.prepare_voice(runtime, &engine, &speakable, voice, timer)?;
            let spoken = chunks
                .iter()
                .map(|chunk| synthesize(chunk))
                .collect::<Result<Vec<_>>>()?;
            Ok(SpeechFile {
                wav: build_wav(&spoken)?,
                marks: marks::place_on_timeline(&spoken),
            })
        })
        .await
        .map_err(Error::from)
        .and_then(|result| result);
        self.touch_voice_model();
        file
    }

    /// The voices `engine` speaks in, its default first (a model's are listed before it's downloaded).
    pub fn list_voices(&self, engine: &str) -> Result<Vec<VoiceOption>> {
        self.list_engine_voices(&VoiceEngine::find(engine)?)
    }

    /// The voice `engine` speaks in, as a person names it ("Soprano 1.1 · Lily", a macOS voice); None when unknown.
    pub fn describe_voice(&self, engine: &str, voice: Option<&str>) -> Option<String> {
        let engine = VoiceEngine::find(engine).ok()?;
        let voices = self.list_engine_voices(&engine).ok().unwrap_or_default();
        let spoken = voice
            .and_then(|id| voices.iter().find(|v| v.id == id))
            .or_else(|| voices.first())
            .map(|v| v.name.clone());
        match engine.model_name() {
            None => spoken,
            Some(model) => Some(spoken.map_or_else(|| model.to_string(), |name| format!("{model} · {name}"))),
        }
    }

    fn list_engine_voices(&self, engine: &VoiceEngine) -> Result<Vec<VoiceOption>> {
        Ok(match engine {
            VoiceEngine::System => list_system_voices(LANGUAGE)?,
            VoiceEngine::Local(model) => model
                .voices
                .iter()
                .map(|v| VoiceOption {
                    id: v.id.to_string(),
                    name: v.name.to_string(),
                    detail: None,
                })
                .collect(),
            VoiceEngine::Cloud(model) => self
                .inner
                .cloud
                .as_ref()
                .map(|cloud| cloud.list_voices(model))
                .unwrap_or_default(),
        })
    }

    /// The in-process engine keeps its voice loaded until it idles from now.
    fn touch_voice_model(&self) {
        if let VoiceRunner::InProcess(engine) = &self.inner.runner {
            engine.touch_model(Kind::Voice);
        }
    }

    /// `speakable` in sentence chunks and the engine's synthesizer in `voice`, `timer` timing words it doesn't.
    fn prepare_voice(
        &self,
        runtime: tokio::runtime::Handle,
        engine: &str,
        speakable: &str,
        voice: Option<String>,
        timer: Option<WordTimer>,
    ) -> Result<(Vec<String>, Synthesize)> {
        let engine = VoiceEngine::find(engine)?;
        let times_its_words = matches!(engine, VoiceEngine::System);
        let synthesize = self.build_synthesizer(runtime.clone(), engine, voice)?;
        let synthesize = match timer.filter(|_| !times_its_words) {
            Some(timer) => with_word_times(synthesize, timer, runtime),
            None => synthesize,
        };
        Ok((text::split_into_sentences(speakable), synthesize))
    }

    /// The engine as a maker of each chunk's sound and marks in `voice`.
    fn build_synthesizer(
        &self,
        runtime: tokio::runtime::Handle,
        engine: VoiceEngine,
        voice: Option<String>,
    ) -> Result<Synthesize> {
        Ok(match engine {
            VoiceEngine::System => Box::new(move |chunk: &str| render_system_chunk(chunk, voice.as_deref())),
            VoiceEngine::Local(model) => Box::new(self.build_model_voice(runtime, model, voice)?),
            VoiceEngine::Cloud(model) => Box::new(self.build_cloud_voice(runtime, model, voice)?),
        })
    }

    /// A cloud model's chunks, each one request through `CloudVoice`. Runs on a blocking thread (`runtime` runs it).
    fn build_cloud_voice(
        &self,
        runtime: tokio::runtime::Handle,
        model: ModelRef,
        voice: Option<String>,
    ) -> Result<impl FnMut(&str) -> Result<SpokenChunk> + use<>> {
        let cloud = self
            .inner
            .cloud
            .clone()
            .ok_or_else(|| Error::Unavailable(NO_CLOUD_VOICES.into()))?;
        Ok(move |chunk: &str| {
            let (samples, rate) = samples_of(&runtime.block_on(cloud.speak(&model, chunk, voice.as_deref()))?)?;
            Ok(SpokenChunk::sentence(chunk, samples, rate))
        })
    }

    /// A downloaded voice model's chunks: llama-server's speech endpoint, or llama.cpp in-process. Runs on a blocking
    /// thread (`runtime` runs the server's request).
    fn build_model_voice(
        &self,
        runtime: tokio::runtime::Handle,
        model: &'static LocalModel,
        voice: Option<String>,
    ) -> Result<impl FnMut(&str) -> Result<SpokenChunk> + use<>> {
        let paths = Arc::clone(&self.inner.paths);
        let main = storage::get_installed_path(&paths, model, model.main_file())?;
        let in_process = match &self.inner.runner {
            VoiceRunner::Server => None,
            VoiceRunner::InProcess(local) => {
                let projector = model
                    .files
                    .iter()
                    .find(|f| f.name.contains("mmproj"))
                    .ok_or_else(|| Error::NotFound(format!("the model {} has no audio projector", model.id)))?;
                let projector = storage::get_installed_path(&paths, model, projector)?;
                Some((local.clone(), projector))
            }
        };
        Ok(move |chunk: &str| {
            let wav = match &in_process {
                None => runtime.block_on(llama_server::speak_on_server(&paths, model.id, chunk, voice.as_deref()))?,
                Some((local, projector)) => local.speak_text(model.id, &main, projector, chunk, voice.as_deref())?,
            };
            let (samples, rate) = samples_of(&wav)?;
            Ok(SpokenChunk::sentence(chunk, samples, rate))
        })
    }
}

/// A playback report as the event the app reads.
fn make_progress_event(request_id: u64, progress: Progress) -> Event {
    let index = |i: usize| u32::try_from(i).unwrap_or(u32::MAX);
    match progress {
        Progress::Chunk { index: chunk, text } => Event::SpeechChunkStarted {
            request_id,
            index: index(chunk),
            text: text.to_string(),
        },
        Progress::Mark { chunk, mark } => Event::SpeechMarkStarted {
            request_id,
            chunk: index(chunk),
            mark: mark.clone(),
        },
    }
}

/// `synthesize` with each chunk's words timed by `timer`; a chunk it can't time keeps its sentence mark.
fn with_word_times(mut synthesize: Synthesize, timer: WordTimer, runtime: tokio::runtime::Handle) -> Synthesize {
    Box::new(move |chunk: &str| {
        let mut spoken = synthesize(chunk)?;
        match timer.time_words(&runtime, chunk, &spoken.samples, spoken.rate) {
            Ok(words) => spoken.add_words(words),
            Err(error) => tracing::warn!("words not timed, the chunk keeps its sentence: {error}"),
        }
        Ok(spoken)
    })
}

#[cfg(target_os = "macos")]
fn list_system_voices(language: &str) -> Result<Vec<VoiceOption>> {
    Ok(system::list_system_voices(language))
}

#[cfg(target_os = "macos")]
fn render_system_chunk(text: &str, voice: Option<&str>) -> Result<SpokenChunk> {
    system::render_system_chunk(text, voice)
}

#[cfg(not(target_os = "macos"))]
fn list_system_voices(_language: &str) -> Result<Vec<VoiceOption>> {
    Err(Error::Unavailable("system voices need macOS".into()))
}

#[cfg(not(target_os = "macos"))]
fn render_system_chunk(_text: &str, _voice: Option<&str>) -> Result<SpokenChunk> {
    Err(Error::Unavailable("system voices need macOS".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn rendered_chunks_become_one_wav_at_the_first_chunks_rate() {
        let second = |rate: u32| SpokenChunk::sentence("One.", vec![0.5; rate as usize], rate);
        let wav = build_wav(&[second(16_000), second(24_000)]).unwrap();
        let reader = hound::WavReader::new(std::io::Cursor::new(wav)).unwrap();
        assert_eq!(reader.spec().sample_rate, 16_000);
        assert!(
            (reader.duration() as i64 - 32_000).abs() < 1_000,
            "two seconds: {}",
            reader.duration()
        );
        assert!(build_wav(&[]).is_err());
        let seconds = measure_wav_seconds(&build_wav(&[second(16_000)]).unwrap()).unwrap();
        assert!((seconds - 1.0).abs() < 0.01, "one second: {seconds}");
    }

    /// The system voice renders a sentence to sound without playing it. AVFAudio hands the buffers over on the main queue,
    /// which only the app's run loop serves (the test harness has none), so this runs in the app, not here.
    #[test]
    #[ignore = "needs the app's main run loop"]
    fn the_system_voice_renders_without_playing() {
        let spoken = render_system_chunk("The quarterly review is on Friday.", None).unwrap();
        assert!(
            spoken.rate > 0 && spoken.samples.len() > spoken.rate as usize / 2,
            "{} samples at {}",
            spoken.samples.len(),
            spoken.rate
        );
        let words: Vec<u64> = spoken
            .marks
            .iter()
            .filter(|m| m.unit == marks::MarkUnit::Word)
            .map(|m| m.at_ms)
            .collect();
        assert!(
            !words.is_empty() && words.windows(2).all(|pair| pair[0] <= pair[1]),
            "{words:?}"
        );
        assert!(
            words.last().is_some_and(|last| *last < spoken.duration_ms()),
            "{words:?}"
        );
    }

    #[test]
    fn a_halt_wakes_waiters_registered_before_and_after_the_stop() {
        let halt = Halt::default();
        let (woken, wakes) = mpsc::channel();
        let early = woken.clone();
        halt.on_stop(move || early.send("before").unwrap());
        assert!(wakes.try_recv().is_err(), "nothing runs before the stop");
        halt.stop();
        halt.on_stop(move || woken.send("after").unwrap());
        assert!(halt.is_stopped());
        assert_eq!(wakes.try_iter().collect::<Vec<_>>(), ["before", "after"]);
    }
}
