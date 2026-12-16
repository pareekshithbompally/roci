//! Self-healing audio sources: each runs on its own supervisor and reopens with backoff after a failure.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::Serialize;

use super::SAMPLE_RATE;
use super::microphone::{self, AudioInputEvent, Opened};
use super::resample::StreamingResampler;
use super::tracks::{AudioPacket, MeetingSource};
use crate::events::{Event, Events};
use crate::{Error, Result};

const RETRY_INITIAL: Duration = Duration::from_millis(500);
const RETRY_MAX: Duration = Duration::from_secs(5);
pub(crate) const POLL_INTERVAL: Duration = Duration::from_millis(100);
/// An input delivers even silence, so this long without a buffer means it stopped; a tap also needs something playing.
pub(super) const STALL_TIMEOUT: Duration = Duration::from_secs(3);

/// A reopened source counts as working after this long with audio.
const SETTLE_TIME: Duration = Duration::from_secs(1);
/// Without audio (nothing is playing) it counts once it has outlived the stall check.
const QUIET_SETTLE_TIME: Duration = STALL_TIMEOUT.saturating_mul(2);

/// Delivers one source's 16 kHz audio to the track writer, stamped on the shared capture clock.
#[derive(Clone)]
pub(super) struct PacketSink {
    pub(super) source: MeetingSource,
    pub(super) sender: SyncSender<AudioPacket>,
    pub(super) drops: Arc<AtomicU64>,
    /// Packets handed to the track writer.
    pub(super) delivered: Arc<AtomicU64>,
    pub(super) clock: Instant,
    /// Where a source dropping or returning is announced, for the meeting it records.
    pub(super) events: Events,
    pub(super) meeting_id: String,
}

/// Whether a recording's capture source stopped delivering audio or came back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureState {
    Dropped,
    Restored,
}

impl PacketSink {
    /// Announces that this source dropped or came back.
    fn announce_state(&self, state: CaptureState) {
        self.events.send_event(Event::RecordingSourceChanged {
            meeting_id: self.meeting_id.clone(),
            source: self.source,
            state,
        });
    }

    /// Sends `samples` through their stream's resampler; the stream's first packet is marked as resuming the track.
    pub(super) fn send(&self, stream: &mut To16k, samples: &[f32], pts_us: Option<i64>) {
        let samples = stream.push(samples);
        if samples.is_empty() {
            return;
        }
        let resumed = !std::mem::replace(&mut stream.started, true);
        let packet = AudioPacket {
            source: self.source,
            pts_us,
            arrival_us: self.clock.elapsed().as_micros() as u64,
            sample_rate: SAMPLE_RATE,
            samples,
            resumed,
        };
        match self.sender.try_send(packet) {
            Ok(()) => self.delivered.fetch_add(1, Ordering::Relaxed),
            Err(TrySendError::Full(_)) => self.drops.fetch_add(1, Ordering::Relaxed),
            Err(TrySendError::Disconnected(_)) => return,
        };
    }
}

/// An open source that the supervisor polls until it fails.
pub(super) trait LiveSource {
    /// Waits briefly for audio and forwards it; an error ends this instance.
    fn poll(&mut self, sink: &PacketSink) -> std::result::Result<(), String>;
    fn describe(&self) -> &'static str;
}

/// Owns one source's supervisor thread. Dropping it stops the source.
pub(super) struct SourceSupervisor {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl SourceSupervisor {
    /// Records the system default microphone, following it as it changes.
    pub(super) fn start_microphone(sink: PacketSink) -> Result<Self> {
        Self::spawn_supervisor(sink, move || {
            MicrophoneSource::open().map(|source| Box::new(source) as Box<dyn LiveSource>)
        })
    }

    #[cfg(target_os = "macos")]
    pub(super) fn start_system(sink: PacketSink) -> Result<Self> {
        let source_sink = sink.clone();
        let opener = super::system_audio::SystemAudioOpener::default();
        Self::spawn_supervisor(sink, move || opener.open(&source_sink))
    }

    fn spawn_supervisor(
        sink: PacketSink,
        mut open: impl FnMut() -> Result<Box<dyn LiveSource>> + Send + 'static,
    ) -> Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        let thread = thread::Builder::new()
            .name(format!("meeting-{:?}", sink.source).to_ascii_lowercase())
            .spawn(move || supervise(&sink, &thread_stop, &mut open))
            .map_err(|error| Error::Internal(format!("could not spawn meeting capture thread: {error}")))?;
        Ok(Self {
            stop,
            thread: Some(thread),
        })
    }
}

impl Drop for SourceSupervisor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::error!("meeting capture thread panicked");
        }
    }
}

