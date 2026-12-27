//! One adapter per engine, each taking one 16 kHz mono WAV part and returning its text and segments.

use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use futures::future::BoxFuture;

use super::apple::{AppleSpeech, prepare_apple_speech, transcribe_with_apple_speech};
use super::audio::encode_wav;
use super::catalog::{
    CHOOSE_SPEECH_MODEL, CHOOSE_TRANSCRIPTION, CLOUD_PART_SECONDS, HEX_PROVIDER, LOCAL_PART_SECONDS, SpeechAdapter,
    find_speech_adapter, require_speech_selection,
};
use super::hex::{describe_hex_error, find_default_hex_model};
use super::language::{
    SpeechLanguage, choose_apple_language, choose_cloud_language, choose_hex_language, choose_on_device_language,
};
use super::pipeline::PartRule;
use super::types::{SpeechSelection, TranscriptResult};
use super::vad::SpeechSpan;
use super::vocabulary::{Hints, cut_cloud_terms, list_terms, respell_result};
use super::{LiveText, Transcription};
use crate::integrations::hex::transcribe_with_hex;
use crate::models::catalog::{Kind, TermsUse, find_model, find_model_of_kind};
use crate::models::registry::keys::{ModelRef, make_model_key};
use crate::models::usage::{UsageCall, log_usage};
use crate::models::{LANGUAGE, ModelId, ModelsDev, storage};
use crate::settings::personalization::{Personalization, SpeechScript, read_personalization};
use crate::settings::values::read_setting_values;
use crate::store::Store;
use crate::{Error, Paths, Result};

/// What this device is called in messages.
const DEVICE_NAME: &str = if cfg!(target_os = "macos") { "Mac" } else { "device" };
/// Where Apple speech is set up (Settings › Providers › On this device).
const APPLE_SPEECH_SETTINGS: &str = if cfg!(target_os = "macos") {
    "Settings › Providers › On this device"
} else {
    "Settings › Dictation"
};
/// Why a provider's model can't transcribe in a build without one (the CLI, tests).
const NO_CLOUD_TRANSCRIPTION: &str = "Providers' speech models aren't available here";

/// One part for a provider's model: its audio and all that is known about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartRequest {
    /// 16 kHz mono WAV.
    pub wav: Vec<u8>,
    /// The languages it may be in (ISO 639-1); empty: the model tells.
    pub languages: Vec<String>,
    /// Names and terms that may be said.
    pub terms: Vec<String>,
}

/// What a provider's live session is told before any audio, as `PartRequest` tells a part.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionRequest {
    pub languages: Vec<String>,
    pub terms: Vec<String>,
}

/// How a provider's model is best used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CloudProfile {
    pub terms: TermsUse,
    /// The longest part it transcribes in full.
    pub part_seconds: usize,
    /// It keeps up with a recording's live parts; else the transcript is written at Stop.
    pub goes_live: bool,
    /// How long one live session with it may last; None: it doesn't stream.
    pub session_limit: Option<Duration>,
}

/// A live session with a provider's model: audio goes in as it comes, and each turn's words settle once it ends. Dropping it closes it.
pub trait CloudSession: Send + Sync {
    /// Sends 16 kHz mono audio.
    fn feed(&self, pcm: &[f32]) -> Result<()>;
    /// The text so far; each turn's words begin with a space.
    fn read_text(&self) -> LiveText;
    /// The speech fed so far is one turn: its final words are due.
    fn end_turn(&self) -> Result<()>;
    /// Waits for every ended turn → their final words.
    fn finish(&self) -> BoxFuture<'_, Result<String>>;
}

