//! One dictation at a time, start to end: the microphone, the voice bands, the capture and the kept row.

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use futures::future::BoxFuture;
use parking_lot::Mutex;
use serde::Serialize;
use tokio::sync::{Notify, watch};
use tokio::task::JoinHandle;

use super::LiveText;
use super::adapters::{SpeechEngines, SpeechJob, prepare_speech_job, read_speech_choice};
use super::audio::SAMPLE_RATE;
use super::bands::{BandMeter, SILENCE_DB, WINDOW_SAMPLES};
use super::capture::{DictationCapture, OnLost, OnText, TranscribeClip, make_clip_transcriber, open_capture};
use super::dictations::{DictationId, DictationRow, create_dictation};
use super::mic_session::MicSession;
use super::streaming::{LiveStream, open_live_stream, runs_live};
use crate::events::Event;
#[cfg(target_os = "ios")]
use crate::recording::audio_session;
#[cfg(target_os = "ios")]
use crate::recording::microphone::note_audio_service_restarted;
use crate::recording::microphone::{AudioInput, AudioInputEvent, Opened, open_meeting_input};
use crate::recording::permissions::{PermissionKind, PermissionState};
use crate::recording::{Mic, MicHold, MicHolder, POLL_INTERVAL, To16k, shared_mic};
use crate::store::Store;
use crate::{Error, Result, now_ms};

/// Band readings sent per second while a dictation records.
const BANDS_PER_SECOND: u64 = 60;
const BANDS_INTERVAL: Duration = Duration::from_nanos(1_000_000_000 / BANDS_PER_SECOND);

/// Audio kept after Stop, so a word still being said as Stop is pressed isn't cut.
const POST_STOP_TAIL: Duration = Duration::from_millis(200);
const MAX_STOP_TAIL: Duration = Duration::from_millis(600);
/// The voice is still going while the loudest band stands this far above the quietest moment heard, dB.
const SPEECH_ABOVE_FLOOR_DB: f32 = 12.0;

/// The microphone is live at its first audio above near-digital silence.
const FIRST_AUDIO_DBFS: f32 = -70.0;
const FIRST_AUDIO_CAP: Duration = Duration::from_millis(2_500);

/// How long another device has to take a dictation before this one writes it.
const OUTSIDE_LIMIT: Duration = Duration::from_secs(2);

/// Where a dictation is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DictationState {
    /// The model is loading and the microphone opening.
    Starting,
    /// The microphone is delivering audio.
    Recording,
    /// The microphone is closed and the words are being finished.
    Transcribing,
}

/// What Stop does with the words: puts them in the box, or sends them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DictationIntent {
    Box,
    Send,
}

/// How a dictation ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DictationEnding {
    /// Words came back, for the box.
    Box,
    /// Words came back, to send.
    Send,
    /// Nothing was said.
    Empty,
    /// The model didn't load, the microphone never delivered, or transcription failed.
    Failed,
    /// Cancelled, or stopped before the microphone delivered.
    Cancelled,
}

/// Why a dictation ended `Failed`: every `Failed` ending carries one, and no other ending does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DictationFailure {
    /// The microphone didn't open, or stopped before it delivered.
    MicUnavailable,
    /// The speech model didn't load.
    ModelUnavailable,
    /// The words couldn't be made from what was heard.
    TranscriptionFailed,
}

/// How a dictation ends: an ending other than `Failed`, or why it failed.
type Outcome = std::result::Result<DictationEnding, DictationFailure>;

/// How Dictate went: started, or the microphone permission is missing (not asked yet, or refused).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum DictationStart {
    Started {
        id: String,
    },
    MissingPermission {
        kind: PermissionKind,
        state: PermissionState,
    },
}

impl From<DictationIntent> for DictationEnding {
    fn from(intent: DictationIntent) -> Self {
        match intent {
            DictationIntent::Box => Self::Box,
            DictationIntent::Send => Self::Send,
        }
    }
}

/// A dictation's voice bands (low, middle, high), dBFS: the newest reading only, about 60 a second while it records.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DictationLevels {
    pub id: String,
    pub low: f32,
    pub middle: f32,
    pub high: f32,
}

/// The dictation running now and where it is, since `changed_at` (Unix ms): repairs a stream that lagged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DictationSnapshot {
    pub id: String,
    pub state: DictationState,
    pub changed_at: i64,
}

/// Where a dictation's audio comes from: 16 kHz mono slices, read on the dictation's own thread.
pub(crate) trait SliceSource {
    /// The next slice, or None when none came within `wait`; an error means the source stopped.
    fn next_slice(&mut self, wait: Duration) -> Result<Option<Vec<f32>>>;
}

/// Opens the source on the dictation's thread (a microphone stream stays on the thread that opened it).
pub(crate) type OpenSource = Box<dyn FnOnce() -> Result<Box<dyn SliceSource>> + Send>;

/// What a dictation runs on once its model is ready.
struct Prepared {
    capture: DictationCapture,
    open: OpenSource,
    writer: Writer,
}

/// The key of the model that writes a dictation, kept with its row.
#[derive(Clone, Default)]
struct Writer(Arc<Mutex<Option<String>>>);

impl Writer {
    fn set(&self, model: &str) {
        *self.0.lock() = Some(model.to_string());
    }

    fn take(&self) -> Option<String> {
        self.0.lock().take()
    }
}

/// This device's own model, behind one that another device runs.
struct OwnModel {
    key: String,
    transcribe: TranscribeClip,
    /// Opens its stream; None when it doesn't stream.
    live: Option<BoxFuture<'static, Result<Arc<dyn LiveStream>>>>,
}

