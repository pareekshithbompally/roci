//! Mistral through Rig's own client (Mistral's dialect of the OpenAI wire), and its Voxtral models, which hear and speak.

mod live;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use futures::future::BoxFuture;
use rig_core::DynModel;
use rig_core::driver::Model;
use rig_core::http_client::{MultipartForm, Request};
use rig_core::operation::AudioGeneration;
use rig_core::providers::openai::OpenAIConfig;
use rig_core::providers::openai::wire::{Chat, MISTRAL};
use roci_core::models::catalog::TermsUse;
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::speech::VoiceOption;
use roci_core::transcription::adapters::{CloudProfile, PartRequest, SessionRequest};
use roci_core::transcription::catalog::CLOUD_PART_SECONDS;
use roci_core::transcription::types::TranscriptResult;
use serde_json::{Map, Value, json};

use super::audio::{TermLimit, Transcriber, fit_terms, make_wav_part, send_form, send_upload};
use super::live::{LiveSetup, SESSION_LIMIT};
use super::speaker::{Speaker, SpeechWire, make_voices};
use super::{as_array, trimmed};
use crate::{Error, Result};

const UPLOAD_PATH: &str = "v1/audio/transcriptions";
const SPEECH_PATH: &str = "v1/audio/speech";
/// The voices every Voxtral speaks in, its default first: id, then name.
const VOICES: &[(&str, &str)] = &[
    ("en_paul_neutral", "Paul, English (US)"),
    ("gb_jane_neutral", "Jane, English (UK)"),
    ("gb_oliver_neutral", "Oliver, English (UK)"),
    ("fr_marie_neutral", "Marie (neutral), French"),
];
/// The ones that came with Voxtral 3.
const VOXTRAL_3_VOICES: &[(&str, &str)] = &[
    ("voice_478", "Sheila, English (US)"),
    ("voice_447", "Margaret, English (US)"),
    ("voice_485", "Rob, English (US)"),
    ("voice_3150", "James, English (US)"),
    ("voice_1787", "Mary, English (UK)"),
    ("voice_1786", "Sky, English (UK)"),
    ("voice_1788", "David, English (UK)"),
    ("voice_590", "Harriet, English (UK)"),
    ("voice_591", "Fred, English (UK)"),
    ("voice_3149", "Hugo, English (UK)"),
    ("voice_3147", "Howard, English (UK)"),
    ("voice_592", "Marie, French"),
    ("voice_3137", "Manon, French"),
    ("voice_589", "Lea, French"),
    ("voice_3141", "Camille, French"),
    ("voice_3159", "Julien, French"),
    ("voice_3161", "Baptiste, French"),
    ("voice_483", "Elena, Spanish"),
    ("voice_481", "Heidi, German"),
    ("voice_3158", "Jonas, German"),
    ("voice_482", "Lorenzo, Italian"),
    ("voice_480", "Gabriela, Portuguese"),
    ("voice_479", "Maryam, Arabic"),
    ("voice_3143", "Jordi, Catalan"),
    ("voice_3139", "Ananya, Hindi"),
    ("voice_3153", "Himanshu, Hindi"),
    ("voice_3146", "Olivia, Hungarian"),
    ("voice_3133", "Haruto, Japanese"),
    ("voice_3136", "Sung, Korean"),
    ("voice_3135", "Jin, Korean"),
    ("voice_3145", "Lotte, Dutch"),
    ("voice_3160", "Willem, Dutch"),
    ("voice_3157", "Wouter, Flemish"),
    ("voice_3134", "Lars, Norwegian"),
    ("voice_3154", "Leon, Polish"),
    ("voice_3155", "Irina, Romanian"),
    ("voice_3132", "Tatiana, Russian"),
    ("voice_3156", "Dmitri, Russian"),
    ("voice_3138", "Oran, Turkish"),
    ("voice_3140", "Taras, Ukrainian"),
    ("voice_3144", "Huong, Vietnamese"),
    ("voice_3142", "Mei, Chinese"),
    ("voice_3162", "Ka-Yan, Cantonese"),
];
/// The model that hears recorded audio for a realtime one, which takes no upload.
const RECORDED_MODEL: &str = "voxtral-mini-transcribe-3-1";
/// Terms share the model's 65,536 tokens with the audio, of which a session's 50 minutes take over half.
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
    fn list_voices(&self, model_id: &str) -> Vec<VoiceOption> {
        let is_third = model_id.contains("tts-3") || model_id.ends_with("latest");
        let newer = if is_third { VOXTRAL_3_VOICES } else { &[] };
        make_voices(VOICES.iter().chain(newer).copied())
    }

    fn create_model(&self, resolved: &ResolvedModel) -> Result<DynModel<AudioGeneration>> {
        Ok(make_speech_wire(resolved, &config(resolved).base_url).connect())
    }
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
            return Box::pin(transcribe_part(resolved, model_id, part));
        }
        Box::pin(send_upload(resolved, model_id, self.make_request(model_id, part)))
    }

    fn make_live_setup(&self, resolved: &ResolvedModel, request: SessionRequest) -> Result<LiveSetup> {
        live::make_live_setup(resolved, request)
    }
}

/// Uploads one part with its hints. Rig's own upload names a list's fields `name[]`, and Mistral's are `name`.
async fn transcribe_part(resolved: &ResolvedModel, model_id: &str, part: PartRequest) -> Result<TranscriptResult> {
    let form = MultipartForm::new().text("model", model_id);
    let form = make_hints(part.languages, part.terms)
        .iter()
        .fold(form, add_hint)
        .part(make_wav_part("file", part.wav)?);
    let request = Request::post(format!("{}/{UPLOAD_PATH}", trimmed(&config(resolved).base_url)))
        .header("Authorization", format!("Bearer {}", resolved.api_key))
        .body(form)
        .map_err(|error| Error::InvalidInput(error.to_string()))?;
    let reply = send_form(request).await?;
    Ok(TranscriptResult::from_text(reply["text"].as_str().unwrap_or_default()))
}

/// A list goes as one field for each item.
fn add_hint(form: MultipartForm, (name, value): (&String, &Value)) -> MultipartForm {
    if let Some(only) = value.as_str() {
        return form.text(name, only);
    }
    let items = as_array(Some(value)).iter().filter_map(Value::as_str);
    items.fold(form, |form, item| form.text(name, item))
}

#[cfg(test)]
mod tests {
    use super::*;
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
