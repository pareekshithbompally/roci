//! Read aloud: markdown as sentence chunks spoken by system voices, a voice model or a cloud model, one reply at a time.

pub mod duplex;
pub mod marks;
mod measure;
mod playback;
pub mod sentences;
#[cfg(target_os = "macos")]
mod system;
pub mod text;
pub mod voice_model;
mod voices;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use parking_lot::Mutex;
use serde::Serialize;
use tokio::sync::Notify;

use crate::events::{Event, Events};
use crate::models::catalog::{Kind, LocalModel};
use crate::models::reservation::check_unreserved;
use crate::models::{LANGUAGE, LocalEngine, ModelId, llama_server, storage};
use crate::transcription::audio::{encode_wav_at, resample};
use crate::{Error, Paths, Result};

pub use marks::{SpeechMark, SpokenChunk};
pub use measure::WordTimer;
use playback::Progress;
pub use voice_model::samples_of;
pub use voices::{Backup, CloudVoice, ReadingVoice};
use voices::{SpokenFor, VoiceEngine, find_time_limit};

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

/// Where downloaded voice models run: the bundled llama-server's speech endpoint, or llama.cpp in-process.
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

    /// Returns once the reply is stopped.
    async fn wait_for_stop(&self) {
        let stopped = Arc::new(Notify::new());
        let waker = Arc::clone(&stopped);
        self.on_stop(move || waker.notify_one());
        stopped.notified().await;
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

/// Several WAV files as one, played in turn; a single one as it is.
pub fn join_wavs(mut wavs: Vec<Vec<u8>>) -> Result<Vec<u8>> {
    if wavs.len() == 1 {
        return Ok(wavs.remove(0));
    }
    let to_chunk = |wav: &Vec<u8>| samples_of(wav).map(|(samples, rate)| SpokenChunk::sentence("", samples, rate));
    build_wav(&wavs.iter().map(to_chunk).collect::<Result<Vec<_>>>()?)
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

    /// Stops speaking before the voice model `model` is deleted.
    pub fn forget_model(&self, model: &ModelId) {
        tracing::debug!("stopping read-aloud: {model} is being deleted");
        self.stop_speech();
    }

    /// Speaks a reply in `voice` (`timer` times words a voice doesn't), sending its chunk, mark and finish events.
    pub async fn speak_reply(
        &self,
        request_id: u64,
        text: &str,
        voice: ReadingVoice,
        timer: Option<WordTimer>,
    ) -> Result<()> {
        let speakable = text::to_speakable_text(text);
        if speakable.is_empty() {
            return Ok(());
        }
        check_unreserved()?;
        let stop = self.begin_reply();
        let events = self.inner.events.clone();
        let report = move |progress: Progress| events.send_event(make_progress_event(request_id, progress));
        let this = self.clone();
        let runtime = tokio::runtime::Handle::current();
        let spoken = tokio::task::spawn_blocking(move || {
            let synthesize = this.read_in(voice, request_id, timer, runtime, Arc::clone(&stop));
            playback::play_chunks(text::split_into_sentences(&speakable), stop, report, synthesize)
        })
        .await
        .map_err(Error::from)
        .and_then(|result| result);
        self.touch_voice_model();
        self.inner.events.send_event(Event::SpeechFinished { request_id });
        match spoken {
            // Stopped while a sentence was being made: an end like any other.
            Err(Error::Cancelled) => Ok(()),
            spoken => spoken,
        }
    }

    /// A reply rendered in `engine` and `voice` into one WAV file with its marks, unplayed (Save audio, `roci_audio`).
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
        check_unreserved()?;
        let engine = VoiceEngine::find(engine)?;
        let this = self.clone();
        let runtime = tokio::runtime::Handle::current();
        let file = tokio::task::spawn_blocking(move || {
            // No backup: a file in a voice nobody picked isn't what was asked for.
            let render = |chunk: &String| {
                let spoken = runtime.block_on(this.speak_in(&engine, chunk, voice.as_deref(), SpokenFor::File))?;
                let timer = timer.as_ref().filter(|_| !matches!(engine, VoiceEngine::System));
                Ok(time_words(spoken, chunk, timer, &runtime))
            };
            let spoken = text::split_into_sentences(&speakable)
                .iter()
                .map(render)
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

    /// Read Aloud's maker of each chunk's sound in `voice`; a change of voice is told once it speaks. Runs on a blocking thread.
    fn read_in(
        &self,
        voice: ReadingVoice,
        request_id: u64,
        timer: Option<WordTimer>,
        runtime: tokio::runtime::Handle,
        stop: Arc<Halt>,
    ) -> Synthesize {
        let this = self.clone();
        let mut has_told = false;
        Box::new(move |chunk: &str| {
            // Dropping the sentence is what stops its request, and keeps a stopped reading from changing voice.
            let spoken = runtime.block_on(async {
                tokio::select! {
                    spoken = this.speak_sentence(&voice, chunk) => spoken,
                    () = stop.wait_for_stop() => Err(Error::Cancelled),
                }
            })?;
            if voice.has_changed() && !std::mem::replace(&mut has_told, true) {
                this.inner.events.send_event(Event::SpeechVoiceChanged { request_id });
            }
            let timer = timer.as_ref().filter(|_| !voice.is_system());
            Ok(time_words(spoken, chunk, timer, &runtime))
        })
    }

    /// One sentence for a listener, as sound, in the backup voice once the chosen one fails; dropping it stops the work.
    pub async fn speak_sentence(&self, voice: &ReadingVoice, text: &str) -> Result<SpokenChunk> {
        match self.speak_now(voice, text).await {
            Err(error) if voice.change(&error) => {
                tracing::error!("a voice failed, a system voice goes on: {error}");
                // With no system voice either, why the chosen one failed is what helps.
                self.speak_now(voice, text).await.map_err(|second| {
                    tracing::error!("the system voice failed too: {second}");
                    error
                })
            }
            spoken => spoken,
        }
    }

    async fn speak_now(&self, voice: &ReadingVoice, text: &str) -> Result<SpokenChunk> {
        let (engine, voice) = voice.choose()?;
        self.speak_in(&engine, text, voice, SpokenFor::Listener).await
    }

    /// `text` spoken by `engine` in `voice`, within its time: every way Roci speaks comes through here.
    async fn speak_in(
        &self,
        engine: &VoiceEngine,
        text: &str,
        voice: Option<&str>,
        spoken_for: SpokenFor,
    ) -> Result<SpokenChunk> {
        let limit = find_time_limit(engine, text, spoken_for);
        tokio::time::timeout(limit, self.make_sound(engine, text, voice, limit))
            .await
            .map_err(|_| Error::Unavailable(format!("The voice gave no sound in {} seconds", limit.as_secs())))?
    }

    async fn make_sound(
        &self,
        engine: &VoiceEngine,
        text: &str,
        voice: Option<&str>,
        limit: Duration,
    ) -> Result<SpokenChunk> {
        let wav = match engine {
            VoiceEngine::System => {
                let (text, voice) = (text.to_string(), voice.map(str::to_string));
                // It can't be stopped from outside, so it is told when to give up.
                let render = move || render_system_chunk(&text, voice.as_deref(), limit);
                return tokio::task::spawn_blocking(render).await?;
            }
            VoiceEngine::Local(model) => self.speak_on_model(model, text, voice).await?,
            VoiceEngine::Cloud(model) => {
                let cloud = self.inner.cloud.as_ref();
                let cloud = cloud.ok_or_else(|| Error::Unavailable(NO_CLOUD_VOICES.into()))?;
                cloud.speak(model, text, voice).await?
            }
        };
        let (samples, rate) = samples_of(&wav)?;
        Ok(SpokenChunk::sentence(text, samples, rate))
    }

    /// A downloaded voice model's WAV: llama-server's speech endpoint, or llama.cpp in-process.
    async fn speak_on_model(&self, model: &'static LocalModel, text: &str, voice: Option<&str>) -> Result<Vec<u8>> {
        let paths = &self.inner.paths;
        let main = storage::get_installed_path(paths, model, model.main_file())?;
        let VoiceRunner::InProcess(local) = &self.inner.runner else {
            return llama_server::speak_on_server(paths, model.id, text, voice).await;
        };
        let projector = model
            .projector_file()
            .ok_or_else(|| Error::NotFound(format!("the model {} has no audio projector", model.id)))?;
        let projector = storage::get_installed_path(paths, model, projector)?;
        let (local, text, voice) = (local.clone(), text.to_string(), voice.map(str::to_string));
        tokio::task::spawn_blocking(move || local.speak_text(model.id, &main, &projector, &text, voice.as_deref()))
            .await?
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

/// `spoken` with its words timed by `timer`; a chunk it can't time keeps its sentence mark.
fn time_words(
    mut spoken: SpokenChunk,
    text: &str,
    timer: Option<&WordTimer>,
    runtime: &tokio::runtime::Handle,
) -> SpokenChunk {
    let Some(timer) = timer else { return spoken };
    match timer.time_words(runtime, text, &spoken.samples, spoken.rate) {
        Ok(words) => spoken.add_words(words),
        Err(error) => tracing::warn!("words not timed, the chunk keeps its sentence: {error}"),
    }
    spoken
}

#[cfg(target_os = "macos")]
fn list_system_voices(language: &str) -> Result<Vec<VoiceOption>> {
    Ok(system::list_system_voices(language))
}

#[cfg(target_os = "macos")]
fn render_system_chunk(text: &str, voice: Option<&str>, limit: Duration) -> Result<SpokenChunk> {
    system::render_system_chunk(text, voice, limit)
}

#[cfg(not(target_os = "macos"))]
fn list_system_voices(_language: &str) -> Result<Vec<VoiceOption>> {
    Err(Error::Unavailable("system voices need macOS".into()))
}

#[cfg(not(target_os = "macos"))]
fn render_system_chunk(_text: &str, _voice: Option<&str>, _limit: Duration) -> Result<SpokenChunk> {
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
        let one = |rate| build_wav(&[second(rate)]).unwrap();
        let joined = join_wavs(vec![one(24_000), one(24_000)]).unwrap();
        assert_eq!(
            measure_wav_seconds(&joined),
            Some(2.0),
            "text sent in parts is one sound"
        );
        let seconds = measure_wav_seconds(&build_wav(&[second(16_000)]).unwrap()).unwrap();
        assert!((seconds - 1.0).abs() < 0.01, "one second: {seconds}");
    }

    /// The system voice renders a sentence to sound without playing it.
    #[test]
    #[ignore = "needs the app's main run loop"]
    fn the_system_voice_renders_without_playing() {
        let spoken = render_system_chunk("The quarterly review is on Friday.", None, Duration::from_secs(10)).unwrap();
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

    /// A cloud voice whose key is refused, or, without one, that takes the request and never answers.
    struct BrokenVoice {
        refusal: Option<&'static str>,
    }

    impl CloudVoice for BrokenVoice {
        fn speak<'a>(
            &'a self,
            _model: &'a crate::models::registry::keys::ModelRef,
            _text: &'a str,
            _voice: Option<&'a str>,
        ) -> futures::future::BoxFuture<'a, Result<Vec<u8>>> {
            match self.refusal {
                Some(why) => Box::pin(async move { Err(Error::Refused(why.into())) }),
                None => Box::pin(std::future::pending()),
            }
        }

        fn list_voices(&self, _model: &crate::models::registry::keys::ModelRef) -> Vec<VoiceOption> {
            Vec::new()
        }
    }

    fn speech_with(refusal: Option<&'static str>) -> Speech {
        let paths = Arc::new(Paths {
            app_data: "/nowhere".into(),
            database: "/nowhere/db".into(),
            resources: "/nowhere/resources".into(),
            logs: "/nowhere/logs".into(),
            downloads: "/nowhere/downloads".into(),
            llama_server: None,
        });
        let voice = Arc::new(BrokenVoice { refusal });
        Speech::new(paths, Events::new(), VoiceRunner::Server, Some(voice))
    }

    // T1: a voice that never answers holds the conversation, or Read Aloud, for good.
    #[tokio::test(start_paused = true)]
    async fn a_voice_that_never_answers_is_given_up() {
        let sample = ReadingVoice::new("openai::tts-2", None, Backup::Never);
        let given_up = speech_with(None).speak_sentence(&sample, "Hello there, all.").await;
        let given_up = given_up.unwrap_err();
        assert!(
            matches!(&given_up, Error::Unavailable(why) if why.contains("31 seconds")),
            "{given_up}"
        );
    }

    // T1: a refused key is hidden behind a Mac voice, or a reading that was stopped changes voice after it.
    #[tokio::test]
    async fn read_aloud_gives_back_a_refused_key_and_stops_in_the_middle_of_a_sentence() {
        let read = async |refusal, is_stopped: bool| {
            let voice = ReadingVoice::new("openai::tts-2", None, Backup::WhenDown);
            let (speech, stop) = (speech_with(refusal), Arc::new(Halt::default()));
            let mut events = speech.inner.events.subscribe_events();
            let stopping = Arc::clone(&stop);
            let runtime = tokio::runtime::Handle::current();
            let reading = move || speech.read_in(voice, 1, None, runtime, stop)("Hello there, all.");
            let sentence = tokio::task::spawn_blocking(reading);
            if is_stopped {
                // The voice has been asked by now, and never answers.
                tokio::time::sleep(Duration::from_millis(50)).await;
                stopping.stop();
            }
            let spoken = sentence.await.unwrap();
            assert!(events.try_recv().is_err(), "no change of voice is told");
            spoken.unwrap_err()
        };
        assert!(matches!(read(Some("the key"), false).await, Error::Refused(why) if why == "the key"));
        assert!(matches!(read(None, true).await, Error::Cancelled));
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
