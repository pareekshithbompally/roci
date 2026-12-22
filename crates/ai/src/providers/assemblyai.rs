//! AssemblyAI's speech-to-text: its live sessions, and its upload that answers at once.

use std::sync::Arc;

use futures::future::BoxFuture;
use rig_core::http_client::multipart::Part;
use rig_core::http_client::{MultipartForm, Request};
use roci_core::models::catalog::TermsUse;
use roci_core::models::registry::report::ListedModel;
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::transcription::TimedText;
use roci_core::transcription::adapters::{CloudProfile, PartRequest, SessionRequest};
use roci_core::transcription::audio::SAMPLE_RATE;
use roci_core::transcription::catalog::CLOUD_PART_SECONDS;
use roci_core::transcription::language::find_language_hint;
use roci_core::transcription::types::TranscriptResult;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::audio::{TermLimit, Transcriber, fit_terms, make_timed, make_wav_part, send_form};
use super::live::{LiveProtocol, LiveSetup, SESSION_LIMIT, Transcript, make_live_request, parse_message};
use super::{ListConnection, as_array, get_json, trimmed};
use crate::{Error, Result};

/// Live sessions and uploads each have their own address.
const LIVE_URL: &str = "https://streaming.assemblyai.com/v3";
const UPLOAD_URL: &str = "https://sync.assemblyai.com/v1/transcribe";
/// The one model that takes uploads.
const RECORDED_MODEL: &str = "universal-3-6-pro";
/// AssemblyAI has no list of its speech models: these are its documented live ones.
const MODELS: &[&str] = &[
    "assemblyai-stt-3-7-realtime",
    "assemblyai-stt-3-7-realtime-agent",
    "universal-3-6-pro",
];
const TERM_LIMIT: TermLimit = TermLimit {
    count: 100,
    each: 50,
    total: 5_000,
};
const LANGUAGES: &[&str] = &[
    "af", "ar", "yue", "ca", "da", "nl", "en", "et", "fi", "fr", "gl", "de", "he", "hi", "it", "ja", "ko", "zh", "mr",
    "no", "nn", "fa", "pt", "ro", "ru", "es", "sv", "tr", "ur", "vi", "xh", "zu",
];

/// The models, once the key is known to work.
pub async fn list_models(connection: &ListConnection) -> Result<Vec<ListedModel>> {
    let connection = connection.with_key_header("Authorization", "");
    let address = format!("{}/transcript?limit=1", trimmed(&connection.base_url));
    get_json(&address, &connection).await?;
    Ok(MODELS.iter().copied().map(ListedModel::new).collect())
}

/// The language and terms as both of its APIs take them. Several languages are left to the model, as its docs advise.
fn make_hints(languages: &[String], terms: Vec<String>) -> Map<String, Value> {
    let mut hints = Map::new();
    if let [only] = languages
        && let Some(code) = find_language_hint(LANGUAGES, only)
    {
        hints.insert("language_codes".into(), json!([code]));
    }
    let terms = fit_terms(terms, &TERM_LIMIT);
    if !terms.is_empty() {
        hints.insert("keyterms_prompt".into(), json!(terms));
    }
    hints
}

/// AssemblyAI's speech-to-text models.
pub(crate) struct Speech;

impl Transcriber for Speech {
    fn describe(&self, _model_id: &str) -> CloudProfile {
        CloudProfile {
            terms: TermsUse::Prompted,
            part_seconds: CLOUD_PART_SECONDS,
            goes_live: true,
            session_limit: Some(SESSION_LIMIT),
        }
    }

    fn transcribe<'a>(
        &'a self,
        resolved: &'a ResolvedModel,
        part: PartRequest,
    ) -> BoxFuture<'a, Result<TranscriptResult>> {
        Box::pin(transcribe_part(resolved, part))
    }

    fn make_live_setup(&self, resolved: &ResolvedModel, request: SessionRequest) -> Result<LiveSetup> {
        let mut params = vec![
            ("speech_model", resolved.model_id.clone()),
            ("encoding", "pcm_s16le".into()),
            ("sample_rate", SAMPLE_RATE.to_string()),
        ];
        let hints = make_hints(&request.languages, request.terms);
        params.extend(hints.iter().map(|(name, value)| (name.as_str(), value.to_string())));
        Ok(LiveSetup {
            request: make_live_request(LIVE_URL, "ws", &params, ("Authorization", &resolved.api_key))?,
            protocol: Arc::new(AssemblyAiLive),
        })
    }
}

async fn transcribe_part(resolved: &ResolvedModel, part: PartRequest) -> Result<TranscriptResult> {
    let mut settings = make_hints(&part.languages, part.terms);
    settings.insert("timestamps".into(), json!(true));
    let json_type = "application/json"
        .parse()
        .map_err(|_| Error::InvalidInput("application/json isn't a media type".into()))?;
    let form = MultipartForm::new()
        .part(Part::text("config", Value::Object(settings).to_string()).content_type(json_type))
        .part(make_wav_part("audio", part.wav)?);
    let request = Request::post(UPLOAD_URL)
        .header("Authorization", &resolved.api_key)
        .header("X-AAI-Model", RECORDED_MODEL)
        .body(form)
        .map_err(|error| Error::InvalidInput(error.to_string()))?;
    let reply = send_form(request).await?;
    let words = as_array(reply.get("words")).iter().filter_map(read_word).collect();
    Ok(make_timed(reply["text"].as_str().unwrap_or_default(), words))
}

/// A word and its times, which come in milliseconds.
fn read_word(word: &Value) -> Option<TimedText> {
    Some(TimedText {
        text: word["text"].as_str()?.to_owned(),
        start: word["start"].as_f64()? / 1_000.0,
        end: word["end"].as_f64()? / 1_000.0,
    })
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum ServerEvent {
    Begin,
    Turn {
        transcript: String,
        end_of_turn: bool,
    },
    Error {
        error: String,
    },
    #[serde(other)]
    Other,
}

/// Its settings are in the address.
struct AssemblyAiLive;

impl LiveProtocol for AssemblyAiLive {
    fn make_turn_end(&self) -> Value {
        json!({ "type": "ForceEndpoint" })
    }

    /// It ends turns itself too, so only the end says there are no more.
    fn make_goodbye(&self) -> Option<Value> {
        Some(json!({ "type": "Terminate" }))
    }

    fn read_message(&self, message: &str, transcript: &mut Transcript) -> Result<()> {
        match parse_message(message)? {
            ServerEvent::Begin => transcript.mark_ready(),
            ServerEvent::Turn {
                transcript: words,
                end_of_turn: true,
            } => transcript.settle_turn(None, words),
            ServerEvent::Turn { transcript: words, .. } => transcript.replace_words(words),
            ServerEvent::Error { error } => return Err(Error::Provider(error)),
            ServerEvent::Other => {}
        }
        Ok(())
    }
}