impl OwnModel {
    fn new(key: String, job: SpeechJob, store: &Store, id: &DictationId) -> Self {
        let transcribe = make_clip_transcriber(&job, store, &id.0);
        let store = store.clone();
        let live: Option<BoxFuture<'static, _>> = runs_live(&job, 1)
            .then(|| Box::pin(async move { open_live_stream(&job, &store, None).await }) as BoxFuture<'static, _>);
        Self { key, transcribe, live }
    }
}

/// A stream that another device writes, and its model's key.
pub struct OutsideStream {
    pub live: Arc<dyn LiveStream>,
    pub model: String,
}

/// Asks the other device; an error, or no answer in `OUTSIDE_LIMIT`, and this one writes.
pub type OpenOutside = BoxFuture<'static, Result<OutsideStream>>;

/// Readies a dictation's model and its capture, whose queued audio is dropped once the flag it's given is set.
type Load = Box<dyn FnOnce(Arc<AtomicBool>) -> BoxFuture<'static, Result<Prepared>> + Send>;

/// The microphone, resampled to 16 kHz.
struct MicrophoneSlices {
    input: AudioInput,
    resample: To16k,
    /// Last, so the session is let go once the microphone has closed.
    #[cfg(target_os = "ios")]
    _audio: AudioSessionHold,
}

/// iPhone and iPad: the app's audio session, set up for recording until this is dropped.
#[cfg(target_os = "ios")]
pub(crate) struct AudioSessionHold;

/// How many microphones hold the audio session: one may close just after the next has opened.
#[cfg(target_os = "ios")]
static AUDIO_HOLDS: Mutex<usize> = parking_lot::const_mutex(0);

#[cfg(target_os = "ios")]
impl AudioSessionHold {
    pub(crate) fn take() -> Result<Self> {
        let mut holds = AUDIO_HOLDS.lock();
        audio_session::activate_session(audio_session::Use::Record)?;
        *holds += 1;
        Ok(Self)
    }
}

#[cfg(target_os = "ios")]
impl Drop for AudioSessionHold {
    fn drop(&mut self) {
        let mut holds = AUDIO_HOLDS.lock();
        *holds -= 1;
        if *holds == 0 {
            audio_session::deactivate_session(audio_session::Use::Record);
        }
    }
}

impl MicrophoneSlices {
    fn open() -> Result<Box<dyn SliceSource>> {
        #[cfg(target_os = "ios")]
        let audio = AudioSessionHold::take()?;
        let Opened::Input(input) = open_meeting_input(None)? else {
            return Err(Error::Internal("the microphone did not open".into()));
        };
        let resample = To16k::new(input.sample_rate)?;
        Ok(Box::new(Self {
            input: *input,
            resample,
            #[cfg(target_os = "ios")]
            _audio: audio,
        }))
    }
}

impl SliceSource for MicrophoneSlices {
    fn next_slice(&mut self, wait: Duration) -> Result<Option<Vec<f32>>> {
        match self.input.recv_timeout(wait) {
            AudioInputEvent::Chunk { samples } => Ok(Some(self.resample.push(&samples))),
            AudioInputEvent::Timeout => Ok(None),
            AudioInputEvent::StreamFailed(error) => Err(Error::Internal(error)),
        }
    }
}

/// The dictation running now.
struct Current {
    id: DictationId,
    state: DictationState,
    changed_at: i64,
    /// The microphone, until the audio stops.
    hold: Option<MicHold>,
    signals: Arc<Signals>,
    /// What Stop asked for, once it was pressed.
    intent: Option<DictationIntent>,
}

/// What the audio thread heard, handed back with the capture when it ends.
struct Pumped {
    capture: DictationCapture,
    heard_samples: usize,
    /// The source stopped by itself.
    failure: Option<Error>,
}

/// What follows once the audio has stopped.
enum AfterAudio {
    /// The dictation is no longer current (cancelled while it stopped).
    Gone,
    End(Outcome),
    Transcribe(DictationIntent),
}

/// Dictation: one at a time. Cheap to clone; every clone is the same session.
#[derive(Clone)]
pub struct DictationSession {
    inner: Arc<Inner>,
}

struct Inner {
    store: Store,
    mic: Arc<Mic>,
    mic_session: MicSession,
    current: Mutex<Option<Current>>,
    levels: watch::Sender<Option<DictationLevels>>,
}

impl DictationSession {
    pub fn new(store: Store) -> Self {
        Self::with_mic(store, shared_mic())
    }

    fn with_mic(store: Store, mic: Arc<Mic>) -> Self {
        Self {
            inner: Arc::new(Inner {
                store,
                mic,
                mic_session: MicSession::default(),
                current: Mutex::new(None),
                levels: watch::Sender::new(None),
            }),
        }
    }

    /// Keeps the microphone open for `minutes`, for dictations to start at once; its caller has checked the permission.
    pub async fn start_mic_session(&self, minutes: u32) -> Result<()> {
        // Held only while it opens: a dictation with a microphone of its own is never cut into.
        let _hold = match self.inner.mic_session.extend() {
            true => None,
            false => Some(self.inner.mic.claim(MicHolder::Dictation)?),
        };
        let open = Box::new(MicrophoneSlices::open);
        self.inner.mic_session.start(minutes, open).await
    }

    /// iPhone and iPad: a call or Siri ends the microphone session, and a dictation keeps what it heard; call once at setup.
    #[cfg(target_os = "ios")]
    pub fn watch_audio_session(&self) {
        use audio_session::SessionEvent;
        let mic_session = self.inner.mic_session.clone();
        audio_session::observe_session(move |event| match event {
            SessionEvent::InterruptionBegan => mic_session.close(),
            SessionEvent::MediaServicesReset => note_audio_service_restarted(),
            SessionEvent::InterruptionEnded { .. } | SessionEvent::RouteChanged => {}
        });
    }

    /// Loads the chosen speech model ahead of the next dictation.
    pub async fn warm_chosen_model(&self, engines: &SpeechEngines) -> Result<()> {
        self.prepare_chosen_job(engines).await?.await?.warm_model().await
    }

    /// The chosen speech model's job, to be readied when it is awaited; refused now when none is chosen or it isn't downloaded.
    async fn prepare_chosen_job(
        &self,
        engines: &SpeechEngines,
    ) -> Result<impl Future<Output = Result<SpeechJob>> + Send + use<>> {
        let (selection, saved) = read_speech_choice(&self.inner.store).await?;
        let (engines, paths) = (engines.clone(), self.inner.store.paths().clone());
        Ok(async move {
            let (spoken, script) = (&saved.spoken_languages, saved.read_speech_script());
            prepare_speech_job(&engines, &paths, &selection, spoken, script).await
        })
    }

    /// The microphone kept open between dictations.
    pub fn mic_session(&self) -> &MicSession {
        &self.inner.mic_session
    }

    /// Starts a dictation with the chosen speech model; its caller has checked the microphone permission.
    pub async fn start_chosen_dictation(&self, engines: &SpeechEngines) -> Result<DictationId> {
        self.start_dictation(self.prepare_chosen_job(engines).await?, None)
    }

    /// The same, written by another device while it can; the chosen model is ready to take over, so no word is lost.
    pub async fn start_outside_dictation(&self, engines: &SpeechEngines, outside: OpenOutside) -> Result<DictationId> {
        self.start_dictation(self.prepare_chosen_job(engines).await?, Some(outside))
    }

