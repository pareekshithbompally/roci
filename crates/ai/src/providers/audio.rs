//! Cloud audio through Rig: core's `CloudVoice` and `CloudTranscriber` on each provider's own Rig client.

use futures::future::BoxFuture;
use rig_core::audio_generation::AudioGenerationRequestBuilder;
use rig_core::transcription::{TranscriptionRequest, TranscriptionRequestBuilder};
use serde_json::json;
use roci_core::models::ModelsDev;
use roci_core::models::registry::credentials::resolve_media_model;
use roci_core::models::registry::keys::ModelRef;
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::models::usage::{UsageCall, log_usage};
use roci_core::settings::default_models::ModelChoiceJob;
use roci_core::speech::{CloudVoice, VoiceOption, measure_wav_seconds};
use roci_core::store::Store;
use roci_core::transcription::adapters::CloudTranscriber;

use super::{
    ProviderType, gemini, get_provider_type, make_wire_client, openai, read_settings_and_providers, to_ai_error,
};
use crate::Result;

/// The name a part is sent under: its extension tells the provider it is WAV.
const PART_FILE_NAME: &str = "part.wav";
/// The usage category of what a cloud voice speaks.
const READ_ALOUD_USAGE: &str = "readAloud";

/// A transcription request for one WAV part spoken in `language`.
pub(super) fn make_transcription_request(wav: Vec<u8>, language: &str) -> TranscriptionRequest {
    TranscriptionRequestBuilder::new(wav)
        .filename(PART_FILE_NAME.to_owned())
        .language(language.to_owned())
        .build()
}

/// `text` spoken in `voice` through the provider's OpenAI-wire client, asked for WAV so its length can be measured.
async fn speak_on_wire(resolved: &ResolvedModel, text: &str, voice: &str) -> Result<Vec<u8>> {
    let request = AudioGenerationRequestBuilder::new(text, voice)
        .additional_params(json!({ "response_format": "wav" }))
        .build();
    let reply = make_wire_client(resolved)?
        .audio_generation(resolved.model_id.clone())
        .call(request)
        .await
        .map_err(to_ai_error)?;
    Ok(reply.audio)
}

/// One WAV part's text through the provider's OpenAI-wire client.
async fn transcribe_on_wire(resolved: &ResolvedModel, wav: Vec<u8>, language: &str) -> Result<String> {
    let reply = make_wire_client(resolved)?
        .transcription(resolved.model_id.clone())
        .call(make_transcription_request(wav, language))
        .await
        .map_err(to_ai_error)?;
    Ok(reply.text)
}

/// Cloud voices and transcription over the saved providers. Cheap to clone.
#[derive(Clone)]
pub struct CloudAudio {
    pub store: Store,
    pub models_dev: ModelsDev,
}

impl CloudAudio {
    /// `model` with its key, or `SetupRequired` naming `job`'s step.
    async fn resolve(&self, model: &ModelRef, job: ModelChoiceJob) -> Result<ResolvedModel> {
        let (_, providers) = read_settings_and_providers(&self.store).await?;
        Ok(resolve_media_model(model, &providers, job)?)
    }

    /// `text` in `voice` (None: the model's first listed voice, else the provider's default).
    async fn speak_text(&self, model: &ModelRef, text: &str, voice: Option<&str>) -> Result<Vec<u8>> {
        let resolved = self.resolve(model, ModelChoiceJob::ReadAloud).await?;
        let voice = voice
            .map(str::to_owned)
            .or_else(|| self.list_voices(model).into_iter().next().map(|v| v.id))
            .unwrap_or_default();
        let wav = match get_provider_type(&resolved.provider) {
            ProviderType::Gemini => gemini::generate_speech(&resolved, text, &voice).await?,
            _ => speak_on_wire(&resolved, text, &voice).await?,
        };
        self.record_spoken(model, &wav).await;
        Ok(wav)
    }

    async fn transcribe_wav(&self, model: &ModelRef, wav: Vec<u8>, language: &str) -> Result<String> {
        let resolved = self.resolve(model, ModelChoiceJob::Transcription).await?;
        match get_provider_type(&resolved.provider) {
            ProviderType::Gemini => gemini::transcribe_audio(&resolved, wav, language).await,
            _ => transcribe_on_wire(&resolved, wav, language).await,
        }
    }

    /// Records how long the spoken audio plays; audio that can't be measured is logged and the read goes on.
    async fn record_spoken(&self, model: &ModelRef, wav: &[u8]) {
        let Some(seconds) = measure_wav_seconds(wav) else {
            return tracing::error!("speech usage not recorded: the audio isn't WAV");
        };
        let call = UsageCall {
            category: READ_ALOUD_USAGE.into(),
            provider: Some(model.provider.clone()),
            model: Some(model.model.clone()),
            audio_seconds: Some(seconds),
            ..UsageCall::default()
        };
        log_usage(&self.store, &self.models_dev, call).await;
    }
}

impl CloudVoice for CloudAudio {
    fn speak<'a>(
        &'a self,
        model: &'a ModelRef,
        text: &'a str,
        voice: Option<&'a str>,
    ) -> BoxFuture<'a, roci_core::Result<Vec<u8>>> {
        Box::pin(async move { self.speak_text(model, text, voice).await.map_err(Into::into) })
    }

    fn list_voices(&self, model: &ModelRef) -> Vec<VoiceOption> {
        let voices: &[&str] = match get_provider_type(&model.provider) {
            ProviderType::Openai => openai::VOICES,
            ProviderType::Gemini => gemini::VOICES,
            _ => &[],
        };
        voices
            .iter()
            .map(|voice| VoiceOption {
                id: (*voice).to_owned(),
                name: (*voice).to_owned(),
                detail: None,
            })
            .collect()
    }
}

impl CloudTranscriber for CloudAudio {
    fn transcribe<'a>(
        &'a self,
        model: &'a ModelRef,
        wav: Vec<u8>,
        language: &'a str,
    ) -> BoxFuture<'a, roci_core::Result<String>> {
        Box::pin(async move { self.transcribe_wav(model, wav, language).await.map_err(Into::into) })
    }
}
