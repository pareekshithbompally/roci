//! Gemini through Rig's own client: chat with its thoughts, its model list, and the aspect ratios its images take.

mod live;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use futures::future::BoxFuture;
use rig_core::audio_generation::{AudioGenerationRequest, AudioGenerationRequestBuilder};
use rig_core::completion::{CompletionRequest, Message, ProviderOptions};
use rig_core::driver::Model;
use rig_core::message::{Audio, AudioMediaType, DocumentSourceKind, UserContent};
use rig_core::providers::gemini::completion::GenerateContent;
use rig_core::providers::gemini::extension::GeminiOptions;
use rig_core::providers::gemini::{GeminiConfig, PROVIDER_NAME};
use roci_core::models::catalog::TermsUse;
use roci_core::models::registry::report::{ListedModel, ModelReport};
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::models::registry::spine::Modality;
use roci_core::speech::{VoiceOption, VoiceOrigin};
use roci_core::transcription::adapters::{CloudProfile, PartRequest, SessionRequest};
use roci_core::transcription::catalog::CLOUD_PART_SECONDS;
use roci_core::transcription::language::find_language_hint;
use roci_core::transcription::types::TranscriptResult;
use serde_json::{Map, Value, json};

use super::audio::to_audio_error;
use super::live::LiveSetup;
use super::speaker::{Speaker, make_voices};
use super::transcriber::Transcriber;
use super::voice_list::{VoiceListWire, VoicePage, read_text, read_voices};
use super::{ImageAspectRatio, ListConnection, OPENAI_MODELS_PATH, as_array, get_json, trimmed};
use crate::{Error, Result};

/// The voice Gemini's own examples speak in: the rest come from its own list.
const DEFAULT_VOICE: &[(&str, &str)] = &[("Kore", "Kore")];
const VOICES_PATH: &str = "v1beta/voices";

/// Gemini's list returns 50 per page unless asked; this asks for its maximum, so the whole list arrives at once.
const PAGE_SIZE: u32 = 1000;

/// The key and address for Gemini's API: chat connects it through `http()`, media through Rig's own client.
pub(crate) fn config(resolved: &ResolvedModel, base_url: Option<&str>) -> GeminiConfig {
    let config = GeminiConfig::new(resolved.api_key.clone());
    match base_url {
        Some(url) => config.with_base_url(url),
        None => config,
    }
}

/// The resolved model on Gemini's API.
pub fn create_model(resolved: &ResolvedModel) -> Model<GenerateContent> {
    config(resolved, None)
        .connect(super::http())
        .completion(resolved.model_id.clone())
}

/// Gemini returns a thinking model's thoughts only when asked.
pub(crate) fn make_show_thinking() -> ProviderOptions {
    ProviderOptions::new().set(GeminiOptions::new().include_thoughts(true))
}

/// Only what a model's methods imply: embedding (embedContent) or image (predict); generateContent says nothing.
fn read_method_modalities(methods: &[&str], report: &mut ModelReport) {
    if methods.contains(&"generateContent") {
        return;
    }
    if methods.contains(&"embedContent") {
        report.input = Some(vec![Modality::Text]);
        report.output = Some(vec![Modality::Vector]);
    } else if methods.contains(&"predict") {
        report.input = Some(vec![Modality::Text]);
        report.output = Some(vec![Modality::Image]);
    }
}

fn read_entry(entry: &Value) -> ListedModel {
    let name = entry["name"].as_str().unwrap_or_default();
    let mut report = ModelReport {
        context_tokens: entry["inputTokenLimit"].as_u64().filter(|n| *n != 0),
        ..ModelReport::default()
    };
    let methods: Vec<&str> = as_array(entry.get("supportedGenerationMethods"))
        .iter()
        .filter_map(Value::as_str)
        .collect();
    read_method_modalities(&methods, &mut report);
    ListedModel {
        id: name.strip_prefix("models/").unwrap_or(name).to_string(),
        report,
        loaded: None,
    }
}

/// `{ models: [{ name: "models/…", inputTokenLimit, supportedGenerationMethods }] }`.
pub fn read_listing(data: &Value) -> Vec<ListedModel> {
    as_array(data.get("models"))
        .iter()
        .map(read_entry)
        .filter(|m| !m.id.is_empty())
        .collect()
}

/// Gemini's list (`GET {base}/models?pageSize=…&key=…`).
pub async fn list_models(connection: &ListConnection) -> Result<Vec<ListedModel>> {
    let page_size = PAGE_SIZE.to_string();
    let key = connection.api_key.clone().unwrap_or_default();
    let url = reqwest::Url::parse_with_params(
        &format!("{}{OPENAI_MODELS_PATH}", trimmed(&connection.base_url)),
        [("pageSize", page_size.as_str()), ("key", key.as_str())],
    )
    .map_err(|e| Error::InvalidInput(e.to_string()))?;
    let plain = ListConnection {
        headers: Vec::new(),
        ..connection.clone()
    };
    Ok(read_listing(&get_json(url.as_str(), &plain).await?))
}