    /// Starts a dictation with the speech model `load` readies; its caller has checked the microphone permission.
    pub fn start_dictation(
        &self,
        load: impl Future<Output = Result<SpeechJob>> + Send + 'static,
        outside: Option<OpenOutside>,
    ) -> Result<DictationId> {
        if self.inner.current.lock().is_some() {
            return Err(Error::MicBusy(MicHolder::Dictation));
        }
        let hold = self.inner.mic.claim(MicHolder::Dictation)?;
        let id = DictationId::new_random();
        let load: Load = {
            let (this, id) = (self.clone(), id.clone());
            let mic_session = self.inner.mic_session.clone();
            mic_session.extend();
            Box::new(move |cancelled| {
                Box::pin(async move {
                    let job = load.await?;
                    let writer = Writer::default();
                    let key = job.make_key();
                    writer.set(&key);
                    let capture = match outside {
                        Some(outside) => {
                            let own = OwnModel::new(key, job, &this.inner.store, &id);
                            this.open_outside_capture(&id, own, outside, writer.clone(), cancelled)
                        }
                        None => this.open_own_capture(&id, job, cancelled),
                    };
                    Ok(Prepared {
                        capture,
                        open: Box::new(move || mic_session.listen().map_or_else(MicrophoneSlices::open, Ok)),
                        writer,
                    })
                })
            })
        };
        self.spawn_dictation(id.clone(), hold, load);
        Ok(id)
    }

    /// Ends dictation `id`'s recording: its words are finished and kept, then go out as `DictationEnded` with `intent`.
    pub fn stop_dictation(&self, id: &DictationId, intent: DictationIntent) {
        let mut current = self.inner.current.lock();
        let Some(running) = current
            .as_mut()
            .filter(|running| &running.id == id && running.state != DictationState::Transcribing)
        else {
            return;
        };
        running.intent.get_or_insert(intent);
        running.signals.finish.store(true, Ordering::SeqCst);
        running.signals.told.notify_one();
    }

    /// Ends dictation `id` at once, whatever it is doing: queued audio is dropped, nothing is kept.
    pub fn cancel_dictation(&self, id: &DictationId) {
        let mut current = self.inner.current.lock();
        let Some(running) = current.as_ref().filter(|running| &running.id == id) else {
            return;
        };
        running.signals.cancel.store(true, Ordering::SeqCst);
        running.signals.told.notify_one();
        // Transcribing, its microphone is already closed: it ends now, and its driver drops the late result.
        if running.state == DictationState::Transcribing {
            drop(current.take());
            self.send_ended(id, Ok(DictationEnding::Cancelled), String::new());
        }
    }

    /// The dictation running now, if any.
    pub fn get_current_dictation_id(&self) -> Option<DictationId> {
        self.inner.current.lock().as_ref().map(|running| running.id.clone())
    }

    /// The dictation running now and where it is.
    pub fn get_dictation_state(&self) -> Option<DictationSnapshot> {
        self.inner.current.lock().as_ref().map(|running| DictationSnapshot {
            id: running.id.to_string(),
            state: running.state,
            changed_at: running.changed_at,
        })
    }

    /// The newest band levels from now on; a reader that falls behind sees only the latest.
    pub fn subscribe_dictation_levels(&self) -> watch::Receiver<Option<DictationLevels>> {
        self.inner.levels.subscribe()
    }

    /// The capture with this device's own model.
    fn open_own_capture(&self, id: &DictationId, job: SpeechJob, cancelled: Arc<AtomicBool>) -> DictationCapture {
        let (on_text, on_lost) = (self.tell_text(id), self.tell_lost(id));
        open_capture(job, self.inner.store.clone(), &id.0, on_text, on_lost, cancelled)
    }

    /// The capture another device writes; this one's model does when it can't, from the first word said.
    fn open_outside_capture(
        &self,
        id: &DictationId,
        own: OwnModel,
        outside: OpenOutside,
        writer: Writer,
        cancelled: Arc<AtomicBool>,
    ) -> DictationCapture {
        let transcribe: TranscribeClip = {
            let (own_model, writer) = (own.key, writer.clone());
            Arc::new(move |clip| {
                writer.set(&own_model);
                (own.transcribe)(clip)
            })
        };
        let is_theirs = Arc::new(AtomicBool::new(false));
        let on_lost: OnLost = {
            let (this, dictation, is_theirs) = (self.clone(), id.clone(), is_theirs.clone());
            let tell_lost = self.tell_lost(id);
            Arc::new(move || {
                if is_theirs.load(Ordering::Relaxed) {
                    this.tell_taken_over(&dictation, true);
                }
                tell_lost();
            })
        };
        let (this, dictation, is_cancelled) = (self.clone(), id.clone(), cancelled.clone());
        let open = async move {
            let refusal = match tokio::time::timeout(OUTSIDE_LIMIT, outside).await {
                Ok(Ok(OutsideStream { live, model })) => {
                    writer.set(&model);
                    is_theirs.store(true, Ordering::Relaxed);
                    return Ok(live);
                }
                Ok(Err(error)) => error,
                Err(_) => Error::Unavailable("the other device didn't answer in time".into()),
            };
            // Nothing is left to write: this device's model isn't loaded for it.
            if is_cancelled.load(Ordering::SeqCst) {
                return Err(refusal);
            }
            tracing::info!(%refusal, "this device writes the dictation");
            this.tell_taken_over(&dictation, false);
            match own.live {
                Some(live) => live.await,
                None => Err(refusal),
            }
        };
        self.stream_capture(id, open, transcribe, on_lost, cancelled)
    }

    /// A capture streaming through `open`, its text sent as this dictation's events.
    fn stream_capture<F>(
        &self,
        id: &DictationId,
        open: F,
        transcribe: TranscribeClip,
        on_lost: OnLost,
        cancelled: Arc<AtomicBool>,
    ) -> DictationCapture
    where
        F: Future<Output = Result<Arc<dyn LiveStream>>> + Send + 'static,
    {
        DictationCapture::stream(open, self.tell_text(id), transcribe, on_lost, cancelled)
    }

    /// Sends a capture's text as dictation `id`'s events.
    fn tell_text(&self, id: &DictationId) -> OnText {
        let (this, id) = (self.clone(), id.clone());
        Arc::new(move |text: LiveText| {
            this.send_if_current(
                &id,
                Event::DictationTextChanged {
                    id: id.to_string(),
                    committed: text.committed,
                    tentative: text.tentative,
                },
            )
        })
    }

