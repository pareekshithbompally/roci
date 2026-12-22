//! Cloud audio through Rig: core's `CloudVoice` and `CloudTranscriber` on each provider's own Rig client.

use futures::future::BoxFuture;
use rig_core::error::ProviderError;
use rig_core::http_client::multipart::Part;
use rig_core::http_client::{Bytes, HttpClientExt, LazyBody, MultipartForm, Request, Response};
use rig_core::transcription::{TranscriptionRequest, TranscriptionRequestBuilder, TranscriptionResponse};
use rig_reqwest::ReqwestClient;
use roci_core::models::ModelsDev;
use roci_core::models::catalog::TermsUse;
use roci_core::models::registry::credentials::resolve_media_model;
use roci_core::models::registry::keys::ModelRef;
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::models::usage::{UsageCall, log_usage};
use roci_core::settings::default_models::ModelChoiceJob;
use roci_core::speech::{CloudVoice, VoiceOption, measure_wav_seconds};
use roci_core::store::Store;
use roci_core::transcription::adapters::{CloudProfile, CloudSession, CloudTranscriber, PartRequest, SessionRequest};
use roci_core::transcription::catalog::CLOUD_PART_SECONDS;
use roci_core::transcription::{Timed, TimedText, types::TranscriptResult};
use serde_json::Value;

use super::live::{LiveSession, LiveSetup};
use super::{
    MediaClient, ProviderType, assemblyai, deepgram, elevenlabs, gemini, get_provider_type, groq, mistral, openai,
    read_settings_and_providers, to_ai_error,
};
use crate::{Error, Result};

/// The name a part is sent under: its extension tells the provider it is WAV.
pub(crate) const PART_FILE_NAME: &str = "part.wav";
/// The usage category of what a cloud voice speaks.
const READ_ALOUD_USAGE: &str = "readAloud";

/// How one provider's speech models are used. Each provider's file says only where its own differ from this.
pub(crate) trait Transcriber: Sync {
    /// How `model_id` is best used: one that isn't documented to read terms isn't given them.
    fn describe(&self, _model_id: &str) -> CloudProfile {
        CloudProfile {
            terms: TermsUse::Corrected,
            part_seconds: CLOUD_PART_SECONDS,
            goes_live: true,
            session_limit: None,
        }
    }

    /// The part as the provider's upload takes it.
    fn make_request(&self, model_id: &str, part: PartRequest) -> TranscriptionRequest {
        make_upload(self.describe(model_id), part)
    }

    /// What the model heard in one part.
    fn transcribe<'a>(
        &'a self,
        resolved: &'a ResolvedModel,
        part: PartRequest,
    ) -> BoxFuture<'a, Result<TranscriptResult>> {
        let model_id = &resolved.model_id;
        Box::pin(send_upload(resolved, model_id, self.make_request(model_id, part)))
    }

    /// A live session's setup, for a model whose profile has a `session_limit`.
    fn make_live_setup(&self, resolved: &ResolvedModel, _request: SessionRequest) -> Result<LiveSetup> {
        Err(Error::InvalidInput(format!("{} doesn't stream.", resolved.model_id)))
    }
}

/// Uploads one part on the OpenAI wire → what `model_id` heard.
pub(crate) async fn send_upload(
    resolved: &ResolvedModel,
    model_id: &str,
    request: TranscriptionRequest,
) -> Result<TranscriptResult> {
    let MediaClient::Wire(client) = MediaClient::of(resolved)? else {
        return Err(Error::InvalidInput(format!("{} takes no upload.", resolved.provider)));
    };
    let reply = client
        .transcription(model_id)
        .call(request)
        .await
        .map_err(to_part_error)?;
    Ok(read_reply(reply))
}

/// The upload most providers take: the language when only one is spoken, and the terms as a prompt when they are read.
pub(crate) fn make_upload(profile: CloudProfile, part: PartRequest) -> TranscriptionRequest {
    let mut request = TranscriptionRequestBuilder::new(part.wav).filename(PART_FILE_NAME.to_owned());
    if let [only] = part.languages.as_slice() {
        request = request.language(only.clone());
    }
    if profile.terms == TermsUse::Prompted && !part.terms.is_empty() {
        request = request.prompt(part.terms.join(", "));
    }
    request.build()
}

/// Sends an upload Rig has no wire for, through Rig's own transport → the provider's reply.
pub(crate) async fn send_audio(request: Request<Bytes>) -> Result<Value> {
    read_json(ReqwestClient::default().send(request).await).await
}

/// `send_audio` for a provider that takes a form.
pub(crate) async fn send_form(request: Request<MultipartForm>) -> Result<Value> {
    read_json(ReqwestClient::default().send_multipart(request).await).await
}

async fn read_json(reply: rig_core::http_client::Result<Response<LazyBody>>) -> Result<Value> {
    let to_error = |error| to_part_error(ProviderError::from_transport_error(error));
    let body = reply.map_err(to_error)?.into_body().await.map_err(to_error)?;
    serde_json::from_slice(&body).map_err(|error| Error::InvalidOutput(error.to_string()))
}

