//! Meeting recording: the microphone and system audio record 16 kHz tracks on a shared clock; stop mixes them into one
//! file. Start creates the meeting (through `meetings`), stop marks it `captured` (or `failed`), and a launch mixes any
//! recording a quit or crash cut off. While it records, a level frame goes out as an event about every 80 ms and, when
//! the caller asks, each source's audio goes out as live chunks for the in-call transcript ([`LiveChunk`]).
//!
//! The Core Audio, ScreenCaptureKit and IOKit parts (system audio, the lid, input transports, the wake lock) are
//! macOS-only (docs/adr/0003); iPhone and iPad record the microphone through their audio session.

#[cfg(target_os = "ios")]
pub mod audio_session;
mod capture;
#[cfg(target_os = "macos")]
pub(crate) mod core_audio;
mod echo;
mod level;
#[cfg(target_os = "macos")]
mod lid;
mod live;
mod mic_holder;
pub(crate) mod microphone;
mod mixdown;
#[cfg(target_os = "macos")]
mod output;
mod pause;
pub mod permissions;
mod recorder;
mod recovery;
mod resample;
#[cfg(target_os = "macos")]
mod system_audio;
#[cfg(target_os = "macos")]
mod tap_watch;
mod tracks;
#[cfg(target_os = "macos")]
mod transport;
#[cfg(target_os = "macos")]
mod wake_lock;

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use parking_lot::{Mutex, MutexGuard};
use serde::{Deserialize, Serialize};
use tokio::runtime::Handle;

pub use capture::CaptureState;
pub use echo::Signal;
pub use live::{LiveAudioSender, LiveChunk, get_echo_signals};
pub use mic_holder::MicHolder;
pub use tracks::MeetingSource;

use crate::events::Event;
use crate::library::ASSETS_DIR;
use crate::meetings::records::{MeetingCreateInput, MeetingStatus, list_meetings_with_status};
use crate::meetings::{self, MeetingId};
use crate::store::Store;
use crate::{Error, Result};
pub(crate) use capture::{POLL_INTERVAL, To16k};
pub(crate) use mic_holder::{Mic, MicHold, shared_mic};
use permissions::{PermissionKind, PermissionState};
use recorder::{Recorder, Sources};
use recovery::recover_recording;

/// The rate of every track and of the mixed recording.
const SAMPLE_RATE: u32 = 16_000;

/// A WAV read or write failure as core's error: an I/O failure stays one.
pub(crate) fn wav_error(error: hound::Error) -> Error {
    match error {
        hound::Error::IoError(error) => Error::Io(error),
        other => Error::Internal(other.to_string()),
    }
}

/// What a recording captures (an uploaded file is never captured).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CaptureSource {
    System,
    Microphone,
    SystemAndMicrophone,
}

impl CaptureSource {
    /// The permissions this source records with.
    pub fn list_needed_permissions(self) -> &'static [PermissionKind] {
        match self {
            CaptureSource::System => &[PermissionKind::SystemAudio],
            CaptureSource::Microphone => &[PermissionKind::Microphone],
            CaptureSource::SystemAndMicrophone => &[PermissionKind::Microphone, PermissionKind::SystemAudio],
        }
    }

    /// The name the meeting stores as its input source (the stored values predate this enum's serde names).
    fn stored_name(self) -> &'static str {
        match self {
            CaptureSource::System => "system",
            CaptureSource::Microphone => "microphone",
            CaptureSource::SystemAndMicrophone => "systemAndMicrophone",
        }
    }

    fn to_sources(self) -> Sources {
        Sources {
            microphone: self != CaptureSource::System,
            system: self != CaptureSource::Microphone,
        }
    }
}

/// What Record needs to create the meeting before capture starts.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RecordingOptions {
    pub source: CaptureSource,
    pub title: String,
    pub calendar_event_id: Option<String>,
    /// The calendar event as JSON, stored with the meeting.
    pub calendar_meta: Option<String>,
    /// The chosen speech model streams: the in-call audio goes out as short frames, not chunks.
    #[serde(default)]
    pub live_streaming: bool,
}