    /// Says that this device writes dictation `id`, which another was asked to.
    fn tell_taken_over(&self, id: &DictationId, is_midway: bool) {
        let event = Event::DictationTakenOver {
            id: id.to_string(),
            is_midway,
        };
        self.send_if_current(id, event);
    }

    /// Says that dictation `id`'s live text was lost.
    fn tell_lost(&self, id: &DictationId) -> OnLost {
        let (this, id) = (self.clone(), id.clone());
        Arc::new(move || this.send_if_current(&id, Event::DictationLiveLost { id: id.to_string() }))
    }

    /// Makes `id` the current dictation, `Starting`, and runs it: its model loads in its driver.
    fn spawn_dictation(&self, id: DictationId, hold: MicHold, load: Load) -> JoinHandle<()> {
        let signals = Arc::new(Signals::default());
        {
            let mut current = self.inner.current.lock();
            let running = current.insert(Current {
                id: id.clone(),
                state: DictationState::Starting,
                changed_at: now_ms(),
                hold: Some(hold),
                signals: Arc::clone(&signals),
                intent: None,
            });
            self.send_state(running);
        }
        let loading = load(Arc::clone(&signals.cancel));
        tokio::spawn(self.clone().drive_dictation(id, loading, signals))
    }

    /// Loads the model (Stop or Cancel meanwhile cancels it), runs the audio until it stops, then ends the dictation.
    async fn drive_dictation(
        self,
        id: DictationId,
        loading: BoxFuture<'static, Result<Prepared>>,
        signals: Arc<Signals>,
    ) {
        let _ends = EndsWithDriver {
            session: self.clone(),
            id: id.clone(),
        };
        let prepared = tokio::select! {
            biased;
            () = signals.told.notified() => return self.end_if_current(&id, Ok(DictationEnding::Cancelled)),
            prepared = loading => prepared,
        };
        let Prepared { capture, open, writer } = match prepared {
            Ok(prepared) => prepared,
            Err(error) => {
                tracing::warn!(%error, "the dictation's speech model didn't load");
                return self.end_if_current(&id, Err(DictationFailure::ModelUnavailable));
            }
        };
        let pumped = {
            let (this, id) = (self.clone(), id.clone());
            tokio::task::spawn_blocking(move || this.pump_audio(&id, capture, open, &signals)).await
        };
        self.end_dictation(id, pumped, writer).await;
    }

    /// Feeds the capture until it's cancelled, its tail after Stop is in, or the source stops.
    fn pump_audio(&self, id: &DictationId, capture: DictationCapture, open: OpenSource, signals: &Signals) -> Pumped {
        let mut pumped = Pumped {
            capture,
            heard_samples: 0,
            failure: None,
        };
        if signals.is_told() {
            return pumped;
        }
        let mut source = match open() {
            Ok(source) => source,
            Err(error) => {
                pumped.failure = Some(error);
                return pumped;
            }
        };
        let mut meter = BandMeter::new();
        let mut window = Vec::with_capacity(WINDOW_SAMPLES * 2);
        let mut levels_sent = Instant::now();
        let mut tail = StopTail::default();
        let opened = Instant::now();
        let mut live = false;
        loop {
            if signals.finish.load(Ordering::SeqCst) && tail.is_done(Instant::now()) {
                break;
            }
            let slice = source.next_slice(POLL_INTERVAL);
            if signals.cancel.load(Ordering::SeqCst) {
                break;
            }
            let slice = match slice {
                Ok(Some(slice)) if !slice.is_empty() => slice,
                Ok(_) => continue,
                Err(error) => {
                    pumped.failure = Some(error);
                    break;
                }
            };
            if !live && is_first_audio(level_dbfs(&slice), opened.elapsed()) {
                live = true;
                self.move_if_current(id, DictationState::Recording);
            }
            pumped.heard_samples += slice.len();
            pumped.capture.feed_audio(&slice);
            window.extend_from_slice(&slice);
            window.drain(..window.len().saturating_sub(WINDOW_SAMPLES));
            if levels_sent.elapsed() >= BANDS_INTERVAL {
                levels_sent = Instant::now();
                let bands = meter.measure_bands(&window);
                tail.hear(bands);
                self.send_levels(id, bands);
            }
        }
        pumped
    }

    async fn end_dictation(
        self,
        id: DictationId,
        pumped: std::result::Result<Pumped, tokio::task::JoinError>,
        writer: Writer,
    ) {
        let Pumped {
            capture,
            heard_samples,
            failure,
        } = match pumped {
            Ok(pumped) => pumped,
            Err(error) => {
                tracing::error!(%error, "dictation audio thread failed");
                return self.end_if_current(&id, Err(DictationFailure::MicUnavailable));
            }
        };
        if let Some(error) = &failure {
            tracing::warn!(%error, "dictation audio stopped");
        }
        let intent = match self.stop_audio(&id, heard_samples > 0, failure.is_some()) {
            AfterAudio::Gone => return capture.cancel().await,
            AfterAudio::End(outcome) => {
                capture.cancel().await;
                return self.end_if_current(&id, outcome);
            }
            AfterAudio::Transcribe(intent) => intent,
        };
        let finished = capture.finish().await;
        // A cancel while it was transcribing has ended it: its words are dropped.
        let Some(current) = self.inner.current.lock().take_if(|current| current.id == id) else {
            return;
        };
        drop(current);
        let (outcome, text) = match finished {
            Ok(text) if text.trim().is_empty() => (Ok(DictationEnding::Empty), String::new()),
            Ok(text) => {
                self.keep_dictation(&id, &text, heard_samples, writer.take()).await;
                (Ok(intent.into()), text)
            }
            Err(error) => {
                tracing::error!(%error, "dictation transcription failed");
                (Err(DictationFailure::TranscriptionFailed), String::new())
            }
        };
        self.send_ended(&id, outcome, text);
    }

    /// The audio has stopped: the microphone is let go now, before the words are finished.
    fn stop_audio(&self, id: &DictationId, heard: bool, failed: bool) -> AfterAudio {
        let mut current = self.inner.current.lock();
        let Some(running) = current.as_mut().filter(|running| &running.id == id) else {
            return AfterAudio::Gone;
        };
        running.hold = None;
        if running.signals.cancel.load(Ordering::SeqCst) {
            return AfterAudio::End(Ok(DictationEnding::Cancelled));
        }
        if !heard {
            let outcome = if failed {
                Err(DictationFailure::MicUnavailable)
            } else {
                Ok(DictationEnding::Cancelled)
            };
            return AfterAudio::End(outcome);
        }
        running.state = DictationState::Transcribing;
        running.changed_at = now_ms();
        self.send_state(running);
        // The microphone stopped by itself: what was said is kept, for the box.
        AfterAudio::Transcribe(running.intent.unwrap_or(DictationIntent::Box))
    }

