//! Mistral through Rig's own client (Mistral's dialect of the OpenAI wire), and its Voxtral models, which hear and speak.

mod live;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use futures::future::BoxFuture;
use rig_core::DynModel;
use rig_core::driver::Model;
use rig_core::operation::AudioGeneration;
use rig_core::providers::openai::OpenAIConfig;
use rig_core::providers::openai::wire::{Chat, MISTRAL};
use roci_core::models::catalog::TermsUse;
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::speech::{VoiceOption, VoiceOrigin};
use roci_core::transcription::adapters::{CloudProfile, PartRequest, SessionRequest};
use roci_core::transcription::catalog::CLOUD_PART_SECONDS;
use roci_core::transcription::types::TranscriptResult;
use serde_json::{Map, Value, json};

use super::live::{LiveSetup, SESSION_LIMIT};
use super::speaker::{Speaker, SpeechWire, make_voices};
use super::transcriber::{TermLimit, Transcriber, UploadShape, UploadWire, fit_terms, make_heard, send_upload};
use super::voice_list::{VoiceListWire, VoicePage, read_text, read_voices};
use super::{as_array, trimmed};
use crate::Result;

const UPLOAD_PATH: &str = "v1/audio/transcriptions";
const SPEECH_PATH: &str = "v1/audio/speech";
/// A voice every Voxtral speaks in, Roci's default: the rest come from Mistral's own list.
const DEFAULT_VOICE: &[(&str, &str)] = &[("en_paul_neutral", "Paul")];
const VOICES_PATH: &str = "v2/audio/voices";
/// How the slugs of the voices that came with Voxtral 3 begin; the models before it don't speak in them.
const VOXTRAL_3_VOICE: &str = "voice_";
/// The model that hears recorded audio for a realtime one, which takes no upload.
const RECORDED_MODEL: &str = "voxtral-mini-transcribe-3-1";
/// Mistral sets no count: terms share the model's 65,536 tokens with the audio, over half of it a 50-minute session's. The numbers are Roci's own.
const TERM_LIMIT: TermLimit = TermLimit {
    count: 200,
    each: 100,
    total: 8_000,
};
/// The languages Voxtral 3 can be told; any other is refused.
const LANGUAGES: &[&str] = &[
    "ar", "bn", "bg", "my", "yue", "ca", "zh", "cs", "da", "nl", "en", "et", "tl", "fi", "fr", "de", "el", "gu", "hi",
    "hu", "is", "id", "it", "ja", "kn", "km", "ko", "lv", "lt", "lb", "mk", "ms", "ml", "mt", "mr", "no", "or", "fa",
    "pl", "pt", "pa", "ro", "ru", "sr", "sk", "sl", "es", "sv", "ta", "te", "th", "tr", "uk", "vi",
];
/// The ones it takes alone, never in a list.
const ONLY_ALONE: &[&str] = &["hi", "pa", "mr", "gu"];
/// Roci's own cap: no documented one was found.
const MAX_LISTED_LANGUAGES: usize = 5;

/// The key for Mistral's API: chat connects it through `http()`, media through Rig's own client.
pub(crate) fn config(resolved: &ResolvedModel) -> OpenAIConfig {
    OpenAIConfig::with_key(&MISTRAL, resolved.api_key.clone())
}

/// The resolved model on Mistral's API.
pub fn create_model(resolved: &ResolvedModel) -> Model<Chat> {
    config(resolved).connect(super::http()).chat(resolved.model_id.clone())
}

fn get_recorded_model(model_id: &str) -> &str {
    if model_id.contains("realtime") {
        RECORDED_MODEL
    } else {
        model_id
    }
}

/// Voxtral 3 reads terms and a list of languages; the models before it aren't documented to.
fn reads_hints(model_id: &str) -> bool {
    get_recorded_model(model_id).contains("transcribe-3")
}

/// The languages and terms as uploads and live sessions both name them. Languages it can't be told are left to it.
fn make_hints(languages: Vec<String>, terms: Vec<String>) -> Map<String, Value> {
    let mut hints = Map::new();
    let is_known = |code: &String| LANGUAGES.contains(&code.as_str());
    let is_listed = |code: &String| is_known(code) && !ONLY_ALONE.contains(&code.as_str());
    match languages.as_slice() {
        [only] if is_known(only) => {
            hints.insert("language".into(), json!(only));
        }
        [_, _, ..] if languages.len() <= MAX_LISTED_LANGUAGES && languages.iter().all(is_listed) => {
            hints.insert("languages".into(), json!(languages));
        }
        _ => {}
    }
    let terms = fit_terms(terms, &TERM_LIMIT);
    if !terms.is_empty() {
        hints.insert("context_bias".into(), json!(terms));
    }
    hints
}

