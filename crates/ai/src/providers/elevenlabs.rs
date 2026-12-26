//! ElevenLabs' speech-to-text: the Scribe models, live and by upload.

use std::sync::Arc;

use futures::future::BoxFuture;
use rig_core::ws_client::Frame;
use roci_core::models::catalog::TermsUse;
use roci_core::models::registry::report::ListedModel;
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::transcription::TimedText;
use roci_core::transcription::adapters::{CloudProfile, PartRequest, SessionRequest};
use roci_core::transcription::audio::SAMPLE_RATE;
use roci_core::transcription::catalog::CLOUD_PART_SECONDS;
use roci_core::transcription::types::TranscriptResult;
use serde::Deserialize;
use serde_json::{Value, json};

use super::live::{
    LiveProtocol, LiveSetup, SESSION_LIMIT, Transcript, encode_base64, make_live_request, make_message, parse_message,
};
use super::transcriber::{TermLimit, Transcriber, UploadShape, UploadWire, fit_terms, make_heard};
use super::{ListConnection, OPENAI_MODELS_PATH, as_array, get_json, trimmed};
use crate::{Error, Result};

const UPLOAD_PATH: &str = "speech-to-text";
const LIVE_PATH: &str = "speech-to-text/realtime";
const KEY_HEADER: &str = "xi-api-key";
/// ElevenLabs lists only its voices' models: these are its documented speech-to-text ones.
const MODELS: &[&str] = &["scribe_v3_live", "scribe_v3", "scribe_v2_realtime", "scribe_v2"];
/// The tighter of what its uploads and live sessions take.
const TERM_LIMIT: TermLimit = TermLimit {
    count: 100,
    each: 50,
    total: 1_000,
};
/// The most words ElevenLabs documents for one term.
const MAX_TERM_WORDS: usize = 5;

/// The models, once the key is known to work.
pub async fn list_models(connection: &ListConnection) -> Result<Vec<ListedModel>> {
    let connection = connection.with_key_header(KEY_HEADER, "");
    let address = format!("{}{OPENAI_MODELS_PATH}", trimmed(&connection.base_url));
    get_json(&address, &connection).await?;
    Ok(MODELS.iter().copied().map(ListedModel::new).collect())
}

fn is_live_model(model_id: &str) -> bool {
    model_id.ends_with("_live") || model_id.ends_with("_realtime")
}

/// The model that hears recorded audio for a live one: the same Scribe.
fn get_recorded_model(model_id: &str) -> &str {
    model_id
        .strip_suffix("_live")
        .or_else(|| model_id.strip_suffix("_realtime"))
        .unwrap_or(model_id)
}

/// The language when only one is spoken, and the terms, as both of its APIs take them.
fn make_hints(languages: &[String], terms: Vec<String>) -> Vec<(&'static str, String)> {
    let mut hints = Vec::new();
    if let [only] = languages {
        let code = only.split('-').next().unwrap_or(only);
        hints.push(("language_code", code.to_owned()));
    }
    let is_sendable = |term: &String| {
        !term.contains(['<', '>', '{', '}', '[', ']', '\\']) && term.split_whitespace().count() <= MAX_TERM_WORDS
    };
    let terms = terms.into_iter().filter(is_sendable).collect();
    hints.extend(fit_terms(terms, &TERM_LIMIT).into_iter().map(|term| ("keyterms", term)));
    hints
}

/// ElevenLabs' speech-to-text models.
pub(crate) struct Speech;

impl Transcriber for Speech {
    fn describe(&self, model_id: &str) -> CloudProfile {
        CloudProfile {
            terms: TermsUse::Prompted,
            part_seconds: CLOUD_PART_SECONDS,
            goes_live: true,
            session_limit: is_live_model(model_id).then_some(SESSION_LIMIT),
        }
    }

    fn transcribe<'a>(
        &'a self,
        resolved: &'a ResolvedModel,
        part: PartRequest,
    ) -> BoxFuture<'a, Result<TranscriptResult>> {
        Box::pin(make_upload_wire(resolved, &part.languages, part.terms).transcribe(part.wav))
    }

    fn make_live_setup(&self, resolved: &ResolvedModel, request: SessionRequest) -> Result<LiveSetup> {
        let mut params = vec![
            ("model_id", resolved.model_id.clone()),
            ("audio_format", format!("pcm_{SAMPLE_RATE}")),
            ("commit_strategy", "manual".into()),
        ];
        params.extend(make_hints(&request.languages, request.terms));
        Ok(LiveSetup {
            request: make_live_request(&resolved.base_url, LIVE_PATH, &params, (KEY_HEADER, &resolved.api_key))?,
            protocol: Arc::new(ElevenLabsLive),
        })
    }
}

/// ElevenLabs' upload. Its own wire, as Rig has no ElevenLabs.
pub(super) fn make_upload_wire(resolved: &ResolvedModel, languages: &[String], terms: Vec<String>) -> UploadWire {
    let model_id = get_recorded_model(&resolved.model_id);
    // Else laughter and footsteps are written among the words.
    let mut fields = vec![("model_id", model_id.to_owned()), ("tag_audio_events", "false".into())];
    fields.extend(make_hints(languages, terms));
    let fields = fields.into_iter().map(|(name, value)| (name.to_owned(), value));
    UploadWire {
        provider: "elevenlabs",
        model: model_id.to_owned(),
        url: format!("{}/{UPLOAD_PATH}", trimmed(&resolved.base_url)),
        headers: vec![(KEY_HEADER, resolved.api_key.clone().into())],
        shape: UploadShape::Fields(fields.collect()),
        read_heard: |reply| {
            let words = as_array(reply.get("words")).iter().filter_map(read_word).collect();
            make_heard(reply["text"].as_str(), words)
        },
    }
}

/// A word and its times; the spaces between words are listed too.
fn read_word(word: &Value) -> Option<TimedText> {
    (word["type"] == "word").then_some(())?;
    Some(TimedText {
        text: word["text"].as_str()?.to_owned(),
        start: word["start"].as_f64()?,
        end: word["end"].as_f64()?,
    })
}

/// A failure has its own type for each reason, and always an `error`.
#[derive(Deserialize)]
struct ServerEvent {
    message_type: String,
    #[serde(default)]
    text: String,
    error: Option<String>,
}

/// Its settings are in the address.
struct ElevenLabsLive;

fn make_chunk(pcm: &[u8], commit: bool) -> Value {
    json!({
        "message_type": "input_audio_chunk",
        "audio_base_64": encode_base64(pcm),
        "commit": commit,
        "sample_rate": SAMPLE_RATE,
    })
}

impl LiveProtocol for ElevenLabsLive {
    fn make_audio(&self, pcm: Vec<u8>) -> Frame {
        make_message(&make_chunk(&pcm, false))
    }

    fn make_turn_end(&self) -> Value {
        make_chunk(&[], true)
    }

    fn read_message(&self, message: &str, transcript: &mut Transcript) -> Result<()> {
        let event: ServerEvent = parse_message(message)?;
        if let Some(error) = event.error {
            return Err(Error::Provider(error));
        }
        match event.message_type.as_str() {
            "session_started" => transcript.mark_ready(),
            "partial_transcript" => transcript.replace_words(event.text),
            "committed_transcript" => transcript.settle_turn(None, event.text),
            _ => {}
        }
        Ok(())
    }
}
