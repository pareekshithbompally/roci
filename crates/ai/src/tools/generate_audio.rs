//! generate_audio: the chat model writes the words; the Read Aloud voice chosen in Settings › Default Models speaks them.

use std::sync::Arc;
use std::time::Duration;

use futures::future::BoxFuture;
use roci_core::library::gallery::AudioFacts;
use roci_core::speech::{SpeechMark, WAV_MEDIA_TYPE, measure_wav_seconds};
use roci_core::store::Store;
use serde_json::{Value, json};

use super::{AgentTool, Args, MediaKind, ToolContext, ToolResult, ToolResultMeta, ok};
use crate::Result;
use crate::providers::{NewMedia, save_media_asset};

pub const GENERATE_AUDIO_TOOL: &str = "generate_audio";

/// The longest text one call speaks, so a call can't run for many minutes.
const MAX_CHARS: usize = 4_000;
/// A long text takes a while to speak: the bridge waits this long instead of its usual timeout.
const AUDIO_TIMEOUT: Duration = Duration::from_secs(180);

const DESCRIPTION: &str = "Create an audio file of spoken words, only when the user asks for audio, a recording or a voice version. Write exactly the words to speak, as plain sentences (no markdown). It plays in the chat on its own, so add at most one short line.";

/// Text spoken into a WAV file's bytes, its marks on the file's clock, and the voice that spoke it ("Soprano 1.1 · Lily").
#[derive(Debug, Clone, PartialEq)]
pub struct RenderedSpeech {
    pub wav: Vec<u8>,
    pub marks: Vec<SpeechMark>,
    pub voice: Option<String>,
}

/// Speaks text with the Read Aloud engine and voice chosen in Settings; api passes it in.
pub trait AudioGenerator: Send + Sync {
    fn generate_audio<'a>(&'a self, text: &'a str) -> BoxFuture<'a, Result<RenderedSpeech>>;
}

/// The tool for one chat: speaks, then saves the audio as the chat's file.
pub struct GenerateAudioTool {
    generator: Arc<dyn AudioGenerator>,
    store: Store,
}

impl GenerateAudioTool {
    pub fn new(generator: Arc<dyn AudioGenerator>, store: Store) -> Self {
        Self { generator, store }
    }
}

impl AgentTool for GenerateAudioTool {
    fn name(&self) -> &str {
        GENERATE_AUDIO_TOOL
    }

    fn description(&self) -> String {
        DESCRIPTION.into()
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "text": { "type": "string", "minLength": 1, "maxLength": MAX_CHARS, "description": "The words to speak." }
            },
            "required": ["text"]
        })
    }

    fn timeout(&self) -> Option<Duration> {
        Some(AUDIO_TIMEOUT)
    }

    fn deferred(&self) -> bool {
        true
    }

    fn execute<'a>(&'a self, args: Value, _context: &'a ToolContext) -> BoxFuture<'a, Result<ToolResult>> {
        Box::pin(async move {
            let mut args = Args::new(args);
            let text = args.read_text("text", true);
            if let Some(bad) = args.finish_args(GENERATE_AUDIO_TOOL) {
                return Ok(bad);
            }
            let text: String = text.unwrap_or_default().chars().take(MAX_CHARS).collect();
            let spoken = self.generator.generate_audio(&text).await?;
            let duration = measure_wav_seconds(&spoken.wav);
            let media = NewMedia {
                kind: MediaKind::Audio,
                bytes: &spoken.wav,
                media_type: WAV_MEDIA_TYPE,
                duration_seconds: duration,
                meta: serde_json::to_string(&AudioFacts {
                    text: Some(roci_core::speech::text::to_speakable_text(&text)),
                    voice: spoken.voice,
                    marks: spoken.marks,
                })?,
            };
            let saved = save_media_asset(&self.store, media, text).await?;
            // No file path for the model: it would echo it as a link. The audio joins the reply right after this row.
            Ok(ok(
                format!(
                    "Created {} of audio. It already plays in this reply, so don't link, embed or describe where it is saved.",
                    describe_length(duration)
                ),
                ToolResultMeta {
                    media: vec![saved],
                    ..ToolResultMeta::default()
                },
            ))
        })
    }
}

/// "12 seconds", for the model's line.
fn describe_length(seconds: Option<f64>) -> String {
    seconds.map_or_else(
        || "a clip".into(),
        |seconds| format!("{} seconds", seconds.round() as u64),
    )
}