/// A provider's speech-to-text model; ai implements it over Rig (docs/adr/0009).
pub trait CloudTranscriber: Send + Sync {
    /// How `model` is best used.
    fn describe(&self, model: &ModelRef) -> CloudProfile;
    /// What `model` heard in one part, timed from the part's start when the model gives times.
    fn transcribe<'a>(&'a self, model: &'a ModelRef, request: PartRequest) -> BoxFuture<'a, Result<TranscriptResult>>;
    /// Opens a live session with `model`; refused when its profile has no `session_limit`.
    fn open_session<'a>(
        &'a self,
        model: &'a ModelRef,
        request: SessionRequest,
    ) -> BoxFuture<'a, Result<Box<dyn CloudSession>>>;
}

/// The engines transcription can run on. Cheap to clone.
#[derive(Clone)]
pub struct SpeechEngines {
    pub transcription: Transcription,
    /// The Mac app's Apple speech; None where there is none (the CLI, tests).
    pub apple_speech: Option<Arc<dyn AppleSpeech>>,
    /// The user's Application Support folder, where Hex keeps its files.
    pub hex_data_dir: PathBuf,
    /// Prices usage rows.
    pub models_dev: ModelsDev,
    /// Providers' models; None where there are none (the CLI, tests).
    pub cloud: Option<Arc<dyn CloudTranscriber>>,
}

impl std::fmt::Debug for SpeechEngines {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SpeechEngines")
            .field("apple_speech", &self.apple_speech.is_some())
            .field("hex_data_dir", &self.hex_data_dir)
            .field("cloud", &self.cloud.is_some())
            .finish_non_exhaustive()
    }
}

/// What a transcription run needs: speech detection, one part's transcription, and the usage log.
pub trait SpeechRunner: Send + Sync {
    /// The chosen model, as a transcript and its usage row name it.
    fn selection(&self) -> &SpeechSelection;
    /// How its audio is cut into parts.
    fn part_rule(&self) -> PartRule;
    /// The speech spans in 16 kHz mono `samples`; a failure means "transcribe everything".
    fn find_speech(&self, samples: &[f32]) -> impl Future<Output = Result<Vec<SpeechSpan>>> + Send;
    /// The languages the user speaks, as Settings has them; empty: not known.
    fn list_spoken_languages(&self) -> &[String];
    /// The vocabulary's terms when the engine reads them as text, so it may read them back; else none.
    fn list_prompted_terms(&self) -> Vec<String>;
    /// One WAV part → what was heard (segments relative to its start); a decode stopped early still answers with it.
    fn transcribe_part(&self, wav: Vec<u8>, hints: Hints) -> impl Future<Output = Result<TranscriptResult>> + Send;
    /// Records `audio_seconds` heard for `session_id` as a transcription usage row; a failure is only logged.
    fn record_usage(
        &self,
        store: &Store,
        session_id: Option<String>,
        audio_seconds: f64,
    ) -> impl Future<Output = ()> + Send;
}

/// One speech model ready to run: its engine, the model, and what it is told about the language. Cheap to clone.
#[derive(Clone, Debug)]
pub struct SpeechJob {
    pub(super) engines: SpeechEngines,
    pub(super) paths: Paths,
    pub(super) selection: SpeechSelection,
    pub(super) adapter: SpeechAdapter,
    pub(super) model: String,
    pub(super) language: SpeechLanguage,
    /// Every language the user speaks, though the model may be told fewer.
    spoken: Vec<String>,
    /// Who and what this run is likely to hear, beside the vocabulary.
    names: Vec<String>,
}

/// The chosen speech model, and Personalization for the languages and script; refused when none is chosen, its engine is off or it isn't downloaded.
pub async fn read_speech_choice(store: &Store) -> Result<(SpeechSelection, Personalization)> {
    let settings = store.read_blocking(read_setting_values).await?;
    let selection = require_speech_selection(&settings)?;
    require_installed_model(store.paths(), &selection)?;
    Ok((selection, read_personalization(&settings)))
}

/// Refuses an on-device model whose files aren't all here; the other engines keep their own.
fn require_installed_model(paths: &Paths, selection: &SpeechSelection) -> Result<()> {
    if find_speech_adapter(selection) != Some(SpeechAdapter::OnDevice) {
        return Ok(());
    }
    find_model_of_kind(&selection.model, Kind::Speech)
        .and_then(|model| storage::get_installed_path(paths, model, model.main_file()))
        .map_err(|error| describe_on_device_error(error, &selection.model))?;
    Ok(())
}