/// Mistral's speech models, both ways.
pub(crate) struct Speech;

impl Speaker for Speech {
    fn list_voices(&self, _model_id: &str) -> Vec<VoiceOption> {
        make_voices(DEFAULT_VOICE, Some("en-US"))
    }

    fn make_voice_lists(&self, api_key: &str) -> Vec<VoiceListWire> {
        vec![VoiceListWire {
            provider: MISTRAL.name,
            url: format!(
                "{}/{VOICES_PATH}",
                trimmed(&OpenAIConfig::with_key(&MISTRAL, api_key).base_url)
            ),
            auth: ("Authorization", format!("Bearer {api_key}").into()),
            query: "page_size=50",
            cursor: "page_token",
            read_page: |reply| {
                Some(VoicePage {
                    voices: read_voices(reply, "data", read_voice)?,
                    next: read_text(&reply["next_page_token"]),
                })
            },
        }]
    }

    fn takes_voice(&self, model_id: &str, voice: &VoiceOption) -> bool {
        let is_third = model_id.contains("tts-3") || model_id.ends_with("latest");
        is_third || !voice.id.starts_with(VOXTRAL_3_VOICE)
    }

    fn create_model(&self, resolved: &ResolvedModel) -> Result<DynModel<AudioGeneration>> {
        Ok(make_speech_wire(resolved, &config(resolved).base_url).connect())
    }
}

/// A voice goes by its slug, as Mistral's documents say; one the user made has none, and goes by its id.
fn read_voice(voice: &Value) -> Option<VoiceOption> {
    let id = read_text(&voice["slug"]).or_else(|| read_text(&voice["id"]))?;
    let is_own = voice["type"].as_str() == Some("custom");
    Some(VoiceOption {
        name: read_text(&voice["name"]).unwrap_or_else(|| id.clone()),
        id,
        languages: as_array(voice.get("languages")).iter().filter_map(read_text).collect(),
        origin: if is_own { VoiceOrigin::Own } else { VoiceOrigin::Listed },
        ..VoiceOption::default()
    })
}

/// Mistral's speech endpoint: it names the voice `voice_id`, and answers with the audio as base64 in JSON.
fn make_speech_wire(resolved: &ResolvedModel, base_url: &str) -> SpeechWire {
    SpeechWire {
        provider: MISTRAL.name,
        model: resolved.model_id.clone(),
        url: format!("{}/{SPEECH_PATH}", trimmed(base_url)),
        auth: ("Authorization", format!("Bearer {}", resolved.api_key).into()),
        make_body: |model, request| json!({ "model": model, "input": request.text, "voice_id": request.voice }),
        read_audio: |reply| {
            let reply: Value = serde_json::from_slice(reply).map_err(|error| error.to_string())?;
            let audio = reply["audio_data"].as_str().ok_or("Mistral's reply has no audio")?;
            BASE64_STANDARD.decode(audio).map_err(|error| error.to_string())
        },
    }
}

impl Transcriber for Speech {
    fn describe(&self, model_id: &str) -> CloudProfile {
        CloudProfile {
            terms: if reads_hints(model_id) {
                TermsUse::Prompted
            } else {
                TermsUse::Corrected
            },
            part_seconds: CLOUD_PART_SECONDS,
            goes_live: true,
            session_limit: live::is_live_model(model_id).then_some(SESSION_LIMIT),
        }
    }

    fn transcribe<'a>(
        &'a self,
        resolved: &'a ResolvedModel,
        part: PartRequest,
    ) -> BoxFuture<'a, Result<TranscriptResult>> {
        let model_id = get_recorded_model(&resolved.model_id);
        if reads_hints(model_id) {
            return Box::pin(make_upload_wire(resolved, model_id, part.languages, part.terms).transcribe(part.wav));
        }
        Box::pin(send_upload(resolved, model_id, self.make_request(model_id, part)))
    }

    fn make_live_setup(&self, resolved: &ResolvedModel, request: SessionRequest) -> Result<LiveSetup> {
        live::make_live_setup(resolved, request)
    }
}