    /// Ends `id` with `outcome` while it is current: its microphone is let go first, then `DictationEnded` goes out.
    fn end_if_current(&self, id: &DictationId, outcome: Outcome) {
        let mut current = self.inner.current.lock();
        if let Some(ended) = current.take_if(|running| &running.id == id) {
            drop(ended);
            self.send_ended(id, outcome, String::new());
        }
    }

    /// Keeps the dictation for the Dictations list and tells search (`DictationSaved`); a failure is only logged.
    async fn keep_dictation(&self, id: &DictationId, text: &str, heard_samples: usize, model: Option<String>) {
        let row = DictationRow {
            id: id.clone(),
            text: text.to_string(),
            created_at: now_ms(),
            duration_ms: i64::try_from(heard_samples * 1000 / SAMPLE_RATE as usize).ok(),
            model,
        };
        match self
            .inner
            .store
            .write_blocking(move |conn| create_dictation(conn, &row))
            .await
        {
            Ok(_) => self
                .inner
                .store
                .events()
                .send_event(Event::DictationSaved { id: id.to_string() }),
            Err(error) => tracing::error!(%error, "the dictation wasn't kept"),
        }
    }

    /// Moves `id` to `state` while it is current.
    fn move_if_current(&self, id: &DictationId, state: DictationState) {
        let mut current = self.inner.current.lock();
        if let Some(running) = current.as_mut().filter(|running| &running.id == id) {
            running.state = state;
            running.changed_at = now_ms();
            self.send_state(running);
        }
    }

    /// Sends where `running` is; called under the lock, so nothing of a dictation follows its end.
    fn send_state(&self, running: &Current) {
        self.inner.store.events().send_event(Event::DictationStateChanged {
            id: running.id.to_string(),
            state: running.state,
            changed_at: running.changed_at,
        });
    }

    /// Sends `event` while `id` is current, under the lock, so nothing of a dictation follows its end.
    fn send_if_current(&self, id: &DictationId, event: Event) {
        let current = self.inner.current.lock();
        if current.as_ref().is_some_and(|current| &current.id == id) {
            self.inner.store.events().send_event(event);
        }
    }

    /// Replaces the newest levels with `bands` (low, middle, high).
    fn send_levels(&self, id: &DictationId, [low, middle, high]: [f32; 3]) {
        self.inner.levels.send_replace(Some(DictationLevels {
            id: id.to_string(),
            low,
            middle,
            high,
        }));
    }

    /// Sends how `id` ended; a failure goes out as `Failed` with its reason.
    fn send_ended(&self, id: &DictationId, outcome: Outcome, text: String) {
        let (ending, failure) = match outcome {
            Ok(ending) => (ending, None),
            Err(failure) => (DictationEnding::Failed, Some(failure)),
        };
        self.inner.store.events().send_event(Event::DictationEnded {
            id: id.to_string(),
            ending,
            failure,
            text,
        });
    }
}

/// Ends its dictation `Failed` when the driver goes without ending it, so nothing stays stuck holding the microphone.
struct EndsWithDriver {
    session: DictationSession,
    id: DictationId,
}

impl Drop for EndsWithDriver {
    fn drop(&mut self) {
        self.session
            .end_if_current(&self.id, Err(DictationFailure::TranscriptionFailed));
    }
}

/// Whether audio at `level` dBFS, `waited` after the microphone opened, means it's live (`FIRST_AUDIO_DBFS`).
fn is_first_audio(level: f32, waited: Duration) -> bool {
    level >= FIRST_AUDIO_DBFS || waited >= FIRST_AUDIO_CAP
}

/// `samples`' RMS level, dBFS (silence reads as minus infinity).
fn level_dbfs(samples: &[f32]) -> f32 {
    let mean_square = samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32;
    10.0 * mean_square.log10()
}

/// What Stop and Cancel tell a dictation: finish or cancel; `told` wakes its driver while the model loads.
#[derive(Default)]
struct Signals {
    finish: AtomicBool,
    cancel: Arc<AtomicBool>,
    told: Notify,
}

impl Signals {
    fn is_told(&self) -> bool {
        self.finish.load(Ordering::SeqCst) || self.cancel.load(Ordering::SeqCst)
    }
}

/// The tail after Stop: how loud the voice is against the quietest moment heard, and when the tail began.
struct StopTail {
    floor: f32,
    speaking: bool,
    since: Option<Instant>,
}

impl Default for StopTail {
    fn default() -> Self {
        StopTail {
            floor: f32::INFINITY,
            speaking: false,
            since: None,
        }
    }
}

impl StopTail {
    /// One reading: the room's floor is the quietest loudest-band above digital silence; the voice goes well above it.
    fn hear(&mut self, bands: [f32; 3]) {
        let loudest = bands.into_iter().fold(f32::NEG_INFINITY, f32::max);
        if loudest > SILENCE_DB {
            self.floor = self.floor.min(loudest);
        }
        self.speaking = loudest >= self.floor + SPEECH_ABOVE_FLOOR_DB;
    }

    /// Whether the tail is in, counting from the first ask.
    fn is_done(&mut self, now: Instant) -> bool {
        let since = *self.since.get_or_insert(now);
        is_tail_done(now.saturating_duration_since(since), self.speaking)
    }
}

/// The tail is in once `POST_STOP_TAIL` has passed and the voice has paused, or at `MAX_STOP_TAIL` regardless.
fn is_tail_done(elapsed: Duration, speaking: bool) -> bool {
    elapsed >= MAX_STOP_TAIL || (elapsed >= POST_STOP_TAIL && !speaking)
}

#[cfg(test)]
mod tests {
    use tokio::sync::{broadcast, oneshot};

    use super::*;
    use crate::search::testing::open_test_store;
    use crate::transcription::dictations::list_dictations;
    use crate::transcription::streaming::tests::FakeStream;

    /// The gap between a test microphone's slices: longer than a level reading's interval, so each slice is measured.
    const SLICE_GAP: Duration = Duration::from_millis(20);
    /// Level readings written before their reader looks.
    const UNREAD_LEVELS: usize = 100;

    /// A microphone that hears `0` slices of a tenth of a second, then silence that never ends.
    struct Slices(usize);

