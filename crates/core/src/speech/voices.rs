//! Which engine speaks a Read Aloud id: the system's voices, a downloaded voice model, or a cloud model.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures::future::BoxFuture;

use super::{SYSTEM_VOICES, VoiceOption};
use crate::models::catalog::{self, Kind, LocalModel};
use crate::models::llama_server::START_TIMEOUT;
use crate::models::registry::keys::{ModelRef, parse_model_key};
use crate::{Error, Result};

/// A cloud model that speaks text; ai implements it over Rig (docs/adr/0009).
pub trait CloudVoice: Send + Sync {
    /// `text` spoken by `model` in `voice` (None: its default), as WAV bytes.
    fn speak<'a>(
        &'a self,
        model: &'a ModelRef,
        text: &'a str,
        voice: Option<&'a str>,
    ) -> BoxFuture<'a, Result<Vec<u8>>>;
    /// The voices `model` speaks in, its default first: Roci's own list, or those in `fetched`, its company's.
    fn list_voices(&self, model: &ModelRef, fetched: Vec<VoiceOption>) -> Vec<VoiceOption>;
    /// Whether `provider` can be asked for its voices.
    fn has_voice_list(&self, provider: &str) -> bool;
    /// Every voice `provider` lists for the user's key.
    fn fetch_voices<'a>(&'a self, provider: &'a str) -> BoxFuture<'a, Result<Vec<VoiceOption>>>;
}

/// The engine behind a saved Read Aloud id.
pub(super) enum VoiceEngine {
    System,
    Local(&'static LocalModel),
    Cloud(ModelRef),
}

impl VoiceEngine {
    /// `macos` is the system's voices, a `provider::model` key a cloud model, any other id a downloaded voice model.
    pub(super) fn find(engine: &str) -> Result<Self> {
        if engine == SYSTEM_VOICES {
            return Ok(VoiceEngine::System);
        }
        match parse_model_key(engine) {
            Some(model) => Ok(VoiceEngine::Cloud(model)),
            None => catalog::find_model_of_kind(engine, Kind::Voice).map(VoiceEngine::Local),
        }
    }

    /// The model's name for a voice's label; None for the system's voices.
    pub(super) fn model_name(&self) -> Option<&str> {
        match self {
            VoiceEngine::System => None,
            VoiceEngine::Local(model) => Some(model.name),
            VoiceEngine::Cloud(model) => Some(&model.model),
        }
    }
}

/// Who waits for the sound: a listener, or a file being saved.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SpokenFor {
    Listener,
    File,
}

/// A listener's wait for one whole sound: what LiveKit gives its ElevenLabs voice (`total=30`).
const ANSWER_WAIT: Duration = Duration::from_secs(30);
/// A downloaded voice may have its server to start and its model to load first: the server's own limit, then a wait.
const LOAD_WAIT: Duration = START_TIMEOUT.saturating_add(ANSWER_WAIT);
/// Nobody listens to a file being saved: the minute the Mac voices always had, now every voice's.
const FILE_WAIT: Duration = Duration::from_secs(60);
/// Characters said in a second at an ordinary pace, about 150 words a minute.
const SAID_PER_SECOND: f64 = 15.0;
/// The slowest voice measured on llama.cpp here (Indic-Speak on an M1, 0.29 of real time) takes 3.4 times its sound's length.
const SLOWEST_LOCAL: f64 = 4.0;

/// How long `engine` may take over `text`: its wait to begin, then time in step with how long the words take to say.
pub(super) fn find_time_limit(engine: &VoiceEngine, text: &str, spoken_for: SpokenFor) -> Duration {
    let (wait, pace) = match engine {
        VoiceEngine::Local(_) => (LOAD_WAIT, SLOWEST_LOCAL),
        // Slower than speech, and the listener hears gaps.
        VoiceEngine::System | VoiceEngine::Cloud(_) => (ANSWER_WAIT, 1.0),
    };
    let wait = if spoken_for == SpokenFor::File { FILE_WAIT } else { wait };
    wait + Duration::from_secs_f64(text.chars().count() as f64 / SAID_PER_SECOND * pace)
}

/// When a system voice steps in for the chosen one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Backup {
    /// Never: the voice itself is what was asked for (a sample of it).
    Never,
    /// When it is down or doesn't answer; what the user can put right (a key, a deleted voice) comes back as its error.
    WhenDown,
    /// Whatever went wrong: a conversation must go on.
    Always,
}

impl Backup {
    fn covers(self, error: &Error) -> bool {
        match self {
            Backup::Never => false,
            Backup::WhenDown => !matches!(
                error,
                Error::SetupRequired { .. }
                    | Error::Refused(_)
                    | Error::NotFound(_)
                    | Error::InvalidInput(_)
                    | Error::Cancelled
            ),
            Backup::Always => true,
        }
    }
}

