//! OpenAI's live transcription, as `LiveSession` drives it.

use std::sync::Arc;

use rig_core::ws_client::Frame;
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::transcription::adapters::SessionRequest;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{config, make_hints};
use crate::providers::live::{
    LiveProtocol, LiveSetup, Transcript, encode_base64, make_live_request, make_message, parse_message,
};
use crate::{Error, Result};

/// The one rate OpenAI takes PCM at.
const PCM_RATE: u32 = 24_000;

pub(super) fn is_live_model(model_id: &str) -> bool {
    model_id.starts_with("gpt-live-transcribe")
}

/// What the server says that matters here.
#[derive(Deserialize)]
#[serde(tag = "type")]
enum ServerEvent {
    #[serde(rename = "session.updated")]
    Ready,
    #[serde(rename = "input_audio_buffer.committed")]
    TurnEnded { item_id: String },
    #[serde(rename = "conversation.item.input_audio_transcription.delta")]
    Words { item_id: String, delta: String },
    #[serde(rename = "conversation.item.input_audio_transcription.completed")]
    TurnFinished { item_id: String, transcript: String },
    #[serde(rename = "conversation.item.input_audio_transcription.failed")]
    TurnFailed { error: Failure },
    #[serde(rename = "error")]
    Failed { error: Failure },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct Failure {
    #[serde(default)]
    message: Option<String>,
}

struct OpenAiLive {
    model_id: String,
    /// The languages and terms to expect.
    hints: Map<String, Value>,
}

impl LiveProtocol for OpenAiLive {
    fn pcm_rate(&self) -> u32 {
        PCM_RATE
    }

    /// No turn detection, which this model doesn't have.
    fn make_setup(&self) -> Option<Value> {
        let mut transcription = self.hints.clone();
        transcription.insert("model".into(), json!(self.model_id));
        let input = json!({
            "format": { "type": "audio/pcm", "rate": PCM_RATE },
            "transcription": transcription,
            "turn_detection": null,
        });
        Some(json!({
            "type": "session.update",
            "session": { "type": "transcription", "audio": { "input": input } },
        }))
    }

    fn make_audio(&self, pcm: Vec<u8>) -> Frame {
        make_message(&json!({ "type": "input_audio_buffer.append", "audio": encode_base64(&pcm) }))
    }

    fn make_turn_end(&self) -> Value {
        json!({ "type": "input_audio_buffer.commit" })
    }

    fn read_message(&self, message: &str, transcript: &mut Transcript) -> Result<()> {
        match parse_message(message)? {
            ServerEvent::Ready => transcript.mark_ready(),
            ServerEvent::TurnEnded { item_id } => transcript.name_turn(&item_id),
            ServerEvent::Words { item_id, delta } => transcript.add_words(Some(&item_id), &delta),
            // Turns may finish out of order.
            ServerEvent::TurnFinished {
                item_id,
                transcript: words,
            } => transcript.settle_turn(Some(&item_id), words),
            ServerEvent::TurnFailed { error } | ServerEvent::Failed { error } => {
                return Err(Error::Provider(error.message.unwrap_or_default()));
            }
            ServerEvent::Other => {}
        }
        Ok(())
    }
}

pub(super) fn make_live_setup(resolved: &ResolvedModel, request: SessionRequest) -> Result<LiveSetup> {
    let bearer = format!("Bearer {}", resolved.api_key);
    Ok(LiveSetup {
        request: make_live_request(
            &config(resolved, None).base_url,
            "realtime",
            &[("intent", "transcription".into())],
            ("Authorization", &bearer),
        )?,
        protocol: Arc::new(OpenAiLive {
            model_id: resolved.model_id.clone(),
            hints: make_hints(request.languages, request.terms),
        }),
    })
}
