//! Read aloud: markdown as sentence chunks spoken by system voices, a voice model or a cloud model, one reply at a time.

pub mod duplex;
pub mod marks;
mod measure;
mod playback;
pub mod sentences;
#[cfg(target_os = "macos")]
mod system;
pub mod text;
mod voice_list;
pub mod voice_model;
mod voices;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use parking_lot::Mutex;
use tokio::sync::Notify;

use crate::events::{Event, Events};
use crate::models::catalog::{Kind, LocalModel};
use crate::models::registry::keys::ModelRef;
use crate::models::reservation::check_unreserved;
use crate::models::{LANGUAGE, LocalEngine, ModelId, llama_server, storage};
use crate::transcription::audio::{encode_wav_at, resample};
use crate::{Error, Paths, Result};

pub use marks::{SpeechMark, SpokenChunk};
pub use measure::WordTimer;
use playback::Progress;
use voice_list::KeptVoices;
pub use voice_list::{VoiceList, VoiceOption, VoiceOrigin, VoiceSource};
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
    kept_voices: KeptVoices,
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
                kept_voices: KeptVoices::default(),
                current: Mutex::new(None),
            }),
        }
    }

    /// Stops whatever is speaking and returns the new reply's halt: taken before any waiting, so no stop is missed.
    pub fn begin_reply(&self) -> Arc<Halt> {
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

    /// Speaks a reply in `voice` until `stop` (`timer` times words a voice doesn't), sending its chunk, mark and finish events.
    pub async fn speak_reply(
        &self,
        stop: Arc<Halt>,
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

    /// The voices `engine` speaks in, as known now (a model's are listed before it's downloaded). Nothing is fetched.
    pub async fn list_voices(&self, engine: &str) -> Result<VoiceList> {
        self.list_engine_voices(&VoiceEngine::find(engine)?).await
    }

    /// Asks the company behind `engine` for its voices when the kept list is over a day old; a failure leaves that list.
    pub async fn refresh_voices(&self, engine: &str) -> Result<()> {
        match VoiceEngine::find(engine)? {
            VoiceEngine::Cloud(model) => self.fetch_voices(&model.provider).await,
            VoiceEngine::System | VoiceEngine::Local(_) => Ok(()),
        }
    }

    /// Asks `provider` for its voices whatever the kept list's age: its key changed, and with it the user's own voices.
    pub async fn refetch_voices(&self, provider: &str) -> Result<()> {
        self.inner.kept_voices.mark_stale(&self.inner.paths, provider).await?;
        self.fetch_voices(provider).await
    }

    async fn fetch_voices(&self, provider: &str) -> Result<()> {
        let Inner {
            cloud,
            kept_voices,
            paths,
            ..
        } = &*self.inner;
        match cloud.as_deref().filter(|cloud| cloud.has_voice_list(provider)) {
            Some(cloud) => kept_voices.refresh(paths, cloud, provider).await,
            None => Ok(()),
        }
    }

    /// The voice `engine` speaks in, as a person names it ("Phonon", "gpt-4o-mini-tts · Coral", a macOS voice); None when unknown.
    pub async fn describe_voice(&self, engine: &str, voice: Option<&str>) -> Option<String> {
        let engine = VoiceEngine::find(engine).ok()?;
        let list = self.list_engine_voices(&engine).await.ok()?;
        // One that isn't listed goes by its id: another voice's name would be wrong.
        let spoken = voice.map(str::to_owned).or(list.default).map(|id| {
            let listed = list.voices.iter().chain(&list.dropped).find(|voice| voice.id == id);
            listed.map_or(id, |voice| voice.name.clone())
        });
        match engine.model_name() {
            None => spoken,
            // A model that is its own voice is named once.
            Some(model) => Some(match spoken.filter(|name| name != model) {
                Some(name) => format!("{model} · {name}"),
                None => model.to_string(),
            }),
        }
    }

    async fn list_engine_voices(&self, engine: &VoiceEngine) -> Result<VoiceList> {
        Ok(match engine {
            VoiceEngine::System => {
                let voices = tokio::task::spawn_blocking(|| list_system_voices(LANGUAGE)).await??;
                VoiceList::new(voices, VoiceSource::Device)
            }
            VoiceEngine::Local(model) => VoiceList::new(list_model_voices(model), VoiceSource::Device),
            VoiceEngine::Cloud(model) => self.list_cloud_voices(model).await,
        })
    }

    async fn list_cloud_voices(&self, model: &ModelRef) -> VoiceList {
        let Some(cloud) = &self.inner.cloud else {
            return VoiceList::new(Vec::new(), VoiceSource::BuiltIn);
        };
        if !cloud.has_voice_list(&model.provider) {
            return VoiceList::new(cloud.list_voices(model, Vec::new()), VoiceSource::BuiltIn);
        }
        let kept = self.inner.kept_voices.read(&self.inner.paths, &model.provider).await;
        let own = VoiceList::new(
            cloud.list_voices(model, Vec::new()),
            VoiceSource::Company { fetched_at: None },
        );
        match kept {
            Some(kept) => VoiceList {
                voices: cloud.list_voices(model, kept.offered.voices),
                dropped: kept.offered.dropped,
                source: VoiceSource::Company {
                    fetched_at: Some(kept.fetched_at),
                },
                ..own
            },
            None => own,
        }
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
        // Its own id is no voice the model knows: it speaks in the one it has.
        let voice = voice.filter(|id| *id != model.id);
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

/// The voices a downloaded model names; one that names none is its own voice, so it can be played and chosen.
fn list_model_voices(model: &LocalModel) -> Vec<VoiceOption> {
    let make_voice = |id: &str, name: &str| VoiceOption {
        id: id.to_string(),
        name: name.to_string(),
        ..VoiceOption::default()
    };
    if model.voices.is_empty() {
        return vec![make_voice(model.id, model.name)];
    }
    model
        .voices
        .iter()
        .map(|voice| make_voice(voice.id, voice.name))
        .collect()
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

    /// A cloud voice whose key is refused, or, without one, that takes the request and never answers; it lists `voices`.
    struct StubVoice {
        refusal: Option<&'static str>,
        voices: Mutex<Vec<&'static str>>,
    }

    impl CloudVoice for StubVoice {
        fn speak<'a>(
            &'a self,
            _model: &'a ModelRef,
            _text: &'a str,
            _voice: Option<&'a str>,
        ) -> futures::future::BoxFuture<'a, Result<Vec<u8>>> {
            match self.refusal {
                Some(why) => Box::pin(async move { Err(Error::Refused(why.into())) }),
                None => Box::pin(std::future::pending()),
            }
        }

        fn list_voices(&self, _model: &ModelRef, fetched: Vec<VoiceOption>) -> Vec<VoiceOption> {
            fetched
        }

        fn has_voice_list(&self, provider: &str) -> bool {
            provider == "xai"
        }

        fn fetch_voices<'a>(&'a self, _provider: &'a str) -> futures::future::BoxFuture<'a, Result<Vec<VoiceOption>>> {
            let make_voice = |id: &&str| VoiceOption {
                id: (*id).into(),
                name: id.to_uppercase(),
                ..VoiceOption::default()
            };
            let voices = self.voices.lock().iter().map(make_voice).collect();
            Box::pin(async move { Ok(voices) })
        }
    }

    fn speech_in(app_data: &std::path::Path, voice: Arc<StubVoice>) -> Speech {
        let paths = Arc::new(Paths {
            app_data: app_data.into(),
            database: "/nowhere/db".into(),
            resources: "/nowhere/resources".into(),
            logs: "/nowhere/logs".into(),
            downloads: "/nowhere/downloads".into(),
            llama_server: None,
        });
        Speech::new(paths, Events::new(), VoiceRunner::Server, Some(voice))
    }

    fn speech_with(refusal: Option<&'static str>) -> Speech {
        let voices = Mutex::default();
        speech_in("/nowhere".as_ref(), Arc::new(StubVoice { refusal, voices }))
    }

    // T1: a list that failed to load empties the kept one, or a chosen voice that is gone is quietly dropped or swapped.
    #[tokio::test]
    async fn a_companys_voices_are_kept_until_it_lists_others() {
        let folder = tempfile::tempdir().unwrap();
        let voice = Arc::new(StubVoice {
            refusal: None,
            voices: Mutex::new(vec!["eve", "leo"]),
        });
        let speech = speech_in(folder.path(), Arc::clone(&voice));
        let list = async || {
            let mut list = speech.list_voices("xai::tts-1").await.unwrap();
            list.mark_chosen(Some("leo"));
            let ids: Vec<String> = list.voices.into_iter().map(|voice| voice.id).collect();
            (ids, list.gone, list.source)
        };
        let unasked = VoiceSource::Company { fetched_at: None };
        assert_eq!(
            list().await,
            (vec![], None, unasked),
            "not asked yet, so nothing is gone"
        );
        speech.refresh_voices("xai::tts-1").await.unwrap();
        let kept = list().await;
        assert_eq!((kept.0.len(), &kept.1), (2, &None));

        *voice.voices.lock() = vec!["eve"];
        speech.refresh_voices("xai::tts-1").await.unwrap();
        assert_eq!(list().await, kept, "it isn't a day old");

        *voice.voices.lock() = vec![];
        assert!(speech.refetch_voices("xai").await.is_err());
        assert_eq!(list().await, kept, "with its date");

        *voice.voices.lock() = vec!["eve"];
        speech.refresh_voices("xai::tts-1").await.unwrap();
        let (ids, gone, _) = list().await;
        assert_eq!(
            (ids, gone.map(|voice| voice.name)),
            (vec!["eve".to_string()], Some("LEO".to_string())),
            "the new key's list is still asked for"
        );
        let named = async |voice| speech.describe_voice("xai::tts-1", Some(voice)).await.unwrap();
        assert!(named("leo").await.ends_with("LEO"), "by its name while it was offered");
        assert!(named("kim").await.ends_with("kim"), "not another voice's name");
    }

    // T1: a list a day old, or one that can't be read, is never asked for again.
    #[tokio::test]
    async fn an_old_or_unreadable_list_is_asked_for_again() {
        for kept in [
            serde_json::json!({ "fetchedAt": 0, "data": [] }),
            serde_json::json!({ "fetchedAt": crate::now_ms(), "data": "not a list" }),
        ] {
            let folder = tempfile::tempdir().unwrap();
            std::fs::create_dir(folder.path().join("cache")).unwrap();
            std::fs::write(folder.path().join("cache/voices-xai.json"), kept.to_string()).unwrap();
            let voices = Mutex::new(vec!["eve"]);
            let speech = speech_in(folder.path(), Arc::new(StubVoice { refusal: None, voices }));
            speech.refresh_voices("xai::tts-1").await.unwrap();
            assert_eq!(
                speech.list_voices("xai::tts-1").await.unwrap().voices.len(),
                1,
                "{kept}"
            );
        }
    }

    // T1: a stop pressed just after Play is lost, and the voice speaks on.
    #[tokio::test]
    async fn a_stop_before_the_words_are_ready_still_stops() {
        let speech = speech_with(None);
        let stop = speech.begin_reply();
        speech.stop_speech();
        let voice = ReadingVoice::new("openai::tts-2", None, Backup::Never);
        let read = speech.speak_reply(stop, 1, "Hello there, all.", voice, None);
        let ended = tokio::time::timeout(Duration::from_secs(5), read).await;
        assert!(matches!(ended, Ok(Ok(()))), "{ended:?}");
    }

    // T1: a voice typed for a company without a list is called gone, so the user is told to choose another.
    #[tokio::test]
    async fn a_typed_voice_is_listed_as_typed() {
        let mut list = speech_with(None).list_voices("openai::tts-2").await.unwrap();
        list.mark_chosen(Some("nova-2"));
        assert_eq!((list.voices[0].origin, list.gone), (VoiceOrigin::Typed, None));
    }

    // T1: a downloaded voice model lists no voice, so it disappears from the Voice page and can't be chosen.
    #[tokio::test]
    async fn every_voice_model_has_a_voice_to_choose() {
        let speech = speech_with(None);
        let models: Vec<_> = crate::models::catalog::MODELS
            .iter()
            .filter(|m| m.kind == Kind::Voice)
            .collect();
        assert!(!models.is_empty());
        for model in models {
            let mut list = speech.list_voices(model.id).await.unwrap();
            list.mark_chosen(None);
            assert!(!list.voices.is_empty() && list.gone.is_none(), "{}", model.id);
            if model.voices.is_empty() {
                let chosen = list.default.as_deref();
                assert_eq!(
                    speech.describe_voice(model.id, chosen).await.as_deref(),
                    Some(model.name)
                );
            }
        }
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