/// What a supervisor remembers between one opening of its source and the next.
struct Recovery {
    delay: Duration,
    /// Failures since the source last settled.
    failures: u32,
    /// The drop was announced and the source has not settled since.
    dropped: bool,
    last_open_error: Option<String>,
}

impl Recovery {
    /// The source works again: retries start over, and an announced drop is taken back.
    fn settle(&mut self, sink: &PacketSink) {
        self.delay = RETRY_INITIAL;
        self.failures = 0;
        if std::mem::take(&mut self.dropped) {
            sink.announce_state(CaptureState::Restored);
        }
    }

    /// The source stopped; one that reopens at once is never announced.
    fn fail(&mut self, sink: &PacketSink, error: &str) {
        tracing::warn!(
            source = ?sink.source,
            %error,
            "meeting capture source stopped; keeping the other source and retrying"
        );
        self.count_failure(sink);
    }

    /// Announces the drop once, when the first retry failed too.
    fn count_failure(&mut self, sink: &PacketSink) {
        self.failures += 1;
        if self.failures > 1 && !std::mem::replace(&mut self.dropped, true) {
            sink.announce_state(CaptureState::Dropped);
        }
    }

    /// The source did not open: counted each time, logged when the reason is new.
    fn note_open_error(&mut self, sink: &PacketSink, error: String) {
        if self.last_open_error.as_deref() != Some(error.as_str()) {
            tracing::warn!(source = ?sink.source, %error, "could not open meeting capture source; retrying");
            self.last_open_error = Some(error);
        }
        self.count_failure(sink);
    }

    /// Waits before the next try, longer each time; whether to go on.
    fn wait_to_retry(&mut self, stop: &AtomicBool) -> bool {
        let resume_at = Instant::now() + self.delay;
        while Instant::now() < resume_at {
            if stop.load(Ordering::Relaxed) {
                return false;
            }
            thread::sleep(POLL_INTERVAL);
        }
        self.delay = self.delay.saturating_mul(2).min(RETRY_MAX);
        true
    }
}

/// Whether a source open for `ran` is working: it delivers, or stayed up through a quiet stretch.
fn has_settled(ran: Duration, delivered: bool) -> bool {
    ran >= if delivered { SETTLE_TIME } else { QUIET_SETTLE_TIME }
}

fn supervise(sink: &PacketSink, stop: &AtomicBool, open: &mut dyn FnMut() -> Result<Box<dyn LiveSource>>) {
    let mut recovery = Recovery {
        delay: RETRY_INITIAL,
        failures: 0,
        dropped: false,
        last_open_error: None,
    };
    while !stop.load(Ordering::Relaxed) {
        match open() {
            Ok(mut live) => {
                tracing::info!(
                    source = ?sink.source,
                    backend = live.describe(),
                    resumed = recovery.failures > 0,
                    "meeting capture source started"
                );
                recovery.last_open_error = None;
                match run_source(live.as_mut(), sink, stop, &mut recovery) {
                    Ok(()) => return,
                    Err(error) => recovery.fail(sink, &error),
                }
            }
            Err(error) => recovery.note_open_error(sink, error.to_string()),
        }
        if !recovery.wait_to_retry(stop) {
            return;
        }
    }
}

/// Polls an open source until it fails, or until the recording stops (`Ok`).
fn run_source(
    live: &mut dyn LiveSource,
    sink: &PacketSink,
    stop: &AtomicBool,
    recovery: &mut Recovery,
) -> std::result::Result<(), String> {
    let opened = Instant::now();
    let delivered_before = sink.delivered.load(Ordering::Relaxed);
    let mut settled = false;
    while !stop.load(Ordering::Relaxed) {
        live.poll(sink)?;
        if !settled
            && has_settled(
                opened.elapsed(),
                sink.delivered.load(Ordering::Relaxed) > delivered_before,
            )
        {
            settled = true;
            recovery.settle(sink);
        }
    }
    Ok(())
}

/// One stream's conversion to 16 kHz, so a reopened device never changes a track's format; each new stream makes its own.
pub(crate) struct To16k {
    pub(super) rate: u32,
    resampler: StreamingResampler,
    /// Whether the stream's first packet went to the track writer.
    started: bool,
}

impl To16k {
    pub(crate) fn new(rate: u32) -> Result<Self> {
        Ok(Self {
            rate,
            resampler: StreamingResampler::new(rate).map_err(Error::Internal)?,
            started: false,
        })
    }

    pub(crate) fn push(&mut self, samples: &[f32]) -> Vec<f32> {
        self.resampler.push(samples)
    }
}

