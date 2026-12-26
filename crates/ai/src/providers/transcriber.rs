//! How each provider hears: a `Transcriber` per provider, and the Rig wire for an upload Rig has no format for.

use futures::future::BoxFuture;
use rig_core::DynModel;
use rig_core::driver::Model;
use rig_core::error::{EncodeError, ProviderError};
use rig_core::http_client::multipart::Part;
use rig_core::http_client::{MultipartForm, Request};
use rig_core::operation::Transcription;
use rig_core::transcription::{
    TranscriptSegment, TranscriptWord, TranscriptionRequest, TranscriptionRequestBuilder, TranscriptionResponse,
};
use rig_core::wire::document::Unreassembled;
use rig_core::wire::{
    Body, Decoder, Descriptor, Encoded, Flow, Framing, Mode, Out, Secret, Wire, WireEvent, WireFrame,
};
use roci_core::models::catalog::TermsUse;
use roci_core::models::registry::keys::ModelRef;
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::speech::WAV_MEDIA_TYPE;
use roci_core::transcription::adapters::{CloudProfile, PartRequest, SessionRequest};
use roci_core::transcription::catalog::CLOUD_PART_SECONDS;
use roci_core::transcription::{Timed, TimedText, types::TranscriptResult};
use serde_json::Value;

use super::audio::to_audio_error;
use super::live::LiveSetup;
use super::{
    MediaClient, ProviderType, assemblyai, deepgram, elevenlabs, gemini, get_provider_type, groq, mistral, openai, xai,
};
use crate::{Error, Result};

/// The name a part is sent under: its extension tells the provider it is WAV.
pub(crate) const PART_FILE_NAME: &str = "part.wav";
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
        .map_err(to_audio_error)?;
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

/// What the wire sends beside the audio, in the shape the provider takes.
#[derive(Clone)]
pub(crate) enum UploadShape {
    /// A form: these fields in order, then the audio as `file`.
    Fields(Vec<(String, String)>),
    /// A form: these settings as JSON in `config`, then the audio as `audio`.
    Config(Value),
    /// The audio alone: the settings are in the address.
    Audio,
}

/// An upload Rig has no format for, as a Rig wire: Rig sends it and reads its errors as it does for its own.
#[derive(Clone)]
pub(crate) struct UploadWire {
    pub(crate) provider: &'static str,
    pub(crate) model: String,
    pub(crate) url: String,
    /// The key's header, and any other the provider asks for.
    pub(crate) headers: Vec<(&'static str, Secret)>,
    pub(crate) shape: UploadShape,
    /// What was heard, in the provider's reply.
    pub(crate) read_heard: fn(&Value) -> TranscriptionResponse,
}

impl UploadWire {
    /// What the model heard in `wav`, on the transport Rig's own media clients share.
    pub(crate) async fn transcribe(self, wav: Vec<u8>) -> Result<TranscriptResult> {
        let request = TranscriptionRequestBuilder::new(wav).filename(PART_FILE_NAME.to_owned());
        let model: DynModel<Transcription> = Model::new(self, rig_reqwest::shared()).into();
        let reply = model.call(request.build()).await.map_err(to_audio_error)?;
        Ok(read_reply(reply))
    }

    /// The body in the provider's shape; `make_part` names the audio's field.
    fn make_body(&self, audio: Vec<u8>, make_part: impl FnOnce(&str, Vec<u8>) -> Part) -> Body {
        match &self.shape {
            UploadShape::Fields(fields) => {
                let form = MultipartForm::new();
                let form = fields.iter().fold(form, |form, (name, value)| form.text(name, value));
                Body::Multipart(form.part(make_part("file", audio)))
            }
            UploadShape::Config(config) => {
                let form = MultipartForm::new().text("config", config.to_string());
                Body::Multipart(form.part(make_part("audio", audio)))
            }
            UploadShape::Audio => Body::Bytes(audio),
        }
    }
}

impl Wire for UploadWire {
    type Op = Transcription;
    type Payload = Encoded;
    type Frame = WireFrame;
    type Event = Vec<u8>;
    type Decoder<'id> = UploadDecoder;
    type Reassembler = Unreassembled;

    fn describe(&self) -> Descriptor<'_> {
        Descriptor::new(self.provider).model(self.model.as_str())
    }

    fn encode(&self, request: TranscriptionRequest, _mode: Mode) -> std::result::Result<Encoded, EncodeError> {
        let mut post = Request::post(&self.url);
        for (name, value) in &self.headers {
            post = post.header(*name, value.expose());
        }
        // A form names its own type, with the mark between its parts.
        if matches!(self.shape, UploadShape::Audio) {
            post = post.header("Content-Type", WAV_MEDIA_TYPE);
        }
        let wav_type = WAV_MEDIA_TYPE.parse().map_err(EncodeError::request)?;
        let (audio, file_name) = (request.data, request.filename);
        let make_part = |name: &str, audio| Part::bytes(name, audio).filename(file_name).content_type(wav_type);
        let body = self.make_body(audio, make_part);
        let post = post.body(body).map_err(EncodeError::request)?;
        Ok(Encoded::new(post, Framing::Whole))
    }

