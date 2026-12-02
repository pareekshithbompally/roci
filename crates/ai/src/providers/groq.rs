//! Groq through Rig's own client (Groq's dialect of the OpenAI wire); its web search is its own `browser_search` tool
//! (`get_web_search_tools`).

use rig_core::driver::Model;
use rig_core::providers::openai::OpenAIConfig;
use rig_core::providers::openai::wire::{Chat, GROQ};
use roci_core::models::registry::sources::ResolvedModel;

/// The resolved model on Groq's API.
pub fn create_model(resolved: &ResolvedModel) -> Model<Chat> {
    OpenAIConfig::with_key(&GROQ, resolved.api_key.clone())
        .client()
        .chat(resolved.model_id.clone())
}
