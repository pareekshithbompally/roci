//! Settings › General: tool activity, model icons, the capture source.

use serde::{Deserialize, Serialize};

use super::keys::{SettingKey, read_object, read_scalar};
use super::patch::Patch;
use super::values::{SettingValues, get_value};
use crate::recording::CaptureSource;
use crate::{Error, Result};

/// The most imports processed at once.
pub const MAX_IMPORTS_AT_ONCE: u32 = 5;
/// The old app's `maxConcurrent` while imports run one at a time (`IMPORT_CONFIG.jobProcessing.defaultMaxConcurrent`).
const DEFAULT_MAX_CONCURRENT: u32 = 2;
/// The recording check's choices: minutes with nothing heard before it asks (Off is none).
pub const SILENCE_CHECK_OPTIONS: [u8; 4] = [1, 2, 5, 10];
/// Minutes the recording check waits for an answer before it stops the recording and saves it for later.
pub const SILENCE_ANSWER_MINUTES: u8 = 2;
/// The recording check's minutes until one is chosen.
const DEFAULT_SILENCE_CHECK_MINUTES: u8 = 5;
/// How Off is stored (unset reads as the default).
const SILENCE_CHECK_OFF: u8 = 0;

/// When a recording is transcribed: one choice over `liveTranscription` and `autoTranscribe`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transcribe {
    /// While recording (an in-call transcript), then from it when it stops.
    Live,
    /// As soon as it stops.
    After,
    /// Only when asked.
    #[default]
    Manual,
}

impl Transcribe {
    /// The choice the two stored switches make.
    pub fn from_switches(live: bool, auto: bool) -> Transcribe {
        match (live, auto) {
            (true, _) => Transcribe::Live,
            (false, true) => Transcribe::After,
            (false, false) => Transcribe::Manual,
        }
    }

    /// An in-call transcript is made while recording.
    pub fn is_live(self) -> bool {
        self == Transcribe::Live
    }

    /// A recording is transcribed once it stops.
    pub fn transcribes_on_stop(self) -> bool {
        self != Transcribe::Manual
    }
}

/// How imports run, as stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JobMode {
    #[default]
    Sequential,
    Parallel,
}

/// `jobProcessing` as the old app stored it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct JobProcessing {
    pub mode: JobMode,
    pub max_concurrent: u32,
}

impl Default for JobProcessing {
    fn default() -> Self {
        JobProcessing {
            mode: JobMode::Sequential,
            max_concurrent: DEFAULT_MAX_CONCURRENT,
        }
    }
}

impl JobProcessing {
    /// Imports processed at once: one while sequential, else `maxConcurrent` within 1…5.
    pub fn imports_at_once(&self) -> u32 {
        match self.mode {
            JobMode::Sequential => 1,
            JobMode::Parallel => self.max_concurrent.clamp(1, MAX_IMPORTS_AT_ONCE),
        }
    }
}

/// Settings › General, read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GeneralSettings {
    pub hide_tool_calls: bool,
    pub show_model_avatars: bool,
    /// The new chat page has no suggestion cards, and nothing is read for them.
    pub hide_start_cards: bool,
    /// What Record captures when the caller doesn't say.
    pub capture_source: CaptureSource,
    pub transcribe: Transcribe,
    pub job_processing: JobProcessing,
    /// Document search reorders its passages with the reranker (Refine results): one more model, a little slower.
    pub refine_search: bool,
    /// Minutes with nothing heard before the recording check asks; None is Off.
    pub silence_check_minutes: Option<u8>,
    /// The first-run setup was finished or skipped (`onboarding.completed`).
    pub onboarded: bool,
}

impl GeneralSettings {
    pub fn imports_at_once(&self) -> u32 {
        self.job_processing.imports_at_once()
    }
}

/// One change to Settings › General.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneralChange {
    SetHideToolCalls(bool),
    SetShowModelAvatars(bool),
    SetHideStartCards(bool),
    SetCaptureSource(CaptureSource),
    /// Writes both stored switches.
    SetTranscribe(Transcribe),
    /// 1 runs imports one at a time; 2…5 in parallel.
    SetImportsAtOnce(u32),
    SetRefineSearch(bool),
    /// One of `SILENCE_CHECK_OPTIONS`, or None for Off.
    SetSilenceCheckMinutes(Option<u8>),
    /// First-run setup finished or skipped (false runs it again).
    SetOnboarded(bool),
}

