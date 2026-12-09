//! Read aloud: markdown as sentence chunks spoken by system voices, a voice model or a cloud model, one reply at a time.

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
use crate::{Error, Paths, Result};

pub use voice_model::samples_of;
pub use voices::CloudVoice;
use voices::VoiceEngine;

/// The system voices' engine (its id predates iPhone support).
pub const SYSTEM_VOICES: &str = "macos";
/// Why a cloud voice can't speak in a build without cloud voices (the CLI, tests).
const NO_CLOUD_VOICES: &str = "Cloud voices aren't available here";

/// Makes one chunk's sound: mono samples and their rate.
type Synthesize = Box<dyn FnMut(&str) -> Result<(Vec<f32>, u32)>>;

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

/// Rendered chunks (each mono samples at its rate) as one 16-bit mono WAV file, at the first chunk's rate.
fn build_wav(parts: Vec<(Vec<f32>, u32)>) -> Result<Vec<u8>> {
    let rate = parts
        .first()
        .map(|(_, rate)| *rate)
        .ok_or_else(|| Error::Internal("No sound was made".into()))?;
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let to_internal = |e: hound::Error| Error::Internal(e.to_string());
    let mut bytes = std::io::Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(&mut bytes, spec).map_err(to_internal)?;
    for (samples, from) in parts {
        for sample in playback::resample(&samples, from, rate)? {
            writer
                .write_sample((sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16)
                .map_err(to_internal)?;
        }
    }
    writer.finalize().map_err(to_internal)?;
    Ok(bytes.into_inner())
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

    /// Speaks a reply's markdown with `engine` in `voice`, sending `Event::SpeechChunkStarted` as each chunk begins and
    /// `Event::SpeechFinished` once it ends (played out, stopped or failed). `request_id` is the caller's, echoed in
    /// both.
    pub async fn speak_reply(&self, request_id: u64, text: &str, engine: &str, voice: Option<String>) -> Result<()> {
        let speakable = text::to_speakable_text(text);
        if speakable.is_empty() {
            return Ok(());
        }
        let stop = self.begin_reply();
        let events = self.inner.events.clone();
        let on_chunk = move |index: usize, text: &str| {
            events.send_event(Event::SpeechChunkStarted {
                request_id,
                index: u32::try_from(index).unwrap_or(u32::MAX),
                text: text.to_string(),
            });
        };
        let engine = engine.to_string();
        let this = self.clone();
        let runtime = tokio::runtime::Handle::current();
        let spoken = tokio::task::spawn_blocking(move || {
            let (chunks, synthesizer) = this.prepare_voice(runtime, &engine, &speakable, voice.clone())?;
            match synthesizer {
                None => speak_with_system_voice(&chunks, voice.as_deref(), &stop, on_chunk),
                Some(synthesize) => voice_model::speak_chunks(chunks, stop, on_chunk, synthesize),
            }
        })
        .await
        .map_err(Error::from)
        .and_then(|result| result);
        self.touch_voice_model();
        self.inner.events.send_event(Event::SpeechFinished { request_id });
        spoken
    }

    /// A reply's markdown spoken by `engine` in `voice` into a WAV file's bytes, without playing it (Save in Read
    /// Aloud).
    pub async fn render_speech(&self, text: &str, engine: &str, voice: Option<String>) -> Result<Vec<u8>> {
        let speakable = text::to_speakable_text(text);
        if speakable.is_empty() {
            return Err(Error::InvalidInput("There's nothing to read in this reply".into()));
        }
        let engine = engine.to_string();
        let this = self.clone();
        let runtime = tokio::runtime::Handle::current();
        let wav = tokio::task::spawn_blocking(move || {
            let (chunks, synthesizer) = this.prepare_voice(runtime, &engine, &speakable, voice.clone())?;
            let parts = match synthesizer {
                None => render_with_system_voice(&chunks, voice.as_deref())?,
                Some(mut synthesize) => chunks
                    .iter()
                    .map(|chunk| synthesize(chunk))
                    .collect::<Result<Vec<_>>>()?,
            };
            build_wav(parts)
        })
        .await
        .map_err(Error::from)
        .and_then(|result| result);
        self.touch_voice_model();
        wav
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

    /// `speakable` in the engine's chunks, and its maker of their sound in `voice` (None: the system's voices).
    fn prepare_voice(
        &self,
        runtime: tokio::runtime::Handle,
        engine: &str,
        speakable: &str,
        voice: Option<String>,
    ) -> Result<(Vec<String>, Option<Synthesize>)> {
        let engine = VoiceEngine::find(engine)?;
        let chunks = text::split_into_chunks_of(speakable, engine.chunk_chars());
        Ok((chunks, self.build_synthesizer(runtime, engine, voice)?))
    }

    /// The engine as a maker of each chunk's sound in `voice`; None for the system's voices, which speak on their own.
    fn build_synthesizer(
        &self,
        runtime: tokio::runtime::Handle,
        engine: VoiceEngine,
        voice: Option<String>,
    ) -> Result<Option<Synthesize>> {
        Ok(match engine {
            VoiceEngine::System => None,
            VoiceEngine::Local(model) => Some(Box::new(self.build_model_voice(runtime, model, voice)?)),
            VoiceEngine::Cloud(model) => Some(Box::new(self.build_cloud_voice(runtime, model, voice)?)),
        })
    }

    /// A cloud model's chunks, each one request through `CloudVoice`. Runs on a blocking thread (`runtime` runs it).
    fn build_cloud_voice(
        &self,
        runtime: tokio::runtime::Handle,
        model: ModelRef,
        voice: Option<String>,
    ) -> Result<impl FnMut(&str) -> Result<(Vec<f32>, u32)> + use<>> {
        let cloud = self.inner.cloud.clone().ok_or_else(|| Error::Unavailable(NO_CLOUD_VOICES.into()))?;
        Ok(move |chunk: &str| samples_of(&runtime.block_on(cloud.speak(&model, chunk, voice.as_deref()))?))
    }

    /// A downloaded voice model's chunks: llama-server's speech endpoint, or llama.cpp in-process. Runs on a blocking
    /// thread (`runtime` runs the server's request).
    fn build_model_voice(
        &self,
        runtime: tokio::runtime::Handle,
        model: &'static LocalModel,
        voice: Option<String>,
    ) -> Result<impl FnMut(&str) -> Result<(Vec<f32>, u32)> + use<>> {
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
            samples_of(&wav)
        })
    }
}