/// How Record went: started, or a permission is missing (not asked yet, or refused; no error tone).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum RecordingStart {
    Started {
        meeting_id: MeetingId,
    },
    MissingPermission {
        kind: PermissionKind,
        state: PermissionState,
    },
}

/// The running recording and the meeting it belongs to.
struct Active {
    meeting_id: MeetingId,
    recorder: Recorder,
    /// A call paused it (not the user), so the call's end may resume it; iPhone only.
    #[cfg_attr(not(target_os = "ios"), allow(dead_code))]
    paused_by_call: bool,
    /// Its in-call audio goes out as frames for a streaming speech model.
    live_streaming: bool,
    /// The microphone, until the recording stops.
    _mic: MicHold,
}

/// What the recorder is doing: the one source of truth for every view of the live recording.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RecorderState {
    Idle,
    Recording {
        meeting_id: MeetingId,
        /// Time captured so far, pauses excluded.
        recorded_ms: u64,
        paused: bool,
        /// The in-call audio goes out as frames (the speech model chosen at Record streams), not chunks.
        live_streaming: bool,
    },
}

impl RecorderState {
    fn read_state(active: Option<&Active>) -> Self {
        let Some(active) = active else {
            return Self::Idle;
        };
        let progress = active.recorder.measure_progress();
        Self::Recording {
            meeting_id: active.meeting_id.clone(),
            recorded_ms: u64::try_from(progress.recorded.as_millis()).unwrap_or(u64::MAX),
            paused: progress.paused,
            live_streaming: active.live_streaming,
        }
    }
}

static RECORDER: Mutex<Option<Active>> = parking_lot::const_mutex(None);

fn lock_recorder() -> MutexGuard<'static, Option<Active>> {
    RECORDER.lock()
}

/// Whether a recording is running; never waits, and a start or stop in progress counts as recording.
pub fn is_recording() -> bool {
    match RECORDER.try_lock() {
        Some(active) => active.is_some(),
        None => true,
    }
}

/// Whether a recording is capturing, for the quit and close prompts; a start or stop in progress counts.
#[cfg(target_os = "macos")]
pub fn is_capture_active() -> bool {
    is_recording()
}

/// Finishes a running recording's tracks on exit; the meeting stays `recording` until the next launch mixes it.
#[cfg(target_os = "macos")]
pub fn abandon_recording() {
    if let Some(active) = lock_recorder().take() {
        active.recorder.abandon();
    }
}

fn create_recordings_dir(app_data: &Path) -> Result<PathBuf> {
    let recordings = app_data.join(ASSETS_DIR);
    std::fs::create_dir_all(&recordings)?;
    Ok(recordings)
}

/// `rec_{epoch ms}_{8 hex}`, the meeting id and its recording's file stem.
fn create_meeting_id() -> MeetingId {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    MeetingId(format!(
        "rec_{}_{:08x}",
        now.as_millis(),
        now.subsec_nanos() ^ std::process::id()
    ))
}

/// Starts recording a new meeting; its caller has checked the permissions its source needs. `live`, when given,
/// receives each source's live chunks until the recording stops (then it closes).
pub async fn start_recording(
    store: &Store,
    options: RecordingOptions,
    live: Option<LiveAudioSender>,
) -> Result<MeetingId> {
    let mic = shared_mic().claim(MicHolder::Meeting)?;
    #[cfg(not(target_os = "macos"))]
    if options.source != CaptureSource::Microphone {
        return Err(Error::InvalidInput("this device records the microphone only".into()));
    }
    let store = store.clone();
    let runtime = Handle::current();
    tokio::task::spawn_blocking(move || start_capture(&store, &runtime, options, live, mic)).await?
}

