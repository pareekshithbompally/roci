//! Gemini's live transcription, as `LiveSession` drives it.

use std::sync::Arc;
use std::time::Duration;

use rig_core::ws_client::Frame;
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::transcription::adapters::SessionRequest;
use serde::Deserialize;
use serde_json::{Value, json};

use super::list_locales;
use crate::Result;
use crate::providers::live::{
    LiveProtocol, LiveSetup, Transcript, encode_base64, make_live_request, make_message, parse_message,
};

/// Google ends a session after 10 minutes; the next pause after this moves on in time.
pub(super) const SESSION_LIMIT: Duration = Duration::from_secs(8 * 60);
/// The Live API isn't under the REST API's address.
const LIVE_URL: &str = "https://generativelanguage.googleapis.com/ws";
const LIVE_METHOD: &str = "google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent";

/// `gemini-transcribe-live-1`; Google's other live models hold a conversation.
pub(super) fn is_live_model(model_id: &str) -> bool {
    model_id.contains("transcribe") && model_id.contains("live")
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerMessage {
    setup_complete: Option<Value>,
    server_content: Option<ServerContent>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerContent {
    interim_input_transcription: Option<Words>,
    input_transcription: Option<Words>,
    #[serde(default)]
    generation_complete: bool,
    #[serde(default)]
    turn_complete: bool,
}

#[derive(Deserialize)]
struct Words {
    #[serde(default)]
    text: String,
}

struct GeminiLive {
    model_id: String,
    request: SessionRequest,
}

impl LiveProtocol for GeminiLive {
    /// Turns are marked from this side, so none is cut where Google hears a pause.
    fn make_setup(&self) -> Option<Value> {
        Some(json!({
            "setup": {
                "model": format!("models/{}", self.model_id),
                "generationConfig": { "responseModalities": ["TEXT"] },
                "realtimeInputConfig": { "automaticActivityDetection": { "disabled": true } },
                "inputAudioTranscription": {
                    "languageCodes": list_locales(&self.request.languages),
                    "customVocabulary": self.request.terms,
                },
            },
        }))
    }

    fn make_audio(&self, pcm: Vec<u8>) -> Frame {
        let audio = json!({ "data": encode_base64(&pcm), "mimeType": "audio/pcm;rate=16000" });
        make_message(&json!({ "realtimeInput": { "audio": audio } }))
    }

    fn make_turn_start(&self) -> Option<Value> {
        Some(json!({ "realtimeInput": { "activityStart": {} } }))
    }

    fn make_turn_end(&self) -> Value {
        json!({ "realtimeInput": { "activityEnd": {} } })
    }

    fn read_message(&self, message: &str, transcript: &mut Transcript) -> Result<()> {
        let message: ServerMessage = parse_message(message)?;
        if message.setup_complete.is_some() {
            transcript.mark_ready();
        }
        let Some(content) = message.server_content else {
            return Ok(());
        };
        if let Some(words) = content.interim_input_transcription {
            transcript.replace_words(words.text);
        }
        if let Some(words) = content.input_transcription {
            transcript.settle_turn(None, words.text);
        } else if content.generation_complete || content.turn_complete {
            // A turn without words ends with this alone.
            transcript.answer_turn();
        }
        Ok(())
    }
}

pub(super) fn make_live_setup(resolved: &ResolvedModel, request: SessionRequest) -> Result<LiveSetup> {
    Ok(LiveSetup {
        request: make_live_request(LIVE_URL, LIVE_METHOD, &[], ("x-goog-api-key", &resolved.api_key))?,
        protocol: Arc::new(GeminiLive {
            model_id: resolved.model_id.clone(),
            request,
        }),
    })
}
