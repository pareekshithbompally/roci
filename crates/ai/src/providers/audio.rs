//! Cloud audio through Rig: core's `CloudVoice` on each provider's `Speaker`, and `CloudTranscriber` on its `Transcriber`.

use futures::future::BoxFuture;
use rig_core::error::ProviderError;
use roci_core::models::ModelsDev;
use roci_core::models::registry::credentials::resolve_media_model;
use roci_core::models::registry::keys::ModelRef;
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::models::usage::{UsageCall, log_usage};
use roci_core::settings::default_models::ModelChoiceJob;
use roci_core::speech::{CloudVoice, VoiceOption, join_wavs, measure_wav_seconds, text::cut_at_spaces};
use roci_core::store::Store;
use roci_core::transcription::adapters::{CloudProfile, CloudSession, CloudTranscriber, PartRequest, SessionRequest};
use roci_core::transcription::types::TranscriptResult;

use super::live::LiveSession;
use super::speaker::get_speaker;
use super::transcriber::{get_speech_profile, get_transcriber};
use super::{read_settings_and_providers, to_ai_error};
use crate::{Error, Result};

/// The usage category of what a cloud voice speaks.
const READ_ALOUD_USAGE: &str = "readAloud";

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
        let speaker = get_speaker(&model.provider);
        let asked = speaker.create_model(&resolved)?;
        let mut wavs = Vec::new();
        let parts = speaker.max_characters().map(|most| cut_at_spaces(text, most));
        for part in parts.unwrap_or_else(|| vec![text.to_owned()]) {
            let request = speaker.make_speech_request(&part, &voice);
            wavs.push(asked.call(request).await.map_err(to_audio_error)?.audio);
        }
        let wav = join_wavs(wavs)?;
        self.record_spoken(model, &wav).await;
        Ok(wav)
    }

    async fn transcribe_part(&self, model: &ModelRef, part: PartRequest) -> Result<TranscriptResult> {
        let resolved = self.resolve(model, ModelChoiceJob::Transcription).await?;
        get_transcriber(&model.provider).transcribe(&resolved, part).await
    }

    async fn open_live_session(&self, model: &ModelRef, request: SessionRequest) -> Result<Box<dyn CloudSession>> {
        let resolved = self.resolve(model, ModelChoiceJob::Transcription).await?;
        let setup = get_transcriber(&model.provider).make_live_setup(&resolved, request)?;
        Ok(Box::new(LiveSession::open(setup).await?))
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
        get_speaker(&model.provider).list_voices(&model.model)
    }
}

impl CloudTranscriber for CloudAudio {
    fn describe(&self, model: &ModelRef) -> CloudProfile {
        get_speech_profile(model)
    }

    fn transcribe<'a>(
        &'a self,
        model: &'a ModelRef,
        request: PartRequest,
    ) -> BoxFuture<'a, roci_core::Result<TranscriptResult>> {
        Box::pin(async move { self.transcribe_part(model, request).await.map_err(Into::into) })
    }

    fn open_session<'a>(
        &'a self,
        model: &'a ModelRef,
        request: SessionRequest,
    ) -> BoxFuture<'a, roci_core::Result<Box<dyn CloudSession>>> {
        Box::pin(async move { self.open_live_session(model, request).await.map_err(Into::into) })
    }
}

/// Why hearing or speaking failed: a provider that is down is unavailable for now, not refusing.
pub(crate) fn to_audio_error(error: ProviderError) -> Error {
    let is_down = error
        .provider_response_status()
        .is_some_and(|status| status.is_server_error());
    match to_ai_error(error) {
        Error::Provider(reason) if is_down => Error::Core(roci_core::Error::Unavailable(reason)),
        other => other,
    }
}