    fn decoder<'id>(&self) -> Self::Decoder<'id> {
        UploadDecoder(self.read_heard)
    }
}

pub(crate) struct UploadDecoder(fn(&Value) -> TranscriptionResponse);

impl<'id> Decoder<'id, Transcription> for UploadDecoder {
    type Event = Vec<u8>;

    fn classify(&self, frame: WireFrame) -> WireEvent<Vec<u8>> {
        WireEvent::Known(frame.into_bytes())
    }

    fn decode(&mut self, reply: Vec<u8>, out: Out<'id, Transcription>) -> std::result::Result<Flow, ProviderError> {
        let reply = serde_json::from_slice(&reply)?;
        Ok(out.end((self.0)(&reply)))
    }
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
        ProviderType::Xai => &xai::Speech,
        _ => &PlainTranscriber,
    }
}

/// How a provider's speech model is best used.
pub fn get_speech_profile(model: &ModelRef) -> CloudProfile {
    get_transcriber(&model.provider).describe(&model.model)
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

/// `text` with its words' times as Rig's reply: one segment, from its first word to its last.
pub(crate) fn make_heard(text: Option<&str>, words: Vec<TimedText>) -> TranscriptionResponse {
    let text = text.unwrap_or_default();
    let mut heard = TranscriptionResponse::new(text);
    if let (Some(first), Some(last)) = (words.first(), words.last()) {
        heard.segments = vec![TranscriptSegment {
            text: text.to_owned(),
            start: first.start,
            end: last.end,
            speaker: None,
        }];
    }
    let to_word = |word: TimedText| TranscriptWord {
        word: word.text,
        start: word.start,
        end: word.end,
        speaker: None,
        confidence: None,
    };
    heard.words = words.into_iter().map(to_word).collect();
    heard
}

#[cfg(test)]
mod tests {
    use super::super::test_server::{Reply, TestServer, serve, serve_paths};
    use super::*;
    use roci_core::models::registry::{ModelProvider, SavedModel};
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

    /// A part of "RIFF" sound in `languages`, with one term.
    fn make_part(languages: &[&str]) -> PartRequest {
        PartRequest {
            wav: b"RIFF".to_vec(),
            languages: languages.iter().map(|code| (*code).to_owned()).collect(),
            terms: vec!["Roci".into(), "Ada B".into()],
        }
    }

    /// What `provider`'s `model` heard in a part, asked of `server` instead of the provider.
    async fn hear(server: &TestServer, provider: &str, model: &str, languages: &[&str]) -> Result<TranscriptResult> {
        let resolved = ResolvedModel {
            model_id: model.into(),
            provider: provider.into(),
            api_key: "k".into(),
            base_url: server.base_url(),
            model: SavedModel::new(model),
            provider_config: ModelProvider::default(),
        };
        let PartRequest { wav, languages, terms } = make_part(languages);
        let mut wire = match provider {
            "mistral" => mistral::make_upload_wire(&resolved, model, languages, terms),
            "deepgram" => deepgram::make_upload_wire(&resolved, &languages, terms)?,
            "assemblyai" => assemblyai::make_upload_wire(&resolved, &languages, terms),
            "xai" => xai::make_upload_wire(&resolved, &languages, terms),
            _ => elevenlabs::make_upload_wire(&resolved, &languages, terms),
        };
        // Some addresses are fixed: only the host is the test server's.
        let path = wire.url.splitn(4, '/').nth(3).unwrap_or_default();
        wire.url = format!("{}/{path}", server.root());
        wire.transcribe(wav).await
    }

    fn field(name: &str, value: &str) -> (String, String) {
        (
            format!("Content-Disposition: form-data; name=\"{name}\""),
            value.to_owned(),
        )
    }

    fn sound(name: &str) -> (String, String) {
        let head =
            format!("Content-Disposition: form-data; name=\"{name}\"; filename=\"part.wav\"; Content-Type: audio/wav");
        (head, "RIFF".to_owned())
    }

    // T1: a provider Rig has no upload for is sent fields it refuses, or its words and their times are lost.
    #[tokio::test]
    async fn each_upload_is_sent_and_read_in_its_providers_own_format() {
        let deepgram = json!({ "results": { "channels": [{ "alternatives": [{ "transcript": "Hi there.", "words": [
            { "word": "hi", "punctuated_word": "Hi", "start": 0.5, "end": 0.75 },
            { "word": "there.", "start": 1.0, "end": 1.5 },
        ] }] }] } });
        let assembly = json!({ "text": "Hi there.", "words": [
            { "text": "Hi", "start": 500, "end": 750 }, { "text": "there.", "start": 1000, "end": 1500 },
        ] });
        let eleven = json!({ "text": "Hi there.", "words": [
            { "type": "word", "text": "Hi", "start": 0.5, "end": 0.75 },
            { "type": "spacing", "text": " ", "start": 0.75, "end": 1.0 },
            { "type": "word", "text": "there.", "start": 1.0, "end": 1.5 },
        ] });
        let server = serve_paths(vec![
            (
                "/v1/audio/transcriptions",
                Reply::json(200, json!({ "text": "Hi there." })),
            ),
            ("/v1/listen", Reply::json(200, deepgram)),
            ("/v1/transcribe", Reply::json(200, assembly)),
            ("/v1/speech-to-text", Reply::json(200, eleven)),
        ])
        .await;

        let heard = hear(&server, "mistral", "voxtral-mini-transcribe-3-1", &["en", "fr"]).await;
        assert_eq!(heard.unwrap(), TranscriptResult::from_text("Hi there."));
        let word = |text: &str, start, end| TimedText {
            text: text.into(),
            start,
            end,
        };
        let words = || vec![word("Hi", 0.5, 0.75), word("there.", 1.0, 1.5)];
        let timed = || {
            TranscriptResult::from_timed(Timed {
                segments: vec![word("Hi there.", 0.5, 1.5)],
                words: words(),
            })
        };
        for (provider, model) in [
            ("deepgram", "nova-3-general"),
            ("assemblyai", "universal-3-6-pro"),
            ("elevenlabs", "scribe_v3_live"),
        ] {
            let heard = hear(&server, provider, model, &["en"]).await;
            assert_eq!(heard.unwrap(), timed(), "{provider}");
        }

        let sent = server.requests();
        let [mistral, deepgram, assembly, eleven] = sent.as_slice() else {
            panic!("one request each: {sent:?}")
        };
        assert_eq!(mistral.path(), "/v1/audio/transcriptions");
        assert_eq!(mistral.header("authorization"), Some("Bearer k"));
        let fields = [
            field("model", "voxtral-mini-transcribe-3-1"),
            field("languages", "en"),
            field("languages", "fr"),
            field("context_bias", "Roci"),
            field("context_bias", "Ada B"),
            sound("file"),
        ];
        assert_eq!(mistral.parts(), fields);

        let address = "/v1/listen?model=nova-3-general&smart_format=true&language=multi&language_hint=en";
        assert_eq!(deepgram.path(), format!("{address}&keyterm=Roci&keyterm=Ada+B"));
        assert_eq!(deepgram.header("authorization"), Some("Token k"));
        assert_eq!(deepgram.header("content-type"), Some("audio/wav"));
        assert_eq!(deepgram.body, "RIFF");

        assert_eq!(assembly.path(), "/v1/transcribe");
        assert_eq!(assembly.header("authorization"), Some("k"));
        assert_eq!(assembly.header("x-aai-model"), Some("universal-3-6-pro"));
        let [(head, config), audio] = &assembly.parts()[..] else {
            panic!("settings, then sound")
        };
        assert_eq!(head, "Content-Disposition: form-data; name=\"config\"");
        let settings = json!({ "language_codes": ["en"], "keyterms_prompt": ["Roci", "Ada B"], "timestamps": true });
        assert_eq!(serde_json::from_str::<serde_json::Value>(config).unwrap(), settings);
        assert_eq!(*audio, sound("audio"));

        assert_eq!(eleven.path(), "/v1/speech-to-text");
        assert_eq!(eleven.header("xi-api-key"), Some("k"));
        let fields = [
            field("model_id", "scribe_v3"),
            field("tag_audio_events", "false"),
            field("language_code", "en"),
            field("keyterms", "Roci"),
            field("keyterms", "Ada B"),
            sound("file"),
        ];
        assert_eq!(eleven.parts(), fields);
    }

    // A provider that is down reads as a refusal, or a refusal loses the provider's own words.
    #[tokio::test]
    async fn a_failed_upload_says_whether_the_provider_is_down() {
        for (provider, model) in [
            ("mistral", "voxtral-mini-transcribe-3-1"),
            ("deepgram", "nova-3-general"),
            ("assemblyai", "universal-3-6-pro"),
            ("elevenlabs", "scribe_v3"),
        ] {
            let refusal = json!({ "error": { "message": "Bad key" } });
            let replies = vec![Reply::json(503, json!({ "error": "busy" })), Reply::json(401, refusal)];
            let server = serve(replies).await;
            let down = hear(&server, provider, model, &["en"]).await;
            let is_down = matches!(down, Err(Error::Core(roci_core::Error::Unavailable(_))));
            assert!(is_down, "{provider}: {down:?}");
            let refused = hear(&server, provider, model, &["en"]).await.unwrap_err();
            assert!(refused.to_string().contains("Bad key"), "{provider}: {refused:?}");
            let odd = serve(vec![Reply::events(&[json!("not a reply")])]).await;
            let garbled = hear(&odd, provider, model, &["en"]).await;
            assert!(
                matches!(garbled, Err(Error::InvalidOutput(_))),
                "{provider}: {garbled:?}"
            );
        }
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