struct MicrophoneSource {
    input: microphone::AudioInput,
    resample: To16k,
    last_audio: Instant,
    /// The [`microphone::get_input_route_generation`] the input was resolved at.
    route_generation: u64,
}

impl MicrophoneSource {
    fn open() -> Result<Self> {
        let route_generation = microphone::get_input_route_generation();
        // Nothing is kept on a first open, so the input always opens anew.
        let Opened::Input(input) = microphone::open_meeting_input(None)? else {
            return Err(Error::Internal("the meeting microphone did not open".into()));
        };
        let input = *input;
        let resample = To16k::new(input.sample_rate)?;
        tracing::info!(
            device = input.device_name,
            rate = resample.rate,
            "meeting microphone opened"
        );
        Ok(Self {
            input,
            resample,
            last_audio: Instant::now(),
            route_generation,
        })
    }

    /// Follows a default-input or lid change by opening the new input first; a failed open keeps the current one.
    fn follow_route(&mut self) {
        let generation = microphone::get_input_route_generation();
        if generation == self.route_generation {
            return;
        }
        self.route_generation = generation;
        let opened = microphone::open_meeting_input(Some(&self.input.device_name));
        let input = match opened {
            Ok(Opened::Input(input)) => *input,
            Ok(Opened::Unchanged) => return,
            Err(error) => {
                tracing::warn!(%error, "could not switch the meeting microphone; keeping it");
                return;
            }
        };
        match To16k::new(input.sample_rate) {
            Ok(resample) => self.resample = resample,
            Err(error) => {
                tracing::warn!(%error, "could not switch the meeting microphone; keeping it");
                return;
            }
        }
        tracing::info!(
            from = %self.input.device_name,
            to = %input.device_name,
            "meeting microphone switched"
        );
        self.input = input;
        self.last_audio = Instant::now();
    }
}

impl LiveSource for MicrophoneSource {
    fn poll(&mut self, sink: &PacketSink) -> std::result::Result<(), String> {
        self.follow_route();
        match self.input.recv_timeout(POLL_INTERVAL) {
            AudioInputEvent::Chunk { samples } => {
                self.last_audio = Instant::now();
                sink.send(&mut self.resample, &samples, None);
                Ok(())
            }
            AudioInputEvent::Timeout if self.last_audio.elapsed() > STALL_TIMEOUT => {
                Err("microphone stopped delivering audio".into())
            }
            AudioInputEvent::Timeout => Ok(()),
            AudioInputEvent::StreamFailed(error) => Err(error),
        }
    }

    fn describe(&self) -> &'static str {
        "cpal"
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    /// A source that fails at its first poll (`fails`), or one that keeps delivering.
    struct ScriptedSource {
        fails: bool,
    }

    impl LiveSource for ScriptedSource {
        fn poll(&mut self, sink: &PacketSink) -> std::result::Result<(), String> {
            if self.fails {
                return Err("stopped delivering audio".into());
            }
            sink.send(&mut To16k::new(SAMPLE_RATE).unwrap(), &[0.5], None);
            thread::sleep(POLL_INTERVAL);
            Ok(())
        }

        fn describe(&self) -> &'static str {
            "scripted"
        }
    }

    // T1: "System audio stopped" flickered at every retry; a drop shows once, and clears once audio is back.
    #[test]
    fn a_drop_is_announced_once_and_restored_when_audio_returns() {
        let events = Events::new();
        let mut announced = events.subscribe_events();
        let (sender, _packets) = mpsc::sync_channel(1);
        let sink = PacketSink {
            source: MeetingSource::System,
            sender,
            drops: Arc::default(),
            delivered: Arc::default(),
            clock: Instant::now(),
            events,
            meeting_id: "m-drop".into(),
        };
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        let supervisor = thread::spawn(move || {
            let mut opens = 0;
            supervise(&sink, &thread_stop, &mut || {
                opens += 1;
                Ok(Box::new(ScriptedSource { fails: opens <= 2 }) as Box<dyn LiveSource>)
            });
            opens
        });
        let mut states = Vec::new();
        while states.len() < 2 {
            if let Event::RecordingSourceChanged {
                meeting_id,
                source,
                state,
            } = announced.blocking_recv().unwrap()
            {
                assert_eq!((meeting_id.as_str(), source), ("m-drop", MeetingSource::System));
                states.push(state);
            }
        }
        stop.store(true, Ordering::Relaxed);
        let opens = supervisor.join().unwrap();
        assert_eq!(states, [CaptureState::Dropped, CaptureState::Restored]);
        assert_eq!(opens, 3, "the second failure was announced as restored");
    }
}
