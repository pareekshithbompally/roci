//! OpenAI through Rig's own client: chat (web search on the Responses API, thinking summaries) and image pixel sizes.

mod live;

use futures::future::BoxFuture;
use rig_core::DynModel;
use rig_core::completion::ProviderOptions;
use rig_core::operation::Completion;
use rig_core::providers::openai::OpenAIConfig;
use rig_core::providers::openai::extension::{OpenAiOptions, ReasoningSummary};
use rig_core::transcription::{TranscriptionRequest, TranscriptionRequestBuilder};
use roci_core::models::catalog::TermsUse;
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::speech::VoiceOption;
use roci_core::transcription::adapters::{CloudProfile, PartRequest, SessionRequest};
use roci_core::transcription::catalog::CLOUD_PART_SECONDS;
use roci_core::transcription::types::TranscriptResult;
use serde_json::{Map, Value, json};

use super::ImageAspectRatio;
use super::live::{LiveSetup, SESSION_LIMIT};
use super::speaker::{Speaker, make_voices};
use super::transcriber::{PART_FILE_NAME, Transcriber, make_upload, send_upload};
use crate::Result;

/// OpenAI's voices, its default first: it has no list to ask for, so `scripts/check-voices.py` checks these.
const VOICES: &[(&str, &str)] = &[
    ("alloy", "Alloy"),
    ("ash", "Ash"),
    ("ballad", "Ballad"),
    ("cedar", "Cedar"),
    ("coral", "Coral"),
    ("echo", "Echo"),
    ("fable", "Fable"),
    ("marin", "Marin"),
    ("nova", "Nova"),
    ("onyx", "Onyx"),
    ("sage", "Sage"),
    ("shimmer", "Shimmer"),
    ("verse", "Verse"),
];
/// How its first speech models' ids begin, and the voices made after them, which they don't speak in.
const FIRST_MODELS: &str = "tts-1";
const LATER_VOICES: &[&str] = &["ballad", "verse", "marin", "cedar"];

/// The key and address for OpenAI's API: chat connects it through `http()`, media through Rig's own client.
pub(crate) fn config(resolved: &ResolvedModel, base_url: Option<&str>) -> OpenAIConfig {
    // The system prompt goes as a message: OpenAI's `instructions` field can't carry the cache point after it.
    let config = OpenAIConfig::new(resolved.api_key.clone()).with_system_instructions_as_messages();
    match base_url {
        Some(url) => config.with_base_url(url),
        None => config,
    }
}

/// The resolved model on OpenAI's API; `web_search` picks the Responses API, which carries OpenAI's web search tool.
pub fn create_model(resolved: &ResolvedModel, web_search: bool) -> DynModel<Completion> {
    make_model(resolved, web_search, None)
}

pub(crate) fn make_model(resolved: &ResolvedModel, web_search: bool, base_url: Option<&str>) -> DynModel<Completion> {
    let client = config(resolved, base_url).connect(super::http());
    if web_search {
        client.responses(resolved.model_id.clone()).into()
    } else {
        client.completion(resolved.model_id.clone()).into()
    }
}

/// OpenAI returns a thinking model's thoughts only when asked: its reasoning summary, chosen by the model.
pub(crate) fn make_show_thinking() -> ProviderOptions {
    ProviderOptions::new().set(OpenAiOptions::new().reasoning_summary(ReasoningSummary::Auto))
}

/// The pixel size OpenAI takes closest to each shape.
pub fn get_image_size(aspect: ImageAspectRatio) -> (u32, u32) {
    match aspect {
        ImageAspectRatio::Square => (1024, 1024),
        ImageAspectRatio::Wide | ImageAspectRatio::Landscape => (1536, 1024),
        ImageAspectRatio::Tall | ImageAspectRatio::Portrait => (1024, 1536),
    }
}

/// The GPT speech models answer longer audio with a fraction of its words.
const GPT_PART_SECONDS: usize = 30;
/// The model that hears recorded audio for the live one.
const RECORDED_MODEL: &str = "gpt-transcribe";

/// OpenAI's speech models, both ways.
pub(crate) struct Speech;

impl Speaker for Speech {
    fn list_voices(&self, _model_id: &str) -> Vec<VoiceOption> {
        make_voices(VOICES, None)
    }

    fn takes_voice(&self, model_id: &str, voice: &VoiceOption) -> bool {
        !model_id.starts_with(FIRST_MODELS) || !LATER_VOICES.contains(&voice.id.as_str())
    }
}

impl Transcriber for Speech {
    fn describe(&self, model_id: &str) -> CloudProfile {
        // Whisper cuts long audio into windows itself; the speaker-labelling model rejects a prompt.
        let windows_itself = model_id.starts_with("whisper");
        let refuses_terms = model_id.contains("diarize");
        CloudProfile {
            terms: if refuses_terms {
                TermsUse::Corrected
            } else {
                TermsUse::Prompted
            },
            part_seconds: if windows_itself {
                CLOUD_PART_SECONDS
            } else {
                GPT_PART_SECONDS
            },
            goes_live: true,
            session_limit: live::is_live_model(model_id).then_some(SESSION_LIMIT),
        }
    }