/// The engine and model for `selection`, told the languages `spoken`: `SetupRequired` when no model is chosen, or it needs a language.
pub async fn prepare_speech_job(
    engines: &SpeechEngines,
    paths: &Paths,
    selection: &SpeechSelection,
    spoken: &[String],
    script: SpeechScript,
) -> Result<SpeechJob> {
    let adapter = find_speech_adapter(selection)
        .ok_or_else(|| Error::setup_required(CHOOSE_TRANSCRIPTION, CHOOSE_SPEECH_MODEL))?;
    let model = if selection.model.is_empty() && selection.provider == HEX_PROVIDER {
        find_default_hex_model(&engines.hex_data_dir).await?
    } else {
        selection.model.clone()
    };
    if model.is_empty() {
        return Err(Error::setup_required(CHOOSE_TRANSCRIPTION, CHOOSE_SPEECH_MODEL));
    }
    let language = match adapter {
        SpeechAdapter::OnDevice => {
            let local = find_model_of_kind(&model, Kind::Speech).map_err(|e| describe_on_device_error(e, &model))?;
            choose_on_device_language(local, spoken, script)?
        }
        SpeechAdapter::AppleSpeech => {
            SpeechLanguage::told(choose_apple_language(engines.apple_speech.as_ref(), spoken).await)
        }
        SpeechAdapter::Hex => choose_hex_language(spoken),
        SpeechAdapter::Cloud => choose_cloud_language(spoken),
    };
    Ok(SpeechJob {
        engines: engines.clone(),
        paths: paths.clone(),
        selection: selection.clone(),
        adapter,
        model,
        language,
        spoken: spoken.to_vec(),
        names: Vec::new(),
    })
}

impl SpeechJob {
    /// The same job, told the `names` its audio is likely to hold.
    pub fn with_names(self, names: Vec<String>) -> Self {
        Self { names, ..self }
    }

    /// The terms a part is sent with: none when they are withheld.
    fn list_hinted_terms(&self, hints: Hints) -> Vec<String> {
        match hints {
            Hints::Given => list_terms(&self.names),
            Hints::Withheld => Vec::new(),
        }
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    /// Its model's key, as settings and kept rows name it.
    pub fn make_key(&self) -> String {
        make_model_key(&self.cloud_model())
    }

    /// Whether it transcribes a recording while it runs.
    pub fn goes_live(&self) -> bool {
        self.read_cloud_profile().is_none_or(|profile| profile.goes_live)
    }

    /// Gets the model ready ahead of its first run: loaded on device, or downloaded by Apple.
    pub async fn warm_model(&self) -> Result<()> {
        match self.adapter {
            SpeechAdapter::OnDevice => {
                let model = ModelId(self.model.clone());
                self.engines.transcription.warm_model(&self.paths, &model).await
            }
            SpeechAdapter::AppleSpeech => {
                prepare_apple_speech(self.engines.apple_speech.as_ref(), self.told_language()).await
            }
            SpeechAdapter::Hex | SpeechAdapter::Cloud => Ok(()),
        }
    }

    /// The language Apple speech runs in, which it is always told.
    pub(super) fn told_language(&self) -> &str {
        self.language.language.as_deref().unwrap_or(LANGUAGE)
    }

    fn cloud_model(&self) -> ModelRef {
        ModelRef::new(&self.selection.provider, &self.model)
    }

    /// How long one live session with the provider's model may last; None when it doesn't stream.
    pub(super) fn read_session_limit(&self) -> Option<Duration> {
        self.read_cloud_profile()?.session_limit
    }

    /// The provider's model's profile; None for the other engines.
    fn read_cloud_profile(&self) -> Option<CloudProfile> {
        let cloud = self
            .engines
            .cloud
            .as_ref()
            .filter(|_| self.adapter == SpeechAdapter::Cloud)?;
        Some(cloud.describe(&self.cloud_model()))
    }

    /// How the model takes the vocabulary.
    fn read_terms_use(&self) -> TermsUse {
        match self.adapter {
            SpeechAdapter::OnDevice => find_model(&self.model).map_or(TermsUse::Corrected, |model| model.speech.terms),
            SpeechAdapter::Cloud => self
                .read_cloud_profile()
                .map_or(TermsUse::Corrected, |profile| profile.terms),
            SpeechAdapter::Hex | SpeechAdapter::AppleSpeech => TermsUse::Corrected,
        }
    }

    fn get_cloud(&self) -> Result<&Arc<dyn CloudTranscriber>> {
        let cloud = self.engines.cloud.as_ref();
        cloud.ok_or_else(|| Error::Unavailable(NO_CLOUD_TRANSCRIPTION.into()))
    }

    /// Opens a live session with the provider's model, told the languages and terms a part is.
    pub(super) async fn open_cloud_session(&self) -> Result<Box<dyn CloudSession>> {
        let request = SessionRequest {
            languages: self.language.list_expected(),
            terms: cut_cloud_terms(self.list_hinted_terms(Hints::Given)),
        };
        self.get_cloud()?.open_session(&self.cloud_model(), request).await
    }

    async fn transcribe_in_cloud(&self, wav: Vec<u8>, hints: Hints) -> Result<TranscriptResult> {
        let request = PartRequest {
            wav,
            languages: self.language.list_expected(),
            terms: cut_cloud_terms(self.list_hinted_terms(hints)),
        };
        self.get_cloud()?.transcribe(&self.cloud_model(), request).await
    }
}

impl SpeechRunner for SpeechJob {
    fn selection(&self) -> &SpeechSelection {
        &self.selection
    }