/// The part's audio as a form's `name` field.
pub(crate) fn make_wav_part(name: &str, wav: Vec<u8>) -> Result<Part> {
    let wav_type = "audio/wav"
        .parse()
        .map_err(|_| Error::InvalidInput("audio/wav isn't a media type".into()))?;
    Ok(Part::bytes(name, wav).filename(PART_FILE_NAME).content_type(wav_type))
}

/// How many terms a provider takes, and how many characters in each and in all.
pub(crate) struct TermLimit {
    pub(crate) count: usize,
    pub(crate) each: usize,
    pub(crate) total: usize,
}

/// The first terms that fit `limit`: past it a provider refuses the whole request.
pub(crate) fn fit_terms(terms: Vec<String>, limit: &TermLimit) -> Vec<String> {
    let mut room = limit.total;
    let fits = |term: &String| {
        let length = term.chars().count();
        let fits = length <= limit.each && length <= room;
        room -= if fits { length } else { 0 };
        fits
    };
    terms.into_iter().filter(fits).take(limit.count).collect()
}

/// A provider with nothing of its own to say.
struct PlainTranscriber;

impl Transcriber for PlainTranscriber {}

pub(crate) fn get_transcriber(provider: &str) -> &'static dyn Transcriber {
    match get_provider_type(provider) {
        ProviderType::Openai => &openai::Speech,
        ProviderType::Groq => &groq::Speech,
        ProviderType::Gemini => &gemini::Speech,
        ProviderType::Mistral => &mistral::Speech,
        ProviderType::Deepgram => &deepgram::Speech,
        ProviderType::AssemblyAi => &assemblyai::Speech,
        ProviderType::ElevenLabs => &elevenlabs::Speech,
        _ => &PlainTranscriber,
    }
}

/// How a provider's speech model is best used.
pub fn get_speech_profile(model: &ModelRef) -> CloudProfile {
    get_transcriber(&model.provider).describe(&model.model)
}

/// A part's failure: a provider that is down is unavailable for now, not refusing.
pub(crate) fn to_part_error(error: ProviderError) -> Error {
    let is_down = error
        .provider_response_status()
        .is_some_and(|status| status.is_server_error());
    match to_ai_error(error) {
        Error::Provider(reason) if is_down => Error::Core(roci_core::Error::Unavailable(reason)),
        other => other,
    }
}

/// What Rig read from the provider's reply; one without times is its text alone.
fn read_reply(reply: TranscriptionResponse) -> TranscriptResult {
    if reply.segments.is_empty() {
        return TranscriptResult::from_text(&reply.text);
    }
    let segments = reply.segments.into_iter().map(|segment| TimedText {
        text: segment.text.trim().to_owned(),
        start: segment.start,
        end: segment.end,
    });
    let words = reply.words.into_iter().map(|word| TimedText {
        text: word.word.trim().to_owned(),
        start: word.start,
        end: word.end,
    });
    TranscriptResult::from_timed(Timed {
        segments: segments.collect(),
        words: words.collect(),
    })
}

/// `text` with its words' times, from a provider that gives them.
pub(crate) fn make_timed(text: &str, words: Vec<TimedText>) -> TranscriptResult {
    let (Some(first), Some(last)) = (words.first(), words.last()) else {
        return TranscriptResult::from_text(text);
    };
    let segments = vec![TimedText {
        text: text.trim().to_owned(),
        start: first.start,
        end: last.end,
    }];
    TranscriptResult::from_timed(Timed { segments, words })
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // A provider's model is sent a field it refuses, or never hears the terms and languages it takes.
    #[test]
    fn each_model_is_sent_only_the_fields_it_takes() {
        let send = |provider, model, languages: &[&str]| {
            let part = PartRequest {
                wav: vec![],
                languages: languages.iter().map(|code| (*code).to_owned()).collect(),
                terms: vec!["Roci".into(), "a <b>".into()],
            };
            let request = get_transcriber(provider).make_request(model, part);
            (request.prompt, request.language, request.additional_params)
        };
        let terms = || Some("Roci, a <b>".to_owned());
        assert_eq!(
            send("groq", "whisper-large-v3", &["hi"]),
            (terms(), Some("hi".into()), None)
        );
        assert_eq!(send("openai", "whisper-1", &["hi", "en"]), (terms(), None, None));
        assert_eq!(send("openai", "gpt-4o-transcribe-diarize", &[]), (None, None, None));
        assert_eq!(send("mistral", "voxtral-mini", &[]), (None, None, None));
        let listed = json!({ "keywords": ["Roci"], "languages": ["hi", "en"] });
        assert_eq!(
            send("openai", "gpt-transcribe", &["hi", "en"]),
            (None, None, Some(listed))
        );
        assert_eq!(
            send("openai", "gpt-transcribe", &[]),
            (None, None, Some(json!({ "keywords": ["Roci"] })))
        );
    }

    // A model that drops most of a long part gets minutes at a time.
    #[test]
    fn each_provider_says_how_long_a_part_its_models_hear() {
        let seconds = |provider, model| get_speech_profile(&ModelRef::new(provider, model)).part_seconds;
        assert_eq!(seconds("openai", "gpt-4o-transcribe"), 30);
        assert_eq!(seconds("openai", "whisper-1"), CLOUD_PART_SECONDS);
        assert_eq!(seconds("gemini", "gemini-transcribe-1"), CLOUD_PART_SECONDS);
    }
}
