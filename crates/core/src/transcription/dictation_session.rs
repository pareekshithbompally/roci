//! One dictation at a time, start to end: it holds the microphone (recording's pieces, at 16 kHz), measures the voice
//! bands, captures through `capture::DictationCapture` (live text, the clip kept as the fallback) and keeps the row.
//! Everything it does goes out as `Dictation*` events. Only the current dictation may end itself, so a cancel always
//! beats a late result: the cancelled one's text is dropped and nothing is kept.

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::Serialize;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use super::LiveText;
use super::adapters::SpeechJob;
use super::audio::SAMPLE_RATE;
use super::bands::{WINDOW_SAMPLES, measure_bands};
use super::capture::{DictationCapture, TranscribeClip, transcribe_dictation_clip};
use super::dictations::{DictationId, DictationRow, create_dictation};
use super::streaming::{LiveStream, open_live_stream, runs_live};
use crate::events::Event;
use crate::models::registry::keys::{ModelRef, make_model_key};
use crate::recording::microphone::{AudioInput, AudioInputEvent, Opened, open_meeting_input};
use crate::recording::permissions::{PermissionKind, find_missing_permission};
use crate::recording::{DictationHold, POLL_INTERVAL, To16k};
use crate::store::Store;
use crate::{Error, Result, now_ms};

/// Band readings sent per second while a dictation records.
const BANDS_PER_SECOND: u64 = 60;
const BANDS_INTERVAL: Duration = Duration::from_nanos(1_000_000_000 / BANDS_PER_SECOND);

/// Audio kept after Stop, so a word still being said as Stop is pressed isn't cut (Hex's release tail, `anomalyco/hex`
/// `src/dictation.rs`): at least this long, longer while the voice goes on, never past `MAX_STOP_TAIL`.
const POST_STOP_TAIL: Duration = Duration::from_millis(200);
const MAX_STOP_TAIL: Duration = Duration::from_millis(600);
/// The voice is still going while the loudest band stands this far above the quietest moment heard, dB.
const SPEECH_ABOVE_FLOOR_DB: f32 = 12.0;

/// The microphone is live at its first audio above near-digital silence: a Bluetooth headset switching into call audio
/// delivers that silence for up to ~1.5 s, and words said then are lost (Hex, `src/dictation/audio/first_audio.rs`).
/// A built-in microphone's own noise is above it, so it's live at once. Past the cap it's live whatever it hears.
const FIRST_AUDIO_DBFS: f32 = -70.0;
const FIRST_AUDIO_CAP: Duration = Duration::from_millis(2_500);

/// Where a dictation is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DictationState {
    /// The microphone is opening.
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
    /// The microphone never delivered, or transcription failed.
    Failed,
    /// Cancelled, or stopped before the microphone delivered.
    Cancelled,
}

impl From<DictationIntent> for DictationEnding {
    fn from(intent: DictationIntent) -> Self {
        match intent {
            DictationIntent::Box => Self::Box,
            DictationIntent::Send => Self::Send,
        }
    }
}

/// Where a dictation's audio comes from: 16 kHz mono slices, read on the dictation's own thread.
pub(crate) trait SliceSource {
    /// The next slice, or None when none came within `wait`; an error means the source stopped.
    fn next_slice(&mut self, wait: Duration) -> Result<Option<Vec<f32>>>;
}

/// Opens the source on the dictation's thread (a microphone stream stays on the thread that opened it).
pub(crate) type OpenSource = Box<dyn FnOnce() -> Result<Box<dyn SliceSource>> + Send>;

/// The microphone, resampled to 16 kHz.
struct MicrophoneSlices {
    input: AudioInput,
    resample: To16k,
}