    fn part_rule(&self) -> PartRule {
        let on_device = self.adapter == SpeechAdapter::OnDevice;
        if on_device
            && find_model(&self.model).is_ok_and(|model| model.speech.detects_among)
            && self.language.is_mixed()
        {
            PartRule::MIXED_LANGUAGES
        } else if on_device && self.language.language.is_none() {
            PartRule::DETECTED_LANGUAGE
        } else {
            let cloud = self.read_cloud_profile().map(|profile| profile.part_seconds);
            PartRule::of_one_language(match self.adapter {
                SpeechAdapter::Cloud => cloud.unwrap_or(CLOUD_PART_SECONDS),
                SpeechAdapter::Hex | SpeechAdapter::AppleSpeech | SpeechAdapter::OnDevice => LOCAL_PART_SECONDS,
            })
        }
    }

    fn list_spoken_languages(&self) -> &[String] {
        &self.spoken
    }

    fn list_prompted_terms(&self) -> Vec<String> {
        match self.read_terms_use() {
            TermsUse::Prompted => list_terms(&self.names),
            TermsUse::Boosted | TermsUse::Corrected => Vec::new(),
        }
    }

    async fn find_speech(&self, samples: &[f32]) -> Result<Vec<SpeechSpan>> {
        let wav = encode_wav(samples)?;
        self.engines.transcription.find_speech_spans(&self.paths, &wav).await
    }

    async fn transcribe_part(&self, wav: Vec<u8>, hints: Hints) -> Result<TranscriptResult> {
        let result = match self.adapter {
            SpeechAdapter::OnDevice => self
                .engines
                .transcription
                .transcribe_audio(
                    &self.paths,
                    &ModelId(self.model.clone()),
                    &self.language,
                    &wav,
                    self.list_hinted_terms(hints),
                )
                .await
                .map(TranscriptResult::from_timed)
                .map_err(|error| describe_on_device_error(error, &self.model)),
            SpeechAdapter::Hex => transcribe_with_hex(
                &self.engines.hex_data_dir,
                &wav,
                &self.model,
                self.language.language.as_deref(),
            )
            .await
            .map(|text| TranscriptResult::from_text(&text))
            .map_err(|error| describe_hex_error(error, &self.model)),
            SpeechAdapter::AppleSpeech => {
                transcribe_with_apple_speech(self.engines.apple_speech.as_ref(), &wav, self.told_language())
                    .await
                    .map(TranscriptResult::from_timed)
                    .map_err(describe_apple_speech_error)
            }
            SpeechAdapter::Cloud => self.transcribe_in_cloud(wav, hints).await,
        };
        result.map(respell_result)
    }