    /// GPT Transcribe takes every language and term as a list; the older models take one language and a prompt.
    fn make_request(&self, model_id: &str, part: PartRequest) -> TranscriptionRequest {
        if !model_id.starts_with("gpt-transcribe") {
            return make_upload(self.describe(model_id), part);
        }
        TranscriptionRequestBuilder::new(part.wav)
            .filename(PART_FILE_NAME.to_owned())
            .additional_params(Value::Object(make_hints(part.languages, part.terms)))
            .build()
    }

    /// The live model takes no upload: a recorded part goes to its counterpart that does.
    fn transcribe<'a>(
        &'a self,
        resolved: &'a ResolvedModel,
        part: PartRequest,
    ) -> BoxFuture<'a, Result<TranscriptResult>> {
        let model_id = if live::is_live_model(&resolved.model_id) {
            RECORDED_MODEL
        } else {
            &resolved.model_id
        };
        Box::pin(send_upload(resolved, model_id, self.make_request(model_id, part)))
    }

    fn make_live_setup(&self, resolved: &ResolvedModel, request: SessionRequest) -> Result<LiveSetup> {
        live::make_live_setup(resolved, request)
    }
}

/// The terms and languages as the lists GPT Transcribe and its live model read.
fn make_hints(languages: Vec<String>, terms: Vec<String>) -> Map<String, Value> {
    let mut hints = Map::new();
    // One term with these characters makes OpenAI refuse the whole request.
    let is_sendable = |term: &String| !term.contains(['<', '>', '\r', '\n']);
    let keywords: Vec<String> = terms.into_iter().filter(is_sendable).collect();
    if !keywords.is_empty() {
        hints.insert("keywords".into(), json!(keywords));
    }
    if !languages.is_empty() {
        hints.insert("languages".into(), json!(languages));
    }
    hints
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::speaker::list_model_voices;
    use crate::providers::test_server::{Reply, serve};
    use roci_core::models::registry::{ModelProvider, SavedModel};

    fn resolved() -> ResolvedModel {
        ResolvedModel {
            model_id: "gpt-image-1".into(),
            provider: "openai".into(),
            api_key: "sk".into(),
            base_url: String::new(),
            model: SavedModel::new("gpt-image-1"),
            provider_config: ModelProvider::default(),
        }
    }

    // T1: OpenAI's first speech models are offered voices they refuse.
    #[test]
    fn its_first_speech_models_leave_out_the_later_voices() {
        let count = |model: &str| list_model_voices(&Speech, model, Vec::new()).len();
        assert_eq!(
            (count("gpt-4o-mini-tts"), count("tts-1"), count("tts-1-hd")),
            (13, 9, 9)
        );
    }

    #[tokio::test]
    async fn web_search_takes_the_responses_api() {
        let server = serve(vec![Reply::json(500, json!({})), Reply::json(500, json!({}))]).await;
        let model = |web: bool| make_model(&resolved(), web, Some(&server.base_url()));
        let mut request = rig_core::completion::CompletionRequest::new("hi").preamble("Be brief.");
        request.model = Some("gpt-6-luna".into());
        request.cache_points = vec![rig_core::completion::CachePoint::System];
        let _ = model(true).call(request).await;
        let sent = server.requests().remove(0);
        assert_eq!(sent.path(), "/v1/responses");
        // The system prompt is marked, so a new chat reuses it.
        let system = &sent.json()["input"][0];
        assert_eq!(system["content"][0]["text"], "Be brief.");
        assert_eq!(
            system["content"][0]["prompt_cache_breakpoint"],
            json!({ "mode": "explicit" })
        );
    }

    // The terms and languages are left out of the upload, or sent under names OpenAI doesn't read.
    #[tokio::test]
    async fn gpt_transcribe_hears_every_term_and_language() {
        let server = serve(vec![Reply::json(200, json!({ "text": "नमस्ते Roci" }))]).await;
        let part = PartRequest {
            wav: b"RIFF".to_vec(),
            languages: vec!["hi".into(), "en".into()],
            terms: vec!["Roci".into()],
        };
        let client = config(&resolved(), Some(&server.base_url())).client();
        let model: DynModel<rig_core::operation::Transcription> = client.transcription("gpt-transcribe").into();
        let reply = model.call(Speech.make_request("gpt-transcribe", part)).await.unwrap();
        assert_eq!(reply.text, "नमस्ते Roci");
        let sent = server.requests().remove(0).body;
        assert_eq!(sent.matches("name=\"languages[]\"").count(), 2);
        assert_eq!(sent.matches("name=\"keywords[]\"").count(), 1);
        assert!(!sent.contains("name=\"language\"") && !sent.contains("name=\"prompt\""));
    }
}