/// The aspect ratio as the width and height Rig's Gemini image wire reads it.
pub(crate) fn aspect_parts(aspect: ImageAspectRatio) -> (u32, u32) {
    match aspect {
        ImageAspectRatio::Square => (1, 1),
        ImageAspectRatio::Wide => (16, 9),
        ImageAspectRatio::Tall => (9, 16),
        ImageAspectRatio::Landscape => (4, 3),
        ImageAspectRatio::Portrait => (3, 4),
    }
}

/// The languages Gemini's transcribe models document, as they take them; a language's first locale stands for it.
const SPEECH_LOCALES: &[&str] = &[
    "en-US",
    "en-GB",
    "en-IN",
    "es-US",
    "es-419",
    "es-ES",
    "pt-BR",
    "pt-PT",
    "af-ZA",
    "am-ET",
    "ar-EG",
    "as-IN",
    "az-AZ",
    "be-BY",
    "bg-BG",
    "bn-IN",
    "bn-BD",
    "bs-BA",
    "ca-ES",
    "cs-CZ",
    "da-DK",
    "de-DE",
    "el-GR",
    "et-EE",
    "fa-IR",
    "fi-FI",
    "fil-PH",
    "fr-FR",
    "gl-ES",
    "gu-IN",
    "ha-NG",
    "he-IL",
    "hi-IN",
    "hr-HR",
    "hu-HU",
    "hy-AM",
    "id-ID",
    "is-IS",
    "it-IT",
    "ja-JP",
    "jv-ID",
    "ka-GE",
    "kea-CV",
    "kk-KZ",
    "km-KH",
    "kn-IN",
    "ko-KR",
    "ky-KG",
    "ln-CD",
    "lt-LT",
    "lv-LV",
    "mk-MK",
    "ml-IN",
    "mn-MN",
    "mr-IN",
    "ms-MY",
    "mt-MT",
    "my-MM",
    "nb-NO",
    "ne-NP",
    "nl-NL",
    "or-IN",
    "pa-Guru-IN",
    "pl-PL",
    "ro-RO",
    "ru-RU",
    "sd-Arab-IN",
    "sk-SK",
    "sl-SI",
    "sr-RS",
    "sv-SE",
    "sw-KE",
    "te-IN",
    "tg-TJ",
    "th-TH",
    "tr-TR",
    "uk-UA",
    "uz-UZ",
    "vi-VN",
];

/// What a Gemini model that isn't made for transcription is asked, beside the audio.
const SPEECH_INSTRUCTION: &str = "Write down the words exactly as spoken, each in the language it is said in. \
                                  Do not translate or add anything. If nobody speaks, answer with nothing.";

/// Gemini's speech models, both ways.
pub(crate) struct Speech;

impl Speaker for Speech {
    fn list_voices(&self, _model_id: &str) -> Vec<VoiceOption> {
        make_voices(DEFAULT_VOICE, None)
    }

    /// Its library of hundreds, after the user's own; 1,000 is the most a page may hold.
    fn make_voice_lists(&self, api_key: &str) -> Vec<VoiceListWire> {
        vec![VoiceListWire {
            provider: PROVIDER_NAME,
            url: format!("{}/{VOICES_PATH}", trimmed(&GeminiConfig::new(api_key).base_url)),
            auth: ("x-goog-api-key", api_key.into()),
            query: "page_size=1000",
            cursor: "page_token",
            read_page: |reply| {
                Some(VoicePage {
                    voices: read_voices(reply, "voices", read_voice)?,
                    next: read_text(&reply["next_page_token"]),
                })
            },
        }]
    }

    /// Gemini always answers WAV, and takes no field for it.
    fn make_speech_request(&self, text: &str, voice: &str) -> AudioGenerationRequest {
        AudioGenerationRequestBuilder::new(text, voice).build()
    }
}

fn read_voice(voice: &Value) -> Option<VoiceOption> {
    let id = read_text(&voice["id"])?;
    let is_own = voice["type"].as_str().is_some_and(|kind| kind != "prebuilt");
    Some(VoiceOption {
        name: read_text(&voice["display_name"]).unwrap_or_else(|| id.clone()),
        id,
        languages: read_text(&voice["language_code"]).into_iter().collect(),
        origin: if is_own { VoiceOrigin::Own } else { VoiceOrigin::Listed },
        ..VoiceOption::default()
    })
}