/// Creates the meeting, then starts capture under the recorder lock; a refused capture removes the meeting.
fn start_capture(
    store: &Store,
    runtime: &Handle,
    options: RecordingOptions,
    live: Option<LiveAudioSender>,
    mic: MicHold,
) -> Result<MeetingId> {
    let mut active = lock_recorder();
    if let Some(previous) = active.take() {
        finish_recording(store, runtime, previous)?;
    }
    let meeting_id = create_meeting_id();
    let file_name = format!("{meeting_id}.wav");
    runtime.block_on(meetings::create_meeting(
        store,
        MeetingCreateInput {
            id: meeting_id.clone(),
            title: options.title,
            status: "recording".into(),
            input_source: Some(options.source.stored_name().into()),
            recording_filename: Some(file_name.clone()),
            calendar_event_id: options.calendar_event_id,
            calendar_meta: options.calendar_meta,
            created_at: None,
            transcript: None,
        },
    ))?;
    let output = create_recordings_dir(&store.paths().app_data)?.join(file_name);
    tracing::info!(output = %output.display(), "audio capture starting");
    let started = open_session().and_then(|()| {
        Recorder::start(
            meeting_id.as_str(),
            options.source.to_sources(),
            output,
            store.events().clone(),
            live,
            options.live_streaming,
        )
    });
    match started {
        Ok(started) => {
            *active = Some(Active {
                meeting_id: meeting_id.clone(),
                recorder: started,
                paused_by_call: false,
                live_streaming: options.live_streaming,
                _mic: mic,
            });
            store.events().send_event(Event::RecordingStarted {
                meeting_id: meeting_id.to_string(),
            });
            Ok(meeting_id)
        }
        Err(error) => {
            close_session();
            if let Err(cleanup) = runtime.block_on(meetings::delete_meeting(store, meeting_id.clone())) {
                tracing::error!(%cleanup, %meeting_id, "could not remove a meeting whose capture never started");
            }
            Err(error)
        }
    }
}

/// Stops the recording and returns its meeting id (`None` when none was running); the meeting becomes `captured`.
pub async fn stop_recording(store: &Store) -> Result<Option<MeetingId>> {
    let store = store.clone();
    let runtime = Handle::current();
    // The recorder stays held while stopping so nothing sees the tracks as abandoned.
    tokio::task::spawn_blocking(move || {
        let mut active = lock_recorder();
        active
            .take()
            .map(|running| finish_recording(&store, &runtime, running))
            .transpose()
    })
    .await?
}

/// Stops capture and records the outcome on the meeting: `captured`, or `failed` at `record`.
fn finish_recording(store: &Store, runtime: &Handle, active: Active) -> Result<MeetingId> {
    let Active {
        meeting_id, recorder, ..
    } = active;
    let (status, duration) = decide_outcome(recorder.stop());
    close_session();
    let label = status.status.clone();
    let saved = runtime.block_on(meetings::set_meeting_status(
        store,
        meeting_id.clone(),
        status,
        duration,
    ));
    // After the status is saved (or failed to save), so a page that reloads on it never reads the meeting as recording.
    store.events().send_event(Event::RecordingStopped {
        meeting_id: meeting_id.to_string(),
    });
    saved?;
    tracing::info!(%meeting_id, status = label, "audio capture stopped");
    Ok(meeting_id)
}

fn decide_outcome(mixed: Result<f64>) -> (MeetingStatus, Option<f64>) {
    match mixed {
        Ok(duration) => (MeetingStatus::at("captured"), Some(duration)),
        Err(error) => (MeetingStatus::failed("record", error.to_string()), None),
    }
}

/// The recorder's state; waits out a start or stop in progress, so it never reports a half-made recording.
pub async fn get_recorder_state() -> Result<RecorderState> {
    let state = tokio::task::spawn_blocking(|| RecorderState::read_state(lock_recorder().as_ref())).await?;
    Ok(state)
}

/// iPhone and iPad: hold the audio session for recording while a recording runs; the Mac has none. Meeting reminders
/// hold off meanwhile: they follow `RecordingStarted` / `RecordingStopped`, as the Mac's do.
#[cfg(target_os = "ios")]
fn open_session() -> Result<()> {
    audio_session::activate_session(audio_session::Use::Record)
}

#[cfg(not(target_os = "ios"))]
fn open_session() -> Result<()> {
    Ok(())
}

#[cfg(target_os = "ios")]
fn close_session() {
    audio_session::deactivate_session(audio_session::Use::Record);
}

#[cfg(not(target_os = "ios"))]
fn close_session() {}