/// Mistral's upload. Its own wire, as Rig's form names a list's fields `name[]` and Mistral takes only `name`.
pub(super) fn make_upload_wire(
    resolved: &ResolvedModel,
    model_id: &str,
    languages: Vec<String>,
    terms: Vec<String>,
) -> UploadWire {
    let mut fields = vec![("model".to_owned(), model_id.to_owned())];
    for (name, value) in make_hints(languages, terms) {
        let items = value.as_array().map_or(std::slice::from_ref(&value), Vec::as_slice);
        let items = items.iter().filter_map(Value::as_str);
        fields.extend(items.map(|item| (name.clone(), item.to_owned())));
    }
    UploadWire {
        provider: MISTRAL.name,
        model: model_id.to_owned(),
        url: format!("{}/{UPLOAD_PATH}", trimmed(&config(resolved).base_url)),
        headers: vec![("Authorization", format!("Bearer {}", resolved.api_key).into())],
        shape: UploadShape::Fields(fields),
        read_heard: |reply| make_heard(reply["text"].as_str(), Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::speaker::list_model_voices;
    use crate::providers::test_server::{Reply, serve};
    use roci_core::models::registry::{ModelProvider, SavedModel};

    // T1: a voice Rig has no wire for is asked in another provider's words, or its audio isn't found in the reply.
    #[tokio::test]
    async fn a_voice_is_asked_and_answered_in_mistrals_own_format() {
        let audio = json!({ "audio_data": BASE64_STANDARD.encode(b"RIFF") });
        let server = serve(vec![Reply::json(200, audio)]).await;
        let resolved = ResolvedModel {
            model_id: "voxtral-mini-tts-3-1".into(),
            provider: "mistral".into(),
            api_key: "k".into(),
            base_url: String::new(),
            model: SavedModel::new("voxtral-mini-tts-3-1"),
            provider_config: ModelProvider::default(),
        };
        let host = server.base_url().replace("/v1", "");
        let model = make_speech_wire(&resolved, &host).connect();
        let reply = model
            .call(Speech.make_speech_request("Hello.", "en_paul_neutral"))
            .await;
        assert_eq!(reply.unwrap().audio, b"RIFF");
        let sent = server.requests().remove(0);
        assert_eq!(sent.path(), "/v1/audio/speech");
        assert_eq!(sent.header("authorization"), Some("Bearer k"));
        let body = json!({ "model": "voxtral-mini-tts-3-1", "input": "Hello.", "voice_id": "en_paul_neutral",
                           "response_format": "wav" });
        assert_eq!(sent.json(), body);
    }

    // T1: a saved voice is called gone as Mistral lists it by another id, or an older model is offered a voice it refuses.
    #[tokio::test]
    async fn its_voices_go_by_their_slug_and_older_models_leave_out_the_new_ones() {
        let listing = json!({ "data": [
            { "id": "a3e8", "slug": "en_paul_neutral", "name": "Paul - Neutral", "type": "preset", "languages": ["en-US"] },
            { "id": "b4f9", "slug": "voice_3139", "name": "Ananya", "type": "preset", "languages": ["hi"] },
            { "id": "c5a0", "slug": null, "name": "Mine", "type": "custom", "languages": null },
        ], "next_page_token": null });
        let server = serve(vec![Reply::json(200, listing)]).await;
        let mut wire = Speech.make_voice_lists("k").remove(0);
        assert_eq!(wire.url, "https://api.mistral.ai/v2/audio/voices");
        wire.url = format!("{}/v2/audio/voices", server.root());
        let fetched = wire.fetch().await.unwrap();
        assert_eq!(fetched[2].origin, VoiceOrigin::Own);
        let ids = |model: &str| -> Vec<String> {
            let voices = list_model_voices(&Speech, model, fetched.clone());
            voices.into_iter().map(|voice| voice.id).collect()
        };
        assert_eq!(ids("voxtral-mini-tts-3-1"), ["en_paul_neutral", "voice_3139", "c5a0"]);
        assert_eq!(ids("voxtral-mini-tts-2603"), ["en_paul_neutral", "c5a0"]);
    }

    // A language Mistral doesn't take, alone or in a list, makes it refuse the whole session.
    #[test]
    fn only_languages_it_takes_are_named() {
        let send = |languages: &[&str]| {
            let languages = languages.iter().map(|code| (*code).to_owned()).collect();
            Value::Object(make_hints(languages, vec![]))
        };
        assert_eq!(send(&["hi"]), json!({ "language": "hi" }));
        assert_eq!(send(&["en", "fr"]), json!({ "languages": ["en", "fr"] }));
        for refused in [&["ur"][..], &["hi", "en"], &["en", "fr", "de", "es", "it", "pt"], &[]] {
            assert_eq!(send(refused), json!({}), "{refused:?}");
        }
    }

    // An older realtime model opens a session it can't end a turn in, or gets an upload it doesn't take.
    #[test]
    fn a_realtime_model_streams_only_when_it_can_end_a_turn() {
        let cases = [
            ("voxtral-mini-transcribe-realtime-3-1", true, RECORDED_MODEL),
            ("voxtral-mini-transcribe-realtime-latest", false, RECORDED_MODEL),
            ("voxtral-small-transcribe-3-1", false, "voxtral-small-transcribe-3-1"),
        ];
        for (model_id, streams, recorded) in cases {
            assert_eq!(Speech.describe(model_id).session_limit.is_some(), streams, "{model_id}");
            assert_eq!(get_recorded_model(model_id), recorded);
        }
    }
}