/// On the Interactions API: the one that takes terms and languages as fields.
impl Transcriber for Speech {
    fn describe(&self, model_id: &str) -> CloudProfile {
        let streams = live::is_live_model(model_id);
        CloudProfile {
            terms: TermsUse::Prompted,
            part_seconds: CLOUD_PART_SECONDS,
            // Google limits requests a day: live's many short parts would use up what the whole recording needs.
            goes_live: streams,
            session_limit: streams.then_some(live::SESSION_LIMIT),
        }
    }

    fn transcribe<'a>(
        &'a self,
        resolved: &'a ResolvedModel,
        part: PartRequest,
    ) -> BoxFuture<'a, Result<TranscriptResult>> {
        Box::pin(transcribe_part(resolved, part, None))
    }

    fn make_live_setup(&self, resolved: &ResolvedModel, request: SessionRequest) -> Result<LiveSetup> {
        live::make_live_setup(resolved, request)
    }
}

/// The model that hears recorded audio for the live one, which takes no upload.
const RECORDED_MODEL: &str = "gemini-transcribe-1";

async fn transcribe_part(
    resolved: &ResolvedModel,
    part: PartRequest,
    base_url: Option<&str>,
) -> Result<TranscriptResult> {
    let model_id = if live::is_live_model(&resolved.model_id) {
        RECORDED_MODEL
    } else {
        &resolved.model_id
    };
    let reply = config(resolved, base_url)
        .connect(super::http())
        .interactions(model_id)
        .call(make_speech_request(model_id, part))
        .await
        .map_err(to_audio_error)?;
    Ok(TranscriptResult::from_text(&reply.text()))
}

/// One part to write down. A transcribe model refuses any instruction, so it gets fields; the others get words.
fn make_speech_request(model_id: &str, part: PartRequest) -> CompletionRequest {
    let mut content = vec![UserContent::Audio(Audio {
        data: DocumentSourceKind::Base64(BASE64_STANDARD.encode(&part.wav)),
        media_type: Some(AudioMediaType::WAV),
    })];
    // Google keeps every interaction for weeks unless told not to.
    let mut params = json!({ "store": false });
    if model_id.contains("transcribe") {
        params["generation_config"] = json!({ "transcription_config": make_transcription_config(&part) });
    } else {
        content.push(UserContent::text(make_speech_prompt(&part.terms)));
    }
    CompletionRequest::new(Message::User { content }).additional_params(params)
}

fn make_transcription_config(part: &PartRequest) -> Value {
    let mut fields = Map::new();
    if !part.terms.is_empty() {
        fields.insert("custom_vocabulary".into(), json!(part.terms));
    }
    let locales = list_locales(&part.languages);
    if !locales.is_empty() {
        fields.insert("language_codes".into(), json!(locales));
    }
    Value::Object(fields)
}

/// `languages` as Gemini names them; none when it misses one, since the others would tell it nobody speaks that one.
fn list_locales(languages: &[String]) -> Vec<String> {
    let locales = languages
        .iter()
        .map(|language| find_language_hint(SPEECH_LOCALES, language));
    locales.collect::<Option<Vec<String>>>().unwrap_or_default()
}

