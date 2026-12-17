//! One adapter per engine, each taking one 16 kHz mono WAV part and returning its text and segments: the on-device
//! transcribe.cpp engine, Hex, Apple speech through `AppleSpeech`, and a provider's model through `CloudTranscriber`.
//! Each failure reads as what the user can do about it, since it is what a failed meeting shows.

use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;

use futures::future::BoxFuture;

use super::Transcription;
use super::apple::{AppleSpeech, prepare_apple_speech, transcribe_with_apple_speech};
use super::audio::encode_wav;
use super::catalog::{CHOOSE_SPEECH_MODEL, CHOOSE_TRANSCRIPTION, HEX_PROVIDER, SpeechAdapter, find_speech_adapter};
use super::hex::{describe_hex_error, find_default_hex_model};
use super::language::{
    SpeechLanguage, choose_apple_language, choose_cloud_language, choose_hex_language, choose_on_device_language,
};
use super::pipeline::PartRule;
use super::types::{SpeechSelection, TranscriptResult};
use super::vad::SpeechSpan;
use super::vocabulary::{build_cloud_prompt, is_prompt_echo, respell_result};
use crate::integrations::hex::transcribe_with_hex;
use crate::models::catalog::find_model;
use crate::models::catalog::{Kind, find_model_of_kind};
use crate::models::registry::keys::ModelRef;
use crate::models::usage::{UsageCall, log_usage};
use crate::models::{LANGUAGE, ModelId, ModelsDev};
use crate::settings::personalization::SpeechScript;
use crate::store::Store;
use crate::{Error, Paths, Result};

/// What this device is called in messages.
const DEVICE_NAME: &str = if cfg!(target_os = "macos") { "Mac" } else { "device" };
/// Where Apple speech is set up (Settings › Providers › On this device).
const APPLE_SPEECH_SETTINGS: &str = "Settings › Providers › On this device";
/// Why a provider's model can't transcribe in a build without one (the CLI, tests).
const NO_CLOUD_TRANSCRIPTION: &str = "Providers' speech models aren't available here";

/// A provider's speech-to-text model; ai implements it over Rig (docs/adr/0009).
pub trait CloudTranscriber: Send + Sync {
    /// One WAV part's text, spoken in `language` (ISO 639-1; None: the model tells) with `terms` that may be said.
    fn transcribe<'a>(
        &'a self,
        model: &'a ModelRef,
        wav: Vec<u8>,
        language: Option<&'a str>,
        terms: Option<&'a str>,
    ) -> BoxFuture<'a, Result<String>>;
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

/// What a transcription run needs: speech detection, one part's transcription, and the usage log. `SpeechJob` is the
/// real one; tests give their own.
pub trait SpeechRunner: Send + Sync {
    /// The chosen model, as a transcript and its usage row name it.
    fn selection(&self) -> &SpeechSelection;
    /// How its audio is cut into parts.
    fn part_rule(&self) -> PartRule;
    /// The speech spans in 16 kHz mono `samples`; a failure means "transcribe everything".
    fn find_speech(&self, samples: &[f32]) -> impl Future<Output = Result<Vec<SpeechSpan>>> + Send;
    /// One WAV part → its text and segments (relative to the part's start).
    fn transcribe_part(&self, wav: Vec<u8>) -> impl Future<Output = Result<TranscriptResult>> + Send;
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
    })
}

impl SpeechJob {
    pub fn model(&self) -> &str {
        &self.model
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

    /// One part through a provider's model; an answer that only reads the terms back is silence.
    async fn transcribe_in_cloud(&self, wav: Vec<u8>) -> Result<TranscriptResult> {
        let cloud = self
            .engines
            .cloud
            .as_ref()
            .ok_or_else(|| Error::Unavailable(NO_CLOUD_TRANSCRIPTION.into()))?;
        let model = ModelRef::new(&self.selection.provider, &self.model);
        let terms = build_cloud_prompt();
        let text = cloud
            .transcribe(&model, wav, self.language.language.as_deref(), terms.as_deref())
            .await?;
        if terms.is_some_and(|terms| is_prompt_echo(&text, &terms)) {
            return Ok(TranscriptResult::default());
        }
        Ok(TranscriptResult::from_text(&text))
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
            PartRule::of_one_language(self.adapter.part_seconds())
        }
    }

    async fn find_speech(&self, samples: &[f32]) -> Result<Vec<SpeechSpan>> {
        let wav = encode_wav(samples)?;
        self.engines.transcription.find_speech_spans(&self.paths, &wav).await
    }

    async fn transcribe_part(&self, wav: Vec<u8>) -> Result<TranscriptResult> {
        let result = match self.adapter {
            SpeechAdapter::OnDevice => self
                .engines
                .transcription
                .transcribe_audio(&self.paths, &ModelId(self.model.clone()), &self.language, &wav)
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
            SpeechAdapter::Cloud => self.transcribe_in_cloud(wav).await,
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
    match error {
        Error::NotFound(message) if message.ends_with("isn't downloaded") => Error::NotFound(format!(
            "{model} isn't downloaded. Download it in Settings › Default Models."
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
    use crate::transcription::catalog::CLOUD_PART_SECONDS;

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

    // Several languages spoken: an on-device model gets short parts and tells them apart; a provider's is told none.
    #[tokio::test]
    async fn several_languages_cut_on_device_audio_short() {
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
        assert_eq!(cloud.language, SpeechLanguage::default());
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