/// iPhone and iPad: a call or Siri took the audio (`began`), or gave it back; only a pause the call made is undone.
#[cfg(target_os = "ios")]
fn interrupt_recording(store: &Store, runtime: &Handle, began: bool) {
    let store = store.clone();
    // Off the notification thread: a Stop holds the recorder lock through its mixdown.
    let _detached = runtime.spawn_blocking(move || {
        let changed = {
            let mut active = lock_recorder();
            let Some(active) = active.as_mut() else { return };
            if began && !active.recorder.measure_progress().paused {
                active.recorder.pause();
                active.paused_by_call = true;
            } else if !began && active.paused_by_call {
                active.paused_by_call = false;
                match open_session() {
                    Ok(()) => active.recorder.resume(),
                    Err(error) => {
                        tracing::warn!(%error, "could not take the audio session back after a call; staying paused")
                    }
                }
            }
            (active.meeting_id.to_string(), active.recorder.measure_progress().paused)
        };
        let (meeting_id, paused) = changed;
        store
            .events()
            .send_event(Event::RecordingPauseChanged { meeting_id, paused });
    });
}

/// iPhone and iPad: audio-session events reach the recorder (an interruption pauses and resumes it) and the microphone
/// (a route change or media-services reset reopens it), the way Core Audio listeners drive them on the Mac. Call once
/// at setup, from the async runtime.
#[cfg(target_os = "ios")]
pub fn watch_audio_session(store: &Store) {
    use audio_session::SessionEvent;
    let store = store.clone();
    let runtime = Handle::current();
    audio_session::observe_session(move |event| match event {
        SessionEvent::InterruptionBegan => interrupt_recording(&store, &runtime, true),
        SessionEvent::InterruptionEnded { should_resume } => {
            if should_resume {
                interrupt_recording(&store, &runtime, false);
            }
        }
        SessionEvent::RouteChanged => microphone::note_input_route_changed(),
        SessionEvent::MediaServicesReset => microphone::note_audio_service_restarted(),
    });
}

/// Pauses the running recording (the user, not a call, paused it).
pub async fn pause_recording(store: &Store) {
    let paused = lock_recorder().as_mut().map(|active| {
        active.paused_by_call = false;
        active.recorder.pause();
        active.meeting_id.to_string()
    });
    if let Some(meeting_id) = paused {
        store.events().send_event(Event::RecordingPauseChanged {
            meeting_id,
            paused: true,
        });
    }
}

/// Resumes a paused recording; on iPhone it first takes the audio session back (a call may have ended without it).
pub async fn resume_recording(store: &Store) -> Result<()> {
    let resumed = match lock_recorder().as_mut() {
        Some(active) => {
            open_session()?;
            active.paused_by_call = false;
            active.recorder.resume();
            Some(active.meeting_id.to_string())
        }
        None => None,
    };
    if let Some(meeting_id) = resumed {
        store.events().send_event(Event::RecordingPauseChanged {
            meeting_id,
            paused: false,
        });
    }
    Ok(())
}

/// At launch: mixes every meeting a quit or crash left `recording` (→ `captured`, or `failed`), and returns the meetings
/// left mid-transcription or mid-summary for the pipeline to resume.
pub async fn recover_recordings(store: &Store) -> Result<Vec<MeetingId>> {
    let store = store.clone();
    let runtime = Handle::current();
    tokio::task::spawn_blocking(move || {
        let active = lock_recorder();
        let running = active.as_ref().map(|current| current.meeting_id.clone());
        let recordings = create_recordings_dir(&store.paths().app_data)?;
        let left = store.read_now(|conn| list_meetings_with_status(conn, "recording"))?;
        for id in left {
            if Some(&id) == running.as_ref() {
                continue;
            }
            let (status, duration) = decide_outcome(recover_meeting_recording(&recordings, &id));
            runtime.block_on(meetings::set_meeting_status(&store, id, status, duration))?;
        }
        runtime.block_on(meetings::recover_interrupted_meetings(&store))
    })
    .await?
}

fn recover_meeting_recording(recordings: &Path, id: &MeetingId) -> Result<f64> {
    recover_recording(&recordings.join(id.as_str()), &recordings.join(format!("{id}.wav")))
}
