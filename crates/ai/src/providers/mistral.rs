//! Mistral through Rig's own client (Mistral's dialect of the OpenAI wire), and its Voxtral speech-to-text.

mod live;

use futures::future::BoxFuture;
use rig_core::driver::Model;
use rig_core::http_client::{MultipartForm, Request};
use rig_core::providers::openai::OpenAIConfig;
use rig_core::providers::openai::wire::{Chat, MISTRAL};
use roci_core::models::catalog::TermsUse;
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::transcription::adapters::{CloudProfile, PartRequest, SessionRequest};
use roci_core::transcription::catalog::CLOUD_PART_SECONDS;
use roci_core::transcription::types::TranscriptResult;
use serde_json::{Map, Value, json};

use super::audio::{TermLimit, Transcriber, fit_terms, make_wav_part, send_form, send_upload};
use super::live::{LiveSetup, SESSION_LIMIT};
use super::{as_array, trimmed};
use crate::{Error, Result};

const UPLOAD_PATH: &str = "v1/audio/transcriptions";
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

/// Mistral's speech-to-text models.
pub(crate) struct Speech;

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