    impl SliceSource for Slices {
        fn next_slice(&mut self, wait: Duration) -> Result<Option<Vec<f32>>> {
            if self.0 == 0 {
                std::thread::sleep(wait);
                return Ok(None);
            }
            self.0 -= 1;
            std::thread::sleep(SLICE_GAP);
            Ok(Some(vec![0.1; SAMPLE_RATE as usize / 10]))
        }
    }

    /// A microphone whose stream crashes.
    struct Crashes;

    impl SliceSource for Crashes {
        fn next_slice(&mut self, _wait: Duration) -> Result<Option<Vec<f32>>> {
            panic!("the audio stream crashed")
        }
    }

    fn hears(slices: usize) -> OpenSource {
        Box::new(move || Ok(Box::new(Slices(slices)) as Box<dyn SliceSource>))
    }

    fn says(text: &'static str) -> TranscribeClip {
        Arc::new(move |_clip| Box::pin(async move { Ok(text.to_string()) }))
    }

    /// A session on a microphone of its own, so tests run side by side.
    fn open_session(store: &Store) -> (DictationSession, Arc<Mic>) {
        let mic = Arc::new(Mic::default());
        (DictationSession::with_mic(store.clone(), Arc::clone(&mic)), mic)
    }

    /// Starts a dictation on `mic` whose model is ready at once, as `prepare` makes it from its id and cancel flag.
    fn start<F>(session: &DictationSession, mic: &Arc<Mic>, prepare: F) -> (DictationId, JoinHandle<()>)
    where
        F: FnOnce(&DictationId, Arc<AtomicBool>) -> Prepared + Send + 'static,
    {
        let id = DictationId::new_random();
        let load: Load = {
            let id = id.clone();
            Box::new(move |cancelled| {
                let prepared = prepare(&id, cancelled);
                Box::pin(async move { Ok(prepared) })
            })
        };
        let hold = mic.claim(MicHolder::Dictation).unwrap();
        (id.clone(), session.spawn_dictation(id, hold, load))
    }

    /// Records the clip, which says `text`, from `open`.
    fn recorded(text: &'static str, open: OpenSource) -> impl FnOnce(&DictationId, Arc<AtomicBool>) -> Prepared {
        move |_, cancelled| Prepared {
            capture: DictationCapture::record(says(text), cancelled),
            open,
            writer: Writer::default(),
        }
    }

    fn written_by(model: &str) -> Writer {
        let writer = Writer::default();
        writer.set(model);
        writer
    }