impl GeneralChange {
    pub fn to_patches(self) -> Result<Vec<Patch>> {
        Ok(match self {
            GeneralChange::SetHideToolCalls(on) => vec![Patch::set(SettingKey::HideToolCalls, on)],
            GeneralChange::SetShowModelAvatars(on) => vec![Patch::set(SettingKey::ShowModelAvatars, on)],
            GeneralChange::SetHideStartCards(on) => vec![Patch::set(SettingKey::HideStartCards, on)],
            GeneralChange::SetRefineSearch(on) => vec![Patch::set(SettingKey::RefineSearch, on)],
            GeneralChange::SetOnboarded(done) => vec![Patch::set_at(SettingKey::Onboarding, &["completed"], done)],
            GeneralChange::SetSilenceCheckMinutes(minutes) => {
                if minutes.is_some_and(|minutes| !SILENCE_CHECK_OPTIONS.contains(&minutes)) {
                    return Err(Error::InvalidInput(format!(
                        "the recording check must be off or one of {SILENCE_CHECK_OPTIONS:?} minutes"
                    )));
                }
                vec![Patch::set(
                    SettingKey::SilenceCheckMinutes,
                    minutes.unwrap_or(SILENCE_CHECK_OFF),
                )]
            }
            GeneralChange::SetCaptureSource(source) => {
                vec![Patch::set(
                    SettingKey::DefaultAudioSource,
                    stored_capture_source(source),
                )]
            }
            GeneralChange::SetTranscribe(when) => vec![
                Patch::set(SettingKey::LiveTranscription, when.is_live()),
                Patch::set(SettingKey::AutoTranscribe, when.transcribes_on_stop()),
            ],
            GeneralChange::SetImportsAtOnce(count) => {
                if !(1..=MAX_IMPORTS_AT_ONCE).contains(&count) {
                    return Err(Error::InvalidInput(format!(
                        "imports at once must be 1 to {MAX_IMPORTS_AT_ONCE}, not {count}"
                    )));
                }
                let key = SettingKey::JobProcessing;
                if count == 1 {
                    vec![Patch::set_at(key, &["mode"], JobMode::Sequential)]
                } else {
                    vec![
                        Patch::set_at(key, &["mode"], JobMode::Parallel),
                        Patch::set_at(key, &["maxConcurrent"], count),
                    ]
                }
            }
        })
    }
}

/// Settings › General from the saved settings, each unset or unreadable one at the old app's default.
pub fn read_general(settings: &SettingValues) -> GeneralSettings {
    let flag = |key| read_scalar::<bool>(get_value(settings, key)).unwrap_or(false);
    GeneralSettings {
        hide_tool_calls: flag(SettingKey::HideToolCalls),
        show_model_avatars: flag(SettingKey::ShowModelAvatars),
        hide_start_cards: flag(SettingKey::HideStartCards),
        capture_source: read_capture_source(settings),
        transcribe: Transcribe::from_switches(flag(SettingKey::LiveTranscription), flag(SettingKey::AutoTranscribe)),
        job_processing: read_object(get_value(settings, SettingKey::JobProcessing)),
        refine_search: flag(SettingKey::RefineSearch),
        silence_check_minutes: read_silence_check(settings),
        onboarded: read_onboarding(settings).completed,
    }
}

/// The recording check's minutes as stored: unset is the default, 0 is Off.
fn read_silence_check(settings: &SettingValues) -> Option<u8> {
    match read_scalar::<u8>(get_value(settings, SettingKey::SilenceCheckMinutes)) {
        Some(SILENCE_CHECK_OFF) => None,
        Some(minutes) => Some(minutes),
        None => Some(DEFAULT_SILENCE_CHECK_MINUTES),
    }
}

/// The capture source as the old app stored it (`systemAndMicrophone`, the default).
fn read_capture_source(settings: &SettingValues) -> CaptureSource {
    match read_scalar::<String>(get_value(settings, SettingKey::DefaultAudioSource)).as_deref() {
        Some("microphone") => CaptureSource::Microphone,
        Some("system") => CaptureSource::System,
        _ => CaptureSource::SystemAndMicrophone,
    }
}

fn stored_capture_source(source: CaptureSource) -> &'static str {
    match source {
        CaptureSource::Microphone => "microphone",
        CaptureSource::System => "system",
        CaptureSource::SystemAndMicrophone => "systemAndMicrophone",
    }
}

/// The first-run flow's state (`onboarding`), as stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Onboarding {
    pub completed: bool,
}

pub fn read_onboarding(settings: &SettingValues) -> Onboarding {
    read_object(get_value(settings, SettingKey::Onboarding))
}

/// Haptics (iPhone and iPad; hidden on the Mac): on unless turned off.
pub fn read_haptics(settings: &SettingValues) -> bool {
    read_scalar(get_value(settings, SettingKey::Haptics)).unwrap_or(true)
}
