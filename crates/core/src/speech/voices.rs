//! Which engine speaks a Read Aloud id: the system's voices, a downloaded voice model, or a cloud model.

use futures::future::BoxFuture;

use super::text::MAX_CHUNK_CHARS;
use super::{SYSTEM_VOICES, VoiceOption};
use crate::Result;
use crate::models::catalog::{self, Kind, LocalModel};
use crate::models::registry::keys::{ModelRef, parse_model_key};

/// What a cloud voice speaks per request, in characters: fewer, longer requests.
const CLOUD_CHUNK_CHARS: usize = 2_000;

/// A cloud model that speaks text; ai implements it over Rig (docs/adr/0009).
pub trait CloudVoice: Send + Sync {
    /// `text` spoken by `model` in `voice` (None: its default), as WAV bytes.
    fn speak<'a>(&'a self, model: &'a ModelRef, text: &'a str, voice: Option<&'a str>) -> BoxFuture<'a, Result<Vec<u8>>>;
    /// The voices `model` speaks in, its default first.
    fn list_voices(&self, model: &ModelRef) -> Vec<VoiceOption>;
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

    /// The most characters one spoken chunk holds.
    pub(super) fn chunk_chars(&self) -> usize {
        match self {
            VoiceEngine::Cloud(_) => CLOUD_CHUNK_CHARS,
            VoiceEngine::System | VoiceEngine::Local(_) => MAX_CHUNK_CHARS,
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

#[cfg(test)]
mod tests {
    use super::*;

    // T1: a cloud voice key is read as a downloaded model (or the reverse), so Read Aloud speaks with the wrong engine.
    #[test]
    fn an_engine_id_names_the_system_a_cloud_model_or_a_downloaded_voice() {
        assert!(matches!(VoiceEngine::find(SYSTEM_VOICES), Ok(VoiceEngine::System)));
        let cloud = VoiceEngine::find("openai::gpt-4o-mini-tts").unwrap();
        assert!(matches!(&cloud, VoiceEngine::Cloud(m) if *m == ModelRef::new("openai", "gpt-4o-mini-tts")));
        assert_eq!(cloud.chunk_chars(), CLOUD_CHUNK_CHARS);
        assert!(matches!(VoiceEngine::find("soprano"), Ok(VoiceEngine::Local(m)) if m.id == "soprano"));
        assert!(VoiceEngine::find("no-such-voice").is_err());
    }
}