    async fn record_usage(&self, store: &Store, session_id: Option<String>, audio_seconds: f64) {
        let call = UsageCall {
            category: "transcription".into(),
            session_id,
            provider: Some(self.selection.provider.clone()),
            model: Some(self.selection.model.clone()),
            audio_seconds: Some(audio_seconds),
            ..UsageCall::default()
        };
        log_usage(store, &self.engines.models_dev, call).await;
    }
}

/// An on-device failure as the user reads it, keeping its kind.
pub(super) fn describe_on_device_error(error: Error, model: &str) -> Error {
    let name = find_model(model).map_or(model, |known| known.name);
    match error {
        Error::NotFound(message) if message.ends_with("isn't downloaded") => Error::NotFound(format!(
            "{name} isn't downloaded. Download it in Settings › Default Models."
        )),
        Error::NotFound(message) if message.ends_with("hasn't finished downloading") => Error::NotFound(format!(
            "{name} hasn't finished downloading. See it in Settings › Default Models."
        )),
        Error::NotFound(message) if message.starts_with("unknown model") => Error::setup_required(
            CHOOSE_TRANSCRIPTION,
            "Choose a speech model in Settings › Default Models.",
        ),
        Error::Internal(detail) | Error::InvalidInput(detail) | Error::Unavailable(detail) => Error::Internal(format!(
            "Couldn't transcribe this audio on this {DEVICE_NAME} ({detail})."
        )),
        other => other,
    }
}

/// An Apple speech failure (as `apple`'s conversion words it) as the user reads it, keeping its kind.
pub(super) fn describe_apple_speech_error(error: Error) -> Error {
    match error {
        Error::Unavailable(message) if message == "Speech Recognition is off for this app" => Error::Unavailable(
            format!("Speech Recognition is off for this app. Allow it in {APPLE_SPEECH_SETTINGS}."),
        ),
        Error::Unavailable(message) if message == "Apple speech timed out" => {
            Error::Unavailable("Apple speech couldn't transcribe this audio (timeout).".into())
        }
        Error::NotFound(message) if message.contains("Apple speech model") => Error::NotFound(format!(
            "The Apple speech model isn't downloaded. Download it in {APPLE_SPEECH_SETTINGS}."
        )),
        Error::InvalidInput(message) if message == "Apple speech doesn't support this language" => {
            Error::InvalidInput("Apple speech doesn't support this language.".into())
        }
        Error::Internal(detail) => Error::Internal(format!("Apple speech couldn't transcribe this audio ({detail}).")),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcription::apple::AppleSpeechError;

    #[test]
    fn on_device_failures_say_what_to_do() {
        let error = describe_on_device_error(
            Error::NotFound("the model parakeet isn't downloaded".into()),
            "parakeet",
        );
        assert!(
            error
                .to_string()
                .ends_with("parakeet isn't downloaded. Download it in Settings › Default Models.")
        );
        assert!(matches!(
            describe_on_device_error(Error::Cancelled, "parakeet"),
            Error::Cancelled
        ));
    }

    // T3: a voice conversation opens on a model still downloading, then ends itself.
    #[test]
    fn a_model_not_all_here_is_refused_before_anything_opens() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths {
            app_data: dir.path().to_path_buf(),
            ..test_paths()
        };
        let whisper = SpeechSelection::new("on-device", "whisper-small");
        let refuse = || require_installed_model(&paths, &whisper).unwrap_err().to_string();
        assert!(refuse().contains("Whisper Small isn't downloaded"), "{}", refuse());

        let model = find_model("whisper-small").unwrap();
        let part = storage::get_part_path(&paths, model, model.main_file());
        std::fs::create_dir_all(part.parent().unwrap()).unwrap();
        std::fs::write(&part, b"half").unwrap();
        assert!(
            refuse().contains("Whisper Small hasn't finished downloading"),
            "{}",
            refuse()
        );

        let cloud = SpeechSelection::new("mistral", "voxtral-mini-latest");
        assert!(require_installed_model(&paths, &cloud).is_ok());
    }

    #[test]
    fn a_denied_speech_recognition_is_a_readable_error() {
        let error = describe_apple_speech_error(AppleSpeechError::NotAuthorized.into());
        assert_eq!(
            error.to_string(),
            "unavailable: Speech Recognition is off for this app. Allow it in Settings › Providers › On this device."
        );
        let error = describe_apple_speech_error(AppleSpeechError::ModelNotReady.into());
        assert!(error.to_string().contains("The Apple speech model isn't downloaded."));
    }

    // T3: a provider's speech model is refused, or an empty choice runs instead of naming the setup step.
    #[tokio::test]
    async fn a_providers_model_runs_on_the_cloud_adapter_and_no_model_is_a_setup_step() {
        let job = prepare_speech_job(
            &test_engines(),
            &test_paths(),
            &SpeechSelection::new("openai", "whisper-1"),
            &["en-IN".to_string()],
            SpeechScript::Mixed,
        )
        .await
        .unwrap();
        assert_eq!(
            (job.adapter, &job.language),
            (SpeechAdapter::Cloud, &SpeechLanguage::told("en"))
        );
        let error = prepare_speech_job(
            &test_engines(),
            &test_paths(),
            &SpeechSelection::new("on-device", ""),
            &[],
            SpeechScript::Mixed,
        )
        .await
        .unwrap_err();
        assert!(matches!(error, Error::SetupRequired { .. }));
    }

    // Several languages spoken: an on-device model gets short parts; a provider's is told them all, in parts of its own length.
    #[tokio::test]
    async fn several_languages_reach_every_engine() {
        let spoken = ["hi".to_string(), "te".to_string()];
        let (engines, paths) = (test_engines(), test_paths());
        let prepare = |selection| {
            let (engines, paths, spoken) = (&engines, &paths, &spoken);
            async move { prepare_speech_job(engines, paths, &selection, spoken, SpeechScript::Mixed).await }
        };
        let indic = SpeechSelection::new("on-device", "indic-transcribe-flex");
        let indic = prepare(indic).await.unwrap();
        assert_eq!(indic.part_rule(), PartRule::MIXED_LANGUAGES);
        let whisper = prepare(SpeechSelection::new("on-device", "whisper-small"))
            .await
            .unwrap();
        assert_eq!(whisper.part_rule(), PartRule::DETECTED_LANGUAGE);
        let cloud = prepare(SpeechSelection::new("openai", "whisper-1")).await.unwrap();
        assert_eq!(cloud.language.list_expected(), ["hi", "te"]);
        assert_eq!(cloud.part_rule(), PartRule::of_one_language(CLOUD_PART_SECONDS));
    }

    pub(crate) fn test_paths() -> Paths {
        let root = std::env::temp_dir().join("transcription-tests");
        Paths {
            app_data: root.clone(),
            database: root.join("db.sqlite"),
            resources: root.join("resources"),
            logs: root.join("logs"),
            downloads: root.join("downloads"),
            llama_server: None,
        }
    }

    pub(crate) fn test_engines() -> SpeechEngines {
        let events = crate::events::Events::new();
        SpeechEngines {
            transcription: Transcription::default(),
            apple_speech: None,
            hex_data_dir: std::env::temp_dir().join("no-hex-here"),
            models_dev: ModelsDev::new(&test_paths(), events),
            cloud: None,
        }
    }
}
