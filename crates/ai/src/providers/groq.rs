//! Groq through Rig's own client (Groq's dialect of the OpenAI wire); its web search is its own `browser_search` tool
//! (`get_web_search_tools`).

use rig_core::driver::Model;
use rig_core::providers::openai::OpenAIConfig;
use rig_core::providers::openai::wire::{Chat, GROQ};
use roci_core::models::registry::sources::ResolvedModel;

/// The key for Groq's API: chat connects it through `http()`, media through Rig's own client.
pub(crate) fn config(resolved: &ResolvedModel) -> OpenAIConfig {
    OpenAIConfig::with_key(&GROQ, resolved.api_key.clone())
}

/// The resolved model on Groq's API.
pub fn create_model(resolved: &ResolvedModel) -> Model<Chat> {
    config(resolved).connect(super::http()).chat(resolved.model_id.clone())
}