#[cfg(target_os = "macos")]
fn list_system_voices(language: &str) -> Result<Vec<VoiceOption>> {
    Ok(system::list_system_voices(language))
}

#[cfg(target_os = "macos")]
fn speak_with_system_voice(
    chunks: &[String],
    voice: Option<&str>,
    halt: &Halt,
    on_chunk: impl FnMut(usize, &str),
) -> Result<()> {
    system::speak_with_system_voice(chunks, voice, halt, on_chunk)
}

#[cfg(target_os = "macos")]
fn render_with_system_voice(chunks: &[String], voice: Option<&str>) -> Result<Vec<(Vec<f32>, u32)>> {
    system::render_with_system_voice(chunks, voice)
}

#[cfg(not(target_os = "macos"))]
fn list_system_voices(_language: &str) -> Result<Vec<VoiceOption>> {
    Err(Error::Unavailable("system voices need macOS".into()))
}

#[cfg(not(target_os = "macos"))]
fn speak_with_system_voice(
    _chunks: &[String],
    _voice: Option<&str>,
    _halt: &Halt,
    _on_chunk: impl FnMut(usize, &str),
) -> Result<()> {
    Err(Error::Unavailable("system voices need macOS".into()))
}

#[cfg(not(target_os = "macos"))]
fn render_with_system_voice(_chunks: &[String], _voice: Option<&str>) -> Result<Vec<(Vec<f32>, u32)>> {
    Err(Error::Unavailable("system voices need macOS".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn rendered_chunks_become_one_wav_at_the_first_chunks_rate() {
        let second = |rate: u32| (vec![0.5; rate as usize], rate);
        let wav = build_wav(vec![second(16_000), second(24_000)]).unwrap();
        let reader = hound::WavReader::new(std::io::Cursor::new(wav)).unwrap();
        assert_eq!(reader.spec().sample_rate, 16_000);
        assert!(
            (reader.duration() as i64 - 32_000).abs() < 1_000,
            "two seconds: {}",
            reader.duration()
        );
        assert!(build_wav(Vec::new()).is_err());
        let seconds = measure_wav_seconds(&build_wav(vec![second(16_000)]).unwrap()).unwrap();
        assert!((seconds - 1.0).abs() < 0.01, "one second: {seconds}");
    }

    /// The system voice renders a sentence to sound without playing it. AVFAudio hands the buffers over on the main queue,
    /// which only the app's run loop serves (the test harness has none), so this runs in the app, not here.
    #[test]
    #[ignore = "needs the app's main run loop"]
    fn the_system_voice_renders_without_playing() {
        let parts = render_with_system_voice(&["The quarterly review is on Friday.".to_string()], None).unwrap();
        let (samples, rate) = &parts[0];
        assert!(
            *rate > 0 && samples.len() > *rate as usize / 2,
            "{} samples at {rate}",
            samples.len()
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
