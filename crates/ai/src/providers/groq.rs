//! Groq through Rig's own client; its web search is its own `browser_search` tool.

use rig_core::driver::Model;
use rig_core::providers::openai::OpenAIConfig;
use rig_core::providers::openai::wire::{Chat, GROQ};
use roci_core::models::catalog::TermsUse;
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::transcription::adapters::CloudProfile;
use roci_core::transcription::catalog::CLOUD_PART_SECONDS;

use super::audio::Transcriber;

/// The key for Groq's API: chat connects it through `http()`, media through Rig's own client.
pub(crate) fn config(resolved: &ResolvedModel) -> OpenAIConfig {
    OpenAIConfig::with_key(&GROQ, resolved.api_key.clone())
}

/// The resolved model on Groq's API.
pub fn create_model(resolved: &ResolvedModel) -> Model<Chat> {
    config(resolved).connect(super::http()).chat(resolved.model_id.clone())
}

/// Groq's speech-to-text models: Whisper, which cuts long audio into windows itself.
pub(crate) struct Speech;

impl Transcriber for Speech {
    fn describe(&self, _model_id: &str) -> CloudProfile {
        CloudProfile {
            terms: TermsUse::Prompted,
            part_seconds: CLOUD_PART_SECONDS,
            goes_live: true,
            session_limit: None,
        }
    }
}