    /// The next dictation event that `wanted` accepts, skipping the rest.
    async fn wait_for(events: &mut broadcast::Receiver<Event>, wanted: impl Fn(&Event) -> bool) -> Event {
        let next = async {
            loop {
                let event = events.recv().await.expect("event stream");
                if wanted(&event) {
                    return event;
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(5), next)
            .await
            .expect("the event came")
    }

    fn is_state(state: DictationState) -> impl Fn(&Event) -> bool {
        move |event| matches!(event, Event::DictationStateChanged { state: s, .. } if *s == state)
    }

    fn is_ended(event: &Event) -> bool {
        matches!(event, Event::DictationEnded { .. })
    }

    fn ended(id: &DictationId, ending: DictationEnding, text: &str) -> Event {
        Event::DictationEnded {
            id: id.to_string(),
            ending,
            failure: None,
            text: text.into(),
        }
    }

    fn failed(id: &DictationId, failure: DictationFailure) -> Event {
        Event::DictationEnded {
            id: id.to_string(),
            ending: DictationEnding::Failed,
            failure: Some(failure),
            text: String::new(),
        }
    }

    async fn count_kept(store: &Store) -> i64 {
        store
            .write_blocking(|conn| list_dictations(conn, None, u32::MAX))
            .await
            .unwrap()
            .items
            .len() as i64
    }

    // T1: a cancel while the words are being finished wins over the late result.
    #[tokio::test]
    async fn cancel_while_transcribing_gives_no_text_and_keeps_nothing() {
        let store = open_test_store();
        let (session, mic) = open_session(&store);
        let mut events = store.events().subscribe_events();
        let (release, gate) = oneshot::channel::<()>();
        let gate = Arc::new(Mutex::new(Some(gate)));
        let late: TranscribeClip = Arc::new(move |_clip| {
            let gate = gate.lock().take();
            Box::pin(async move {
                if let Some(gate) = gate {
                    let _ = gate.await;
                }
                Ok("words the user cancelled".to_string())
            })
        });
        let (id, driver) = start(&session, &mic, move |_, cancelled| Prepared {
            capture: DictationCapture::record(late, cancelled),
            open: hears(3),
            writer: Writer::default(),
        });

        wait_for(&mut events, is_state(DictationState::Recording)).await;
        session.stop_dictation(&id, DictationIntent::Send);
        wait_for(&mut events, is_state(DictationState::Transcribing)).await;
        assert!(mic.claim(MicHolder::Meeting).is_ok());
        session.cancel_dictation(&id);
        assert_eq!(
            wait_for(&mut events, is_ended).await,
            ended(&id, DictationEnding::Cancelled, "")
        );

        release.send(()).unwrap();
        driver.await.unwrap();
        while let Ok(event) = events.try_recv() {
            assert!(!is_ended(&event), "a second end: {event:?}");
        }
        assert_eq!(count_kept(&store).await, 0);
    }

    // T2: a live stream that breaks mid-dictation says so once, and the words come from the clip and are kept.
    #[tokio::test]
    async fn a_broken_live_stream_falls_back_to_the_clip() {
        let store = open_test_store();
        let (session, mic) = open_session(&store);
        let mut events = store.events().subscribe_events();
        let broken: Arc<dyn LiveStream> = Arc::new(FakeStream::new(
            |_| Err(Error::Network("connection lost".into())),
            || Ok(String::new()),
        ));
        let streams = session.clone();
        let (id, driver) = start(&session, &mic, move |id, cancelled| Prepared {
            capture: streams.stream_capture(
                id,
                async move { Ok(broken) },
                says("Ship it Friday."),
                streams.tell_lost(id),
                cancelled,
            ),
            open: hears(3),
            writer: written_by("on-device::parakeet"),
        });

        wait_for(&mut events, |event| matches!(event, Event::DictationLiveLost { .. })).await;
        session.stop_dictation(&id, DictationIntent::Box);
        assert_eq!(
            wait_for(&mut events, is_ended).await,
            ended(&id, DictationEnding::Box, "Ship it Friday.")
        );
        driver.await.unwrap();
        let kept = store
            .write_blocking(|conn| list_dictations(conn, None, u32::MAX))
            .await
            .unwrap();
        assert_eq!(kept.items.len(), 1);
        assert_eq!(kept.items[0].text, "Ship it Friday.");
        assert_eq!(kept.items[0].model.as_deref(), Some("on-device::parakeet"));
    }

    /// Dictates through another device whose stream `outside` opens; what was kept.
    async fn dictate_outside(outside: OpenOutside) -> DictationRow {
        let store = open_test_store();
        let (session, mic) = open_session(&store);
        let mut events = store.events().subscribe_events();
        let streams = session.clone();
        let (id, driver) = start(&session, &mic, move |id, cancelled| {
            let own = OwnModel {
                key: "own::model".into(),
                transcribe: says("from the clip"),
                live: None,
            };
            let writer = Writer::default();
            Prepared {
                capture: streams.open_outside_capture(id, own, outside, writer.clone(), cancelled),
                open: hears(3),
                writer,
            }
        });
        wait_for(&mut events, is_state(DictationState::Recording)).await;
        session.stop_dictation(&id, DictationIntent::Box);
        driver.await.unwrap();
        let kept = store.write_blocking(|conn| list_dictations(conn, None, u32::MAX));
        let mut kept = kept.await.unwrap().items;
        assert_eq!(kept.len(), 1);
        kept.remove(0)
    }

    fn opened_outside(stream: FakeStream) -> OpenOutside {
        let model = "outside::model".into();
        let live = Arc::new(stream);
        Box::pin(async move { Ok(OutsideStream { live, model }) })
    }

    // T2b: another device's words are kept under its model; lost halfway or never there, this one writes it all, once.
    #[tokio::test]
    async fn this_device_writes_what_another_could_not() {
        let hears_all = FakeStream::new(|_| Ok(LiveText::default()), || Ok("from outside".into()));
        let lost_at_the_end = FakeStream::new(
            |_| Ok(LiveText::default()),
            || Err(Error::Network("connection lost".into())),
        );
        let refused: OpenOutside = Box::pin(async { Err(Error::Unavailable("busy".into())) });
        for (outside, text, model) in [
            (opened_outside(hears_all), "from outside", "outside::model"),
            (opened_outside(lost_at_the_end), "from the clip", "own::model"),
            (refused, "from the clip", "own::model"),
        ] {
            let kept = dictate_outside(outside).await;
            assert_eq!((kept.text.as_str(), kept.model.as_deref()), (text, Some(model)));
        }
    }

    // T3: Stop keeps the tail of a word still being said: at least the base tail, longer while the voice goes on.
    #[test]
    fn stop_keeps_the_tail_of_a_word_still_being_said() {
        let ms = Duration::from_millis;
        for (elapsed, speaking, done) in [
            (ms(0), false, false),
            (ms(199), false, false),
            (ms(200), false, true),
            (ms(300), true, false),
            (ms(599), true, false),
            (ms(600), true, true),
        ] {
            assert_eq!(is_tail_done(elapsed, speaking), done, "{elapsed:?} speaking {speaking}");
        }
        // The voice is heard against the room: a reading well above the quietest one is still speech.
        let mut tail = StopTail::default();
        tail.hear([-55.0, -58.0, -60.0]);
        tail.hear([-30.0, -40.0, -50.0]);
        assert!(tail.speaking);
        tail.hear([-52.0, -58.0, -60.0]);
        assert!(!tail.speaking);
        // T3b: a headset's silent start doesn't set the floor, so the room after it isn't taken for speech.
        let mut tail = StopTail::default();
        tail.hear([SILENCE_DB; 3]);
        tail.hear([-55.0, -58.0, -60.0]);
        tail.hear([-52.0, -58.0, -60.0]);
        assert!(!tail.speaking);
    }

    // T4: the microphone counts as live only once it hears more than near-digital silence, or after the cap.
    #[test]
    fn live_waits_for_real_audio_not_a_headsets_silent_start() {
        let ms = Duration::from_millis;
        for (level, waited, live) in [
            (-95.0, ms(100), false),
            (-75.0, ms(1_500), false),
            (-95.0, ms(2_500), true),
            (-62.0, ms(10), true),
            (f32::NEG_INFINITY, ms(0), false),
        ] {
            assert_eq!(is_first_audio(level, waited), live, "{level} dBFS after {waited:?}");
        }
        assert!(level_dbfs(&[0.1; 160]) > FIRST_AUDIO_DBFS);
        assert!(level_dbfs(&[0.0; 160]) < FIRST_AUDIO_DBFS);
    }

    // T5 (B2): a cancel while the model loads never opens the microphone, and frees it for the next start at once.
    #[tokio::test]
    async fn cancel_while_the_model_loads_never_opens_the_microphone() {
        let store = open_test_store();
        let (session, mic) = open_session(&store);
        let mut events = store.events().subscribe_events();
        let opened = Arc::new(AtomicBool::new(false));
        let (release, gate) = oneshot::channel::<()>();
        let load: Load = {
            let opened = Arc::clone(&opened);
            Box::new(move |cancelled| {
                Box::pin(async move {
                    let _ = gate.await;
                    let open: OpenSource = Box::new(move || {
                        opened.store(true, Ordering::SeqCst);
                        Ok(Box::new(Slices(3)) as Box<dyn SliceSource>)
                    });
                    Ok(Prepared {
                        capture: DictationCapture::record(says("never said"), cancelled),
                        open,
                        writer: Writer::default(),
                    })
                })
            })
        };
        let id = DictationId::new_random();
        let driver = session.spawn_dictation(id.clone(), mic.claim(MicHolder::Dictation).unwrap(), load);

        wait_for(&mut events, is_state(DictationState::Starting)).await;
        session.cancel_dictation(&id);
        assert_eq!(
            wait_for(&mut events, is_ended).await,
            ended(&id, DictationEnding::Cancelled, "")
        );
        assert!(mic.claim(MicHolder::Meeting).is_ok());
        drop(release);
        driver.await.unwrap();
        assert!(!opened.load(Ordering::SeqCst));
    }

    // T6: a cancel while recording drops the audio still queued for the live stream instead of feeding it through.
    #[tokio::test]
    async fn cancel_while_recording_feeds_nothing_more() {
        let store = open_test_store();
        let (session, mic) = open_session(&store);
        let mut events = store.events().subscribe_events();
        let stream = Arc::new(FakeStream::new(|_| Ok(LiveText::default()), || Ok(String::new())));
        let (release, gate) = oneshot::channel::<()>();
        let opening = {
            let stream = Arc::clone(&stream);
            async move {
                let _ = gate.await;
                Ok(stream as Arc<dyn LiveStream>)
            }
        };
        let streams = session.clone();
        let (id, driver) = start(&session, &mic, move |id, cancelled| Prepared {
            capture: streams.stream_capture(id, opening, says("never said"), streams.tell_lost(id), cancelled),
            open: hears(usize::MAX),
            writer: Writer::default(),
        });

        wait_for(&mut events, is_state(DictationState::Recording)).await;
        session.cancel_dictation(&id);
        release.send(()).unwrap();
        assert_eq!(
            wait_for(&mut events, is_ended).await,
            ended(&id, DictationEnding::Cancelled, "")
        );
        assert!(mic.claim(MicHolder::Meeting).is_ok());
        driver.await.unwrap();
        assert_eq!(stream.fed.load(Ordering::SeqCst), 0);
        assert_eq!(stream.cancelled.load(Ordering::SeqCst), 1);
    }

    // T7: an audio thread or a driver that panics ends the dictation `Failed`, with a reason.
    #[tokio::test]
    async fn a_panic_ends_the_dictation_and_frees_the_microphone() {
        let store = open_test_store();
        let (session, mic) = open_session(&store);
        let mut events = store.events().subscribe_events();
        let crashes: OpenSource = Box::new(|| Ok(Box::new(Crashes) as Box<dyn SliceSource>));
        let (id, driver) = start(&session, &mic, recorded("never said", crashes));
        assert_eq!(
            wait_for(&mut events, is_ended).await,
            failed(&id, DictationFailure::MicUnavailable)
        );
        driver.await.unwrap();
        assert!(mic.claim(MicHolder::Meeting).is_ok());

        let id = DictationId::new_random();
        let load: Load = Box::new(|_| Box::pin(async { panic!("the model crashed") }));
        let driver = session.spawn_dictation(id.clone(), mic.claim(MicHolder::Dictation).unwrap(), load);
        assert_eq!(
            wait_for(&mut events, is_ended).await,
            failed(&id, DictationFailure::TranscriptionFailed)
        );
        assert!(driver.await.is_err());
        assert!(mic.claim(MicHolder::Meeting).is_ok());
    }

    // T8: band levels are newest-only, off the event bus: a reader that fell behind gets the latest reading.
    #[tokio::test]
    async fn levels_keep_only_the_newest_reading_off_the_event_bus() {
        let store = open_test_store();
        let (session, mic) = open_session(&store);
        let mut levels = session.subscribe_dictation_levels();
        let unread = DictationId::new_random();
        for reading in 0..UNREAD_LEVELS {
            session.send_levels(&unread, [reading as f32, 0.0, 0.0]);
        }
        let newest = levels.borrow_and_update().clone().unwrap();
        assert_eq!(newest.low, (UNREAD_LEVELS - 1) as f32);
        assert!(!levels.has_changed().unwrap());

        let mut events = store.events().subscribe_events();
        let (id, driver) = start(&session, &mic, recorded("Ship it.", hears(5)));
        let measured = levels.wait_for(|newest| newest.as_ref().is_some_and(|newest| newest.id == id.0));
        tokio::time::timeout(Duration::from_secs(5), measured)
            .await
            .expect("a reading came")
            .unwrap();
        session.stop_dictation(&id, DictationIntent::Box);
        driver.await.unwrap();
        let mut seen = Vec::new();
        while let Ok(event) = events.try_recv() {
            seen.push(event);
        }
        assert!(
            seen.iter().all(|event| matches!(
                event,
                Event::DictationStateChanged { .. } | Event::DictationSaved { .. } | Event::DictationEnded { .. }
            )),
            "{seen:?}"
        );
        assert_eq!(seen.last(), Some(&ended(&id, DictationEnding::Box, "Ship it.")));
    }

    // T9 (B7): Stop and Cancel naming another dictation (a late tap from the last one) change nothing.
    #[tokio::test]
    async fn stop_and_cancel_with_a_stale_id_change_nothing() {
        let store = open_test_store();
        let (session, mic) = open_session(&store);
        let mut events = store.events().subscribe_events();
        let (id, driver) = start(&session, &mic, recorded("Ship it.", hears(3)));
        wait_for(&mut events, is_state(DictationState::Recording)).await;

        let stale = DictationId::new_random();
        session.stop_dictation(&stale, DictationIntent::Send);
        session.cancel_dictation(&stale);
        let snapshot = session.get_dictation_state().unwrap();
        assert_eq!(
            (snapshot.id, snapshot.state),
            (id.to_string(), DictationState::Recording)
        );
        while let Ok(event) = events.try_recv() {
            assert!(!is_ended(&event), "{event:?}");
        }

        session.stop_dictation(&id, DictationIntent::Box);
        assert_eq!(
            wait_for(&mut events, is_ended).await,
            ended(&id, DictationEnding::Box, "Ship it.")
        );
        driver.await.unwrap();
        assert_eq!(session.get_dictation_state(), None);
    }

    // T10: each way a dictation fails ends it `Failed` with its reason.
    #[tokio::test]
    async fn a_failed_dictation_says_why() {
        let store = open_test_store();
        let (session, mic) = open_session(&store);
        let mut events = store.events().subscribe_events();

        let unopened: OpenSource = Box::new(|| Err(Error::Internal("the microphone did not open".into())));
        let (id, driver) = start(&session, &mic, recorded("never said", unopened));
        assert_eq!(
            wait_for(&mut events, is_ended).await,
            failed(&id, DictationFailure::MicUnavailable)
        );
        driver.await.unwrap();

        let id = DictationId::new_random();
        let load: Load = Box::new(|_| Box::pin(async { Err(Error::Unavailable("no speech model".into())) }));
        let driver = session.spawn_dictation(id.clone(), mic.claim(MicHolder::Dictation).unwrap(), load);
        assert_eq!(
            wait_for(&mut events, is_ended).await,
            failed(&id, DictationFailure::ModelUnavailable)
        );
        driver.await.unwrap();

        let unheard: TranscribeClip = Arc::new(|_clip| Box::pin(async { Err(Error::Network("offline".into())) }));
        let (id, driver) = start(&session, &mic, move |_, cancelled| Prepared {
            capture: DictationCapture::record(unheard, cancelled),
            open: hears(3),
            writer: Writer::default(),
        });
        wait_for(&mut events, is_state(DictationState::Recording)).await;
        session.stop_dictation(&id, DictationIntent::Box);
        assert_eq!(
            wait_for(&mut events, is_ended).await,
            failed(&id, DictationFailure::TranscriptionFailed)
        );
        driver.await.unwrap();
    }
}