impl MicrophoneSlices {
    fn open() -> Result<Box<dyn SliceSource>> {
        let Opened::Input(input) = open_meeting_input(None)? else {
            return Err(Error::Internal("the microphone did not open".into()));
        };
        let resample = To16k::new(input.sample_rate)?;
        Ok(Box::new(Self {
            input: *input,
            resample,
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

/// What Stop and Cancel tell a dictation's driver.
enum Command {
    Stop(DictationIntent),
    Cancel,
}

/// The dictation running now.
struct Current {
    id: DictationId,
    /// Reaches its driver until it starts transcribing.
    commands: Option<oneshot::Sender<Command>>,
    _hold: DictationHold,
}

/// What the audio thread heard, handed back with the capture when it ends.
struct Pumped {
    capture: DictationCapture,
    heard_samples: usize,
    /// The source stopped by itself.
    failure: Option<Error>,
}

/// Dictation: one at a time. Cheap to clone; every clone is the same session.
#[derive(Clone)]
pub struct DictationSession {
    inner: Arc<Inner>,
}

struct Inner {
    store: Store,
    current: Mutex<Option<Current>>,
}

impl DictationSession {
    pub fn new(store: Store) -> Self {
        Self {
            inner: Arc::new(Inner {
                store,
                current: Mutex::new(None),
            }),
        }
    }

    /// Starts a dictation with the speech model `prepare` readies. Refused while the microphone is taken (`MicBusy`),
    /// not allowed (`MicDenied`), or with no speech model that runs (`SetupRequired`). Answers with its id; the rest
    /// arrives as events.
    pub async fn start_dictation(&self, prepare: impl Future<Output = Result<SpeechJob>>) -> Result<DictationId> {
        let hold = DictationHold::claim()?;
        if find_missing_permission(&[PermissionKind::Microphone]).is_some() {
            return Err(Error::MicDenied);
        }
        let job = prepare.await?;
        let id = DictationId::new_random();
        let model = make_model_key(&ModelRef::new(&job.selection.provider, job.model()));
        let capture = self.open_capture(&id, job);
        self.begin(id.clone(), capture, Box::new(MicrophoneSlices::open), hold, Some(model));
        Ok(id)
    }

    /// Ends the recording: its words are finished and kept, then go out as `DictationEnded` with `intent` (Empty when
    /// nothing was said). Before the microphone delivered, it cancels. Nothing when no dictation is recording.
    pub fn stop_dictation(&self, intent: DictationIntent) {
        let commands = self
            .inner
            .current
            .lock()
            .as_mut()
            .and_then(|current| current.commands.take());
        if let Some(commands) = commands {
            let _ = commands.send(Command::Stop(intent));
        }
    }

    /// Ends the dictation at once, whatever it is doing: nothing is kept, and a late result is dropped.
    pub fn cancel_dictation(&self) {
        let Some(Current {
            id,
            commands,
            _hold: hold,
        }) = self.inner.current.lock().take()
        else {
            return;
        };
        if let Some(commands) = commands {
            let _ = commands.send(Command::Cancel);
        }
        drop(hold);
        self.send_ended(&id, DictationEnding::Cancelled, String::new());
    }

    /// The capture for `job`: live text while its model streams here, else the clip transcribed at Stop.
    fn open_capture(&self, id: &DictationId, job: SpeechJob) -> DictationCapture {
        let store = self.inner.store.clone();
        let transcribe: TranscribeClip = {
            let (job, store, id) = (job.clone(), store.clone(), id.to_string());
            Arc::new(move |clip| {
                let (job, store, id) = (job.clone(), store.clone(), id.clone());
                Box::pin(async move { transcribe_dictation_clip(&job, &store, &clip, &id).await })
            })
        };
        if !runs_live(job.adapter, 1) {
            return DictationCapture::record(transcribe);
        }
        self.stream_capture(
            id,
            async move { open_live_stream(&job, &store, None).await },
            transcribe,
        )
    }

    /// A capture streaming through `open`, its text and its loss sent as this dictation's events.
    fn stream_capture<F>(&self, id: &DictationId, open: F, transcribe: TranscribeClip) -> DictationCapture
    where
        F: Future<Output = Result<Arc<dyn LiveStream>>> + Send + 'static,
    {
        let on_text = {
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
        };
        let on_lost = {
            let (this, id) = (self.clone(), id.clone());
            Arc::new(move || this.send_if_current(&id, Event::DictationLiveLost { id: id.to_string() }))
        };
        DictationCapture::stream(open, on_text, transcribe, on_lost)
    }

    /// Makes `id` the current dictation and runs it: audio on its own thread, Stop and Cancel through its driver. The
    /// driver's handle, for tests to wait on.
    pub(crate) fn begin(
        &self,
        id: DictationId,
        capture: DictationCapture,
        open: OpenSource,
        hold: DictationHold,
        model: Option<String>,
    ) -> JoinHandle<()> {
        let (commands, received) = oneshot::channel();
        *self.inner.current.lock() = Some(Current {
            id: id.clone(),
            commands: Some(commands),
            _hold: hold,
        });
        self.send_state(&id, DictationState::Starting);
        let signals = Arc::new(Signals::default());
        let pump = {
            let (this, id, signals) = (self.clone(), id.clone(), Arc::clone(&signals));
            tokio::task::spawn_blocking(move || this.pump_audio(&id, capture, open, &signals))
        };
        tokio::spawn(self.clone().drive(id, pump, signals, received, model))
    }

    /// Feeds the capture until it's cancelled, its tail after Stop is in (`StopTail`), or the source stops: `Recording`
    /// once the microphone is really live (`is_first_audio`), then the bands.
    fn pump_audio(&self, id: &DictationId, capture: DictationCapture, open: OpenSource, signals: &Signals) -> Pumped {
        let mut pumped = Pumped {
            capture,
            heard_samples: 0,
            failure: None,
        };
        let mut source = match open() {
            Ok(source) => source,
            Err(error) => {
                pumped.failure = Some(error);
                return pumped;
            }
        };
        let mut window = Vec::with_capacity(WINDOW_SAMPLES * 2);
        let mut bands_sent = Instant::now();
        let mut tail = StopTail::default();
        let opened = Instant::now();
        let mut live = false;
        while !signals.cancel.load(Ordering::SeqCst) {
            if signals.finish.load(Ordering::SeqCst) && tail.is_done(Instant::now()) {
                break;
            }
            let slice = match source.next_slice(POLL_INTERVAL) {
                Ok(Some(slice)) if !slice.is_empty() => slice,
                Ok(_) => continue,
                Err(error) => {
                    pumped.failure = Some(error);
                    break;
                }
            };
            if !live && is_first_audio(level_dbfs(&slice), opened.elapsed()) {
                live = true;
                self.send_state(id, DictationState::Recording);
            }
            pumped.heard_samples += slice.len();
            pumped.capture.feed_audio(&slice);
            window.extend_from_slice(&slice);
            window.drain(..window.len().saturating_sub(WINDOW_SAMPLES));
            if bands_sent.elapsed() >= BANDS_INTERVAL {
                bands_sent = Instant::now();
                let bands = measure_bands(&window);
                tail.hear(bands);
                self.send_if_current(
                    id,
                    Event::DictationBandsMeasured {
                        id: id.to_string(),
                        bands,
                    },
                );
            }
        }
        pumped
    }

    /// Waits for Stop or Cancel (or the source stopping by itself), then ends the dictation.
    async fn drive(
        self,
        id: DictationId,
        mut pump: JoinHandle<Pumped>,
        signals: Arc<Signals>,
        mut commands: oneshot::Receiver<Command>,
        model: Option<String>,
    ) {
        let told = tokio::select! {
            command = &mut commands => command.unwrap_or(Command::Cancel),
            pumped = &mut pump => return self.end(id, None, pumped, model).await,
        };
        // Stop keeps the tail of what's being said; Cancel ends the audio at once.
        let flag = match told {
            Command::Stop(_) => &signals.finish,
            Command::Cancel => &signals.cancel,
        };
        flag.store(true, Ordering::SeqCst);
        self.end(id, Some(told), pump.await, model).await;
    }

    async fn end(
        self,
        id: DictationId,
        command: Option<Command>,
        pumped: std::result::Result<Pumped, tokio::task::JoinError>,
        model: Option<String>,
    ) {
        let Pumped {
            capture,
            heard_samples,
            failure,
        } = match pumped {
            Ok(pumped) => pumped,
            Err(error) => {
                tracing::error!(%error, "dictation audio thread failed");
                return self.end_if_current(&id, DictationEnding::Failed);
            }
        };
        if let Some(error) = &failure {
            tracing::warn!(%error, "dictation audio stopped");
        }
        let intent = match command {
            // Cancel has already ended it.
            Some(Command::Cancel) => return capture.cancel().await,
            Some(Command::Stop(intent)) => intent,
            // The microphone stopped by itself: what was said is kept, for the box.
            None => DictationIntent::Box,
        };
        if heard_samples == 0 {
            capture.cancel().await;
            let ending = match failure {
                Some(_) => DictationEnding::Failed,
                None => DictationEnding::Cancelled,
            };
            return self.end_if_current(&id, ending);
        }
        if !self.begin_transcribing(&id) {
            return capture.cancel().await;
        }
        let finished = capture.finish().await;
        // The microphone is let go before the end is announced, so a Switch can start a recording at once.
        let Some(current) = self.inner.current.lock().take_if(|current| current.id == id) else {
            return;
        };
        drop(current);
        let (ending, text) = match finished {
            Ok(text) if text.trim().is_empty() => (DictationEnding::Empty, String::new()),
            Ok(text) => {
                self.keep_dictation(&id, &text, heard_samples, model).await;
                (intent.into(), text)
            }
            Err(error) => {
                tracing::error!(%error, "dictation transcription failed");
                (DictationEnding::Failed, String::new())
            }
        };
        self.send_ended(&id, ending, text);
    }

    /// Moves the current dictation to transcribing (Stop and Cancel no longer reach its driver); false when it is no
    /// longer current.
    fn begin_transcribing(&self, id: &DictationId) -> bool {
        let mut current = self.inner.current.lock();
        let Some(current) = current.as_mut().filter(|current| &current.id == id) else {
            return false;
        };
        current.commands = None;
        // Sent under the lock, as `send_if_current` does.
        self.inner
            .store
            .events()
            .send_event(make_state_event(id, DictationState::Transcribing));
        true
    }

    fn end_if_current(&self, id: &DictationId, ending: DictationEnding) {
        if self.inner.current.lock().take_if(|current| &current.id == id).is_some() {
            self.send_ended(id, ending, String::new());
        }
    }

    /// Keeps the dictation for the Dictations list; a failure is only logged.
    async fn keep_dictation(&self, id: &DictationId, text: &str, heard_samples: usize, model: Option<String>) {
        let row = DictationRow {
            id: id.clone(),
            text: text.to_string(),
            created_at: now_ms(),
            duration_ms: i64::try_from(heard_samples * 1000 / SAMPLE_RATE as usize).ok(),
            model,
        };
        if let Err(error) = self
            .inner
            .store
            .run_blocking(move |conn| create_dictation(conn, &row))
            .await
        {
            tracing::error!(%error, "the dictation wasn't kept");
        }
    }

    fn send_state(&self, id: &DictationId, state: DictationState) {
        self.send_if_current(id, make_state_event(id, state));
    }

    /// Sends `event` while `id` is current, under the lock, so nothing of a dictation follows its end.
    fn send_if_current(&self, id: &DictationId, event: Event) {
        let current = self.inner.current.lock();
        if current.as_ref().is_some_and(|current| &current.id == id) {
            self.inner.store.events().send_event(event);
        }
    }

    fn send_ended(&self, id: &DictationId, ending: DictationEnding, text: String) {
        self.inner.store.events().send_event(Event::DictationEnded {
            id: id.to_string(),
            ending,
            text,
        });
    }
}

/// `id` moved to `state` now.
fn make_state_event(id: &DictationId, state: DictationState) -> Event {
    Event::DictationStateChanged {
        id: id.to_string(),
        state,
        started_at_ms: now_ms(),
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

/// What the driver tells the audio thread: finish (keep the tail, then end) or cancel (end now).
#[derive(Default)]
struct Signals {
    finish: AtomicBool,
    cancel: AtomicBool,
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
    /// One band reading: the room's floor is the quietest loudest-band heard; the voice goes on well above it.
    fn hear(&mut self, bands: [f32; 3]) {
        let loudest = bands.into_iter().fold(f32::NEG_INFINITY, f32::max);
        self.floor = self.floor.min(loudest);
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
    use tokio::sync::broadcast;

    use super::*;
    use crate::search::testing::open_test_store;
    use crate::transcription::dictations::list_dictations;
    use crate::transcription::streaming::tests::FakeStream;

    /// A microphone that hears `0` slices of a tenth of a second, then silence that never ends.
    struct Slices(usize);

    impl SliceSource for Slices {
        fn next_slice(&mut self, wait: Duration) -> Result<Option<Vec<f32>>> {
            if self.0 == 0 {
                std::thread::sleep(wait);
                return Ok(None);
            }
            self.0 -= 1;
            Ok(Some(vec![0.1; SAMPLE_RATE as usize / 10]))
        }
    }

    fn hears(slices: usize) -> OpenSource {
        Box::new(move || Ok(Box::new(Slices(slices)) as Box<dyn SliceSource>))
    }

    fn says(text: &'static str) -> TranscribeClip {
        Arc::new(move |_clip| Box::pin(async move { Ok(text.to_string()) }))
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

    async fn count_kept(store: &Store) -> i64 {
        store
            .run_blocking(|conn| list_dictations(conn, None, None))
            .await
            .unwrap()
            .total
    }

    // T1: a cancel while the words are being finished wins over the late result (the old pill sent words the user had
    // cancelled, and kept them).
    #[tokio::test]
    async fn cancel_while_transcribing_gives_no_text_and_keeps_nothing() {
        let store = open_test_store();
        let session = DictationSession::new(store.clone());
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
        let id = DictationId::new_random();
        let driver = session.begin(
            id.clone(),
            DictationCapture::record(late),
            hears(3),
            DictationHold::take(),
            None,
        );

        wait_for(&mut events, is_state(DictationState::Recording)).await;
        session.stop_dictation(DictationIntent::Send);
        wait_for(&mut events, is_state(DictationState::Transcribing)).await;
        session.cancel_dictation();
        assert_eq!(
            wait_for(&mut events, is_ended).await,
            Event::DictationEnded {
                id: id.to_string(),
                ending: DictationEnding::Cancelled,
                text: String::new(),
            }
        );

        release.send(()).unwrap();
        driver.await.unwrap();
        while let Ok(event) = events.try_recv() {
            assert!(!is_ended(&event), "a second end: {event:?}");
        }
        assert_eq!(count_kept(&store).await, 0);
    }

    // T2: a live stream that breaks mid-dictation says so once, and the words come from the clip and are kept (the
    // user's words were lost with the stream).
    #[tokio::test]
    async fn a_broken_live_stream_falls_back_to_the_clip() {
        let store = open_test_store();
        let session = DictationSession::new(store.clone());
        let mut events = store.events().subscribe_events();
        let broken: Arc<dyn LiveStream> = Arc::new(FakeStream::new(
            |_| Err(Error::Network("connection lost".into())),
            || Ok(String::new()),
        ));
        let id = DictationId::new_random();
        let capture = session.stream_capture(&id, async move { Ok(broken) }, says("Ship it Friday."));
        let driver = session.begin(
            id.clone(),
            capture,
            hears(3),
            DictationHold::take(),
            Some("on-device::parakeet".into()),
        );

        wait_for(&mut events, |event| matches!(event, Event::DictationLiveLost { .. })).await;
        session.stop_dictation(DictationIntent::Box);
        assert_eq!(
            wait_for(&mut events, is_ended).await,
            Event::DictationEnded {
                id: id.to_string(),
                ending: DictationEnding::Box,
                text: "Ship it Friday.".into(),
            }
        );
        driver.await.unwrap();
        let kept = store
            .run_blocking(|conn| list_dictations(conn, None, None))
            .await
            .unwrap();
        assert_eq!(kept.total, 1);
        assert_eq!(kept.items[0].text, "Ship it Friday.");
        assert_eq!(kept.items[0].model.as_deref(), Some("on-device::parakeet"));
    }

    // T3: Stop keeps the tail of a word still being said (Hex's release tail): at least the base tail, longer while
    // the voice goes on, never past the cap; a quiet room ends at the base tail.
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
    }

    // T4: the microphone counts as live only once it hears more than near-digital silence (a Bluetooth headset's
    // first second), or after the cap; a room's own noise is live at once.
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
}
