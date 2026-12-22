//! Mistral's live transcription, as `LiveSession` drives it.

use std::sync::Arc;

use rig_core::ws_client::Frame;
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::transcription::adapters::SessionRequest;
use roci_core::transcription::audio::SAMPLE_RATE;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{config, make_hints};
use crate::providers::live::{
    LiveProtocol, LiveSetup, Transcript, encode_base64, make_live_request, make_message, parse_message,
};
use crate::{Error, Result};

const LIVE_PATH: &str = "v1/audio/transcriptions/realtime";

/// The model documented to say when a turn's last words are out; the realtime ones before it aren't.
pub(super) fn is_live_model(model_id: &str) -> bool {
    model_id.starts_with("voxtral-mini-transcribe-realtime-3-1")
}

/// What the server says that matters here.
#[derive(Deserialize)]
#[serde(tag = "type")]
enum ServerEvent {
    #[serde(rename = "session.updated")]
    Ready,
    #[serde(rename = "transcription.text.delta")]
    Words { text: String },
    #[serde(rename = "transcription.flush_done")]
    TurnFinished,
    #[serde(rename = "error")]
    Failed { error: Failure },
    #[serde(other)]
    Other,
}

/// Its message is text, or an object with the details.
#[derive(Deserialize)]
struct Failure {
    #[serde(default)]
    message: Value,
}

impl Failure {
    fn into_reason(self) -> String {
        match self.message {
            Value::String(reason) => reason,
            details => details.to_string(),
        }
    }
}

struct MistralLive {
    /// The languages and terms to expect.
    hints: Map<String, Value>,
}

impl LiveProtocol for MistralLive {
    fn speaks_first(&self) -> bool {
        true
    }

    fn make_setup(&self) -> Option<Value> {
        let mut session = self.hints.clone();
        let format = json!({ "encoding": "pcm_s16le", "sample_rate": SAMPLE_RATE });
        session.insert("audio_format".into(), format);
        Some(json!({ "type": "session.update", "session": session }))
    }

    fn make_audio(&self, pcm: Vec<u8>) -> Frame {
        make_message(&json!({ "type": "input_audio.append", "audio": encode_base64(&pcm) }))
    }

    fn make_turn_end(&self) -> Value {
        json!({ "type": "input_audio.flush_now" })
    }

    fn read_message(&self, message: &str, transcript: &mut Transcript) -> Result<()> {
        match parse_message(message)? {
            ServerEvent::Ready => transcript.mark_ready(),
            ServerEvent::Words { text } => transcript.add_words(None, &text),
            ServerEvent::TurnFinished => transcript.finish_turn(),
            ServerEvent::Failed { error } => return Err(Error::Provider(error.into_reason())),
            ServerEvent::Other => {}
        }
        Ok(())
    }
}

pub(super) fn make_live_setup(resolved: &ResolvedModel, request: SessionRequest) -> Result<LiveSetup> {
    let bearer = format!("Bearer {}", resolved.api_key);
    Ok(LiveSetup {
        request: make_live_request(
            &config(resolved).base_url,
            LIVE_PATH,
            &[("model", resolved.model_id.clone())],
            ("Authorization", &bearer),
        )?,
        protocol: Arc::new(MistralLive {
            hints: make_hints(request.languages, request.terms),
        }),
    })
}
