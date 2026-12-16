//! Cloud audio through Rig: core's `CloudVoice` and `CloudTranscriber` on each provider's own Rig client.

use futures::future::BoxFuture;
use rig_core::transcription::{TranscriptionRequest, TranscriptionRequestBuilder};
use roci_core::models::ModelsDev;
use roci_core::models::registry::credentials::resolve_media_model;
use roci_core::models::registry::keys::ModelRef;
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::models::usage::{UsageCall, log_usage};
use roci_core::settings::default_models::ModelChoiceJob;
use roci_core::speech::{CloudVoice, VoiceOption, measure_wav_seconds};
use roci_core::store::Store;
use roci_core::transcription::adapters::CloudTranscriber;

use super::{MediaClient, ProviderType, gemini, get_provider_type, openai, read_settings_and_providers, to_ai_error};
use crate::Result;

/// The name a part is sent under: its extension tells the provider it is WAV.
const PART_FILE_NAME: &str = "part.wav";
/// The usage category of what a cloud voice speaks.
const READ_ALOUD_USAGE: &str = "readAloud";

/// A transcription request for one WAV part: its language when told, and the prompt the model reads first.
fn make_transcription_request(wav: Vec<u8>, language: Option<&str>, prompt: Option<String>) -> TranscriptionRequest {
    let mut request = TranscriptionRequestBuilder::new(wav).filename(PART_FILE_NAME.to_owned());
    if let Some(language) = language {
        request = request.language(language.to_owned());
    }
    if let Some(prompt) = prompt {
        request = request.prompt(prompt);
    }
    request.build()
}

/// Whether a provider's speech model reads the vocabulary's terms as a prompt; the others refuse or ignore one.
pub fn takes_terms(model: &ModelRef) -> bool {
    let documented = matches!(
        get_provider_type(&model.provider),
        ProviderType::Openai | ProviderType::Groq | ProviderType::Gemini
    );
    // OpenAI's speaker-labelling model rejects a prompt.
    documented && !model.model.contains("diarize")
}

/// Rig's own instruction to Gemini says "translate", so every request says not to.
const GEMINI_INSTRUCTION: &str =
    "Write down the words exactly as spoken, each in the language it is said in. Do not translate.";

/// What `model` reads before the audio: an instruction and the terms for Gemini; the bare terms for Whisper-style prompts.
fn make_transcription_prompt(model: &ModelRef, terms: Option<&str>) -> Option<String> {
    let terms = terms.filter(|_| takes_terms(model));
    if get_provider_type(&model.provider) != ProviderType::Gemini {
        return terms.map(str::to_owned);
    }
    let spelled = terms.map(|terms| format!(" Names and terms that may be said, spelled this way: {terms}"));
    Some(format!("{GEMINI_INSTRUCTION}{}", spelled.unwrap_or_default()))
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
        let client = MediaClient::of(&resolved)?;
        let wav = client
            .speech(&resolved.model_id)
            .call(client.speech_request(text, &voice))
            .await
            .map_err(to_ai_error)?
            .audio;
        self.record_spoken(model, &wav).await;
        Ok(wav)
    }

    async fn transcribe_wav(
        &self,
        model: &ModelRef,
        wav: Vec<u8>,
        language: Option<&str>,
        terms: Option<&str>,
    ) -> Result<String> {
        let resolved = self.resolve(model, ModelChoiceJob::Transcription).await?;
        let reply = MediaClient::of(&resolved)?
            .transcription(&resolved.model_id)
            .call(make_transcription_request(
                wav,
                language,
                make_transcription_prompt(model, terms),
            ))
            .await
            .map_err(to_ai_error)?;
        Ok(reply.text)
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
        language: Option<&'a str>,
        terms: Option<&'a str>,
    ) -> BoxFuture<'a, roci_core::Result<String>> {
        Box::pin(async move {
            self.transcribe_wav(model, wav, language, terms)
                .await
                .map_err(Into::into)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terms_reach_only_models_that_read_a_prompt() {
        let prompt =
            |provider, model| make_transcription_prompt(&ModelRef::new(provider, model), Some("Roci, Ottobit"));
        assert_eq!(prompt("openai", "whisper-1").as_deref(), Some("Roci, Ottobit"));
        assert!(prompt("gemini", "gemini-flash").unwrap().ends_with(": Roci, Ottobit"));
        let gemini = make_transcription_prompt(&ModelRef::new("gemini", "gemini-flash"), None);
        assert_eq!(gemini.as_deref(), Some(GEMINI_INSTRUCTION));
        assert_eq!(prompt("openai", "gpt-4o-transcribe-diarize"), None);
        assert_eq!(prompt("mistral", "voxtral-mini"), None);
    }
}
