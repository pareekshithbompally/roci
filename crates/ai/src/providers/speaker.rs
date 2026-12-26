//! How each provider speaks: a `Speaker` per provider, and the Rig wire for a speech endpoint Rig has none for.

use rig_core::DynModel;
use rig_core::audio_generation::{AudioGenerationRequest, AudioGenerationRequestBuilder, AudioGenerationResponse};
use rig_core::driver::Model;
use rig_core::error::{EncodeError, ProviderError};
use rig_core::http_client::Request;
use rig_core::operation::AudioGeneration;
use rig_core::wire::document::Unreassembled;
use rig_core::wire::{
    Body, Decoder, Descriptor, Encoded, Flow, Framing, Mode, Out, Secret, Wire, WireEvent, WireFrame,
};
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::speech::VoiceOption;
use serde_json::{Value, json};

use super::{MediaClient, ProviderType, gemini, get_provider_type, groq, mistral, openai, xai};
use crate::Result;

/// How one provider's voice models are used. Each provider's file says only where its own differ from this.
pub(crate) trait Speaker: Sync {
    /// The voices `model_id` speaks in, its default first; empty when the provider names none.
    fn list_voices(&self, _model_id: &str) -> Vec<VoiceOption> {
        Vec::new()
    }

    /// The most characters one request takes, when the provider has a limit: longer text goes in parts.
    fn max_characters(&self) -> Option<usize> {
        None
    }

    /// The resolved model as Rig's: its own wire for the provider, or a `SpeechWire`.
    fn create_model(&self, resolved: &ResolvedModel) -> Result<DynModel<AudioGeneration>> {
        Ok(MediaClient::of(resolved)?.speech(&resolved.model_id))
    }

    /// `text` in `voice`, asked for as WAV so its length can be measured.
    fn make_speech_request(&self, text: &str, voice: &str) -> AudioGenerationRequest {
        AudioGenerationRequestBuilder::new(text, voice)
            .additional_params(json!({ "response_format": "wav" }))
            .build()
    }
}

/// A provider with nothing of its own to say.
struct PlainSpeaker;

impl Speaker for PlainSpeaker {}

pub(crate) fn get_speaker(provider: &str) -> &'static dyn Speaker {
    match get_provider_type(provider) {
        ProviderType::Openai => &openai::Speech,
        ProviderType::Gemini => &gemini::Speech,
        ProviderType::Mistral => &mistral::Speech,
        ProviderType::Groq => &groq::Speech,
        ProviderType::Xai => &xai::Speech,
        _ => &PlainSpeaker,
    }
}

/// Voices as the picker lists them, from each one's id and name.
pub(crate) fn make_voices<'a>(voices: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<VoiceOption> {
    let make_voice = |(id, name): (&str, &str)| VoiceOption {
        id: id.to_owned(),
        name: name.to_owned(),
        detail: None,
    };
    voices.into_iter().map(make_voice).collect()
}

/// A speech endpoint that takes JSON, as a Rig wire: Rig sends it and reads its errors as it does for its own.
#[derive(Clone)]
pub(crate) struct SpeechWire {
    pub(crate) provider: &'static str,
    pub(crate) model: String,
    pub(crate) url: String,
    /// The header that carries the key, and its value.
    pub(crate) auth: (&'static str, Secret),
    /// The provider's own fields for a request to `model`; the request's additional ones join them.
    pub(crate) make_body: fn(model: &str, request: &AudioGenerationRequest) -> Value,
    /// The audio in the provider's reply.
    pub(crate) read_audio: ReadAudio,
}

/// The audio in a reply, or why there is none.
type ReadAudio = fn(&[u8]) -> std::result::Result<Vec<u8>, String>;

impl SpeechWire {
    /// The model, on the transport Rig's own media clients share.
    pub(crate) fn connect(self) -> DynModel<AudioGeneration> {
        Model::new(self, rig_reqwest::shared()).into()
    }
}

impl Wire for SpeechWire {
    type Op = AudioGeneration;
    type Payload = Encoded;
    type Frame = WireFrame;
    type Event = Vec<u8>;
    type Decoder<'id> = SpeechDecoder;
    type Reassembler = Unreassembled;

    fn describe(&self) -> Descriptor<'_> {
        Descriptor::new(self.provider).model(self.model.as_str())
    }

    fn encode(&self, request: AudioGenerationRequest, _mode: Mode) -> std::result::Result<Encoded, EncodeError> {
        let mut body = (self.make_body)(&self.model, &request);
        if let (Some(fields), Some(Value::Object(more))) = (body.as_object_mut(), request.additional_params) {
            fields.extend(more);
        }
        let (header, key) = &self.auth;
        let request = Request::post(&self.url)
            .header("Content-Type", "application/json")
            .header(*header, key.expose())
            .body(Body::Bytes(body.to_string().into_bytes()))
            .map_err(EncodeError::request)?;
        Ok(Encoded::new(request, Framing::Whole))
    }

    fn decoder<'id>(&self) -> Self::Decoder<'id> {
        SpeechDecoder(self.read_audio)
    }
}

pub(crate) struct SpeechDecoder(ReadAudio);

impl<'id> Decoder<'id, AudioGeneration> for SpeechDecoder {
    type Event = Vec<u8>;

    fn classify(&self, frame: WireFrame) -> WireEvent<Vec<u8>> {
        WireEvent::Known(frame.into_bytes())
    }

    fn decode(&mut self, reply: Vec<u8>, out: Out<'id, AudioGeneration>) -> std::result::Result<Flow, ProviderError> {
        let audio = (self.0)(&reply).map_err(ProviderError::Response)?;
        Ok(out.end(AudioGenerationResponse::new(audio)))
    }
}