/// The voice one reading or conversation speaks in: the chosen one, and from the moment it fails a system voice.
pub struct ReadingVoice {
    engine: String,
    voice: Option<String>,
    backup: Backup,
    has_changed: AtomicBool,
}

impl ReadingVoice {
    /// `engine` as saved; one that is gone fails when it is asked to speak, like any other.
    pub fn new(engine: &str, voice: Option<String>, backup: Backup) -> Self {
        Self {
            engine: engine.to_string(),
            voice,
            backup,
            has_changed: AtomicBool::new(false),
        }
    }

    /// The chosen voice failed: a system voice speaks from here on.
    pub fn has_changed(&self) -> bool {
        self.has_changed.load(Ordering::Acquire)
    }

    /// The engine and voice to speak in now. A voice id is its own engine's, so the backup has the system's default.
    pub(super) fn choose(&self) -> Result<(VoiceEngine, Option<&str>)> {
        if self.has_changed() {
            return Ok((VoiceEngine::System, None));
        }
        Ok((VoiceEngine::find(&self.engine)?, self.voice.as_deref()))
    }

    /// The voice failed with `error`: whether a system voice steps in, which it then does to the end.
    pub(super) fn change(&self, error: &Error) -> bool {
        // The system's default is what steps in, so nothing stands behind it.
        let is_backup = self.is_system() && (self.voice.is_none() || self.has_changed());
        let steps_in = self.backup.covers(error) && !is_backup;
        if steps_in {
            self.has_changed.store(true, Ordering::Release);
        }
        steps_in
    }

    pub(super) fn is_system(&self) -> bool {
        self.engine == SYSTEM_VOICES || self.has_changed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // T1: a dead voice is tried again for every sentence, or a wrong key is hidden behind another voice.
    #[test]
    fn a_failed_voice_is_replaced_for_good_only_when_its_backup_covers_the_failure() {
        let chosen = |backup| ReadingVoice::new("openai::tts-2", Some("coral".into()), backup);
        let silent = Error::Unavailable("no sound".into());
        let wrong_key = Error::Refused("the key".into());
        let voice = chosen(Backup::WhenDown);
        assert!(matches!(voice.choose(), Ok((VoiceEngine::Cloud(_), Some("coral")))));
        assert!(!voice.change(&wrong_key) && !voice.has_changed());
        assert!(voice.change(&silent) && voice.has_changed());
        assert!(matches!(voice.choose(), Ok((VoiceEngine::System, None))));
        assert!(!voice.change(&silent), "nothing stands behind the backup");
        let crashed = Error::Internal("llama-server 500".into());
        assert!(
            chosen(Backup::WhenDown).change(&crashed),
            "a downloaded voice that broke"
        );
        assert!(chosen(Backup::Always).change(&wrong_key));
        assert!(!chosen(Backup::Never).change(&silent));
        let of_system = |voice: Option<&str>| ReadingVoice::new(SYSTEM_VOICES, voice.map(Into::into), Backup::Always);
        let deleted = Error::NotFound("the voice".into());
        assert!(of_system(Some("samantha")).change(&deleted), "a conversation goes on");
        assert!(!of_system(None).change(&deleted));
    }

    // A slow voice that works is cut off, or a dead one is waited on as long as a file.
    #[test]
    fn a_voices_time_is_in_step_with_its_words() {
        let seconds = |engine: &str, characters: usize, spoken_for| {
            let engine = VoiceEngine::find(engine).unwrap();
            find_time_limit(&engine, &"a".repeat(characters), spoken_for).as_secs()
        };
        use SpokenFor::{File, Listener};
        assert_eq!(seconds("openai::tts-2", 60, Listener), 34);
        assert_eq!(seconds(SYSTEM_VOICES, 600, Listener), 70);
        assert_eq!(seconds("soprano", 60, Listener), 76);
        assert_eq!(seconds(SYSTEM_VOICES, 60, File), 64);
    }

    // T1: a cloud voice key is read as a downloaded model (or the reverse), so Read Aloud speaks with the wrong engine.
    #[test]
    fn an_engine_id_names_the_system_a_cloud_model_or_a_downloaded_voice() {
        assert!(matches!(VoiceEngine::find(SYSTEM_VOICES), Ok(VoiceEngine::System)));
        let cloud = VoiceEngine::find("openai::gpt-4o-mini-tts").unwrap();
        assert!(matches!(&cloud, VoiceEngine::Cloud(m) if *m == ModelRef::new("openai", "gpt-4o-mini-tts")));
        assert!(matches!(VoiceEngine::find("soprano"), Ok(VoiceEngine::Local(m)) if m.id == "soprano"));
        assert!(VoiceEngine::find("no-such-voice").is_err());
    }
}