fn make_speech_prompt(terms: &[String]) -> String {
    if terms.is_empty() {
        return SPEECH_INSTRUCTION.to_owned();
    }
    let terms = terms.join(", ");
    format!("{SPEECH_INSTRUCTION} Names and terms that may be said, spelled this way: {terms}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::test_server::{Reply, serve};

    #[test]
    fn keeps_the_context_window_and_reads_embedding_and_image_models_from_their_methods() {
        let listed = read_listing(&json!({
            "models": [
                { "name": "models/gemini-3.5-flash", "inputTokenLimit": 1_048_576, "supportedGenerationMethods": ["generateContent", "countTokens"] },
                { "name": "models/gemini-embedding-001", "inputTokenLimit": 2048, "supportedGenerationMethods": ["embedContent"] },
                { "name": "models/imagen-4.0-generate-001", "supportedGenerationMethods": ["predict"] },
            ],
        }));
        assert_eq!(listed[0].id, "gemini-3.5-flash");
        assert_eq!(
            listed[0].report,
            ModelReport {
                context_tokens: Some(1_048_576),
                ..Default::default()
            }
        );
        assert_eq!(listed[1].report.context_tokens, Some(2048));
        assert_eq!(listed[1].report.output, Some(vec![Modality::Vector]));
        assert_eq!(listed[2].report.input, Some(vec![Modality::Text]));
        assert_eq!(listed[2].report.output, Some(vec![Modality::Image]));
    }

    #[test]
    fn an_empty_or_odd_response_lists_nothing() {
        assert!(read_listing(&json!({})).is_empty());
        assert!(read_listing(&Value::Null).is_empty());
    }

    #[tokio::test]
    async fn the_list_carries_the_key_in_its_query_and_asks_for_one_page() {
        let server = serve(vec![Reply::json(200, json!({ "models": [{ "name": "models/g" }] }))]).await;
        let connection = ListConnection {
            base_url: format!("{}/v1beta", server.root()),
            api_key: Some("k&1".into()),
            headers: vec![("Authorization".into(), "Bearer k".into())],
            timeout: None,
        };
        let listed = list_models(&connection).await.unwrap_or_default();
        assert_eq!(listed.len(), 1);
        let sent = server.requests().remove(0);
        assert_eq!(sent.path(), "/v1beta/models?pageSize=1000&key=k%261");
        assert!(sent.header("authorization").is_none());
    }

    fn speech_part(languages: &[&str]) -> PartRequest {
        PartRequest {
            wav: b"RIFF".to_vec(),
            languages: languages.iter().map(|code| (*code).to_owned()).collect(),
            terms: vec!["Roci".into()],
        }
    }

    async fn send_part(model_id: &str, languages: &[&str], said: &str) -> (TranscriptResult, Value) {
        let output = json!({ "type": "model_output", "content": [{ "type": "text", "text": said }] });
        let reply = json!({ "id": "i1", "status": "completed", "model": model_id, "steps": [output] });
        let server = serve(vec![Reply::json(200, reply)]).await;
        let resolved = ResolvedModel {
            model_id: model_id.into(),
            provider: "gemini".into(),
            api_key: "k".into(),
            base_url: String::new(),
            model: roci_core::models::registry::SavedModel::new(model_id),
            provider_config: roci_core::models::registry::ModelProvider::default(),
        };
        let heard = transcribe_part(&resolved, speech_part(languages), Some(&server.root())).await;
        let sent = server.requests().remove(0);
        assert_eq!(sent.path(), "/v1beta/interactions");
        (heard.unwrap(), sent.json())
    }

    // A transcribe model is sent an instruction, which it refuses, or the audio stays with Google.
    #[tokio::test]
    async fn a_transcribe_model_gets_fields_and_no_instruction() {
        let (heard, sent) = send_part("gemini-transcribe-1", &["hi", "en"], "नमस्ते Roci").await;
        assert_eq!(heard, TranscriptResult::from_text("नमस्ते Roci"));
        assert_eq!(sent["store"], false);
        assert!(sent.get("system_instruction").is_none());
        let content = sent["input"][0]["content"].as_array().unwrap();
        assert_eq!(content.len(), 1, "the audio alone");
        assert_eq!(content[0]["mime_type"], "audio/wav");
        assert_eq!(
            sent["generation_config"]["transcription_config"],
            json!({ "custom_vocabulary": ["Roci"], "language_codes": ["hi-IN", "en-US"] })
        );
        let (silence, _) = send_part("gemini-transcribe-1", &[], "").await;
        assert_eq!(silence.text, "");
    }

    // A spoken language Gemini doesn't list is ruled out by naming the others.
    #[test]
    fn languages_are_named_only_when_gemini_lists_them_all() {
        let config = make_transcription_config(&speech_part(&["ta", "en"]));
        assert_eq!(config, json!({ "custom_vocabulary": ["Roci"] }));
    }

    // A chat model that hears audio isn't told what to do with it.
    #[tokio::test]
    async fn a_chat_model_is_asked_in_words() {
        let (_, sent) = send_part("gemini-4-hydrogen", &["hi"], "नमस्ते").await;
        assert!(sent.get("generation_config").is_none());
        let asked = sent["input"][0]["content"][1]["text"].as_str().unwrap();
        assert!(asked.contains("Do not translate") && asked.ends_with(": Roci"));
    }

    // T1: only a list's first page is read, or a voice the user made looks like one of Google's.
    #[tokio::test]
    async fn its_voices_are_read_page_after_page() {
        let first = json!({
            "voices": [{ "id": "voice_1", "type": "replicated", "display_name": "Mine", "language_code": "en-GB" }],
            "next_page_token": "a b",
        });
        let last = json!({ "voices": [{ "id": "Puck", "type": "prebuilt" }] });
        let server = serve(vec![Reply::json(200, first), Reply::json(200, last)]).await;
        let mut wire = Speech.make_voice_lists("k").remove(0);
        assert_eq!(wire.url, "https://generativelanguage.googleapis.com/v1beta/voices");
        wire.url = format!("{}/v1beta/voices", server.root());
        let voices = wire.fetch().await.unwrap();
        let shown: Vec<_> = voices.iter().map(|v| (v.name.as_str(), v.origin)).collect();
        assert_eq!(shown, [("Mine", VoiceOrigin::Own), ("Puck", VoiceOrigin::Listed)]);
        let sent = server.requests();
        assert_eq!(sent[0].path(), "/v1beta/voices?page_size=1000");
        assert_eq!(sent[1].path(), "/v1beta/voices?page_size=1000&page_token=a+b");
        assert_eq!(sent[0].header("x-goog-api-key"), Some("k"));
    }
}
