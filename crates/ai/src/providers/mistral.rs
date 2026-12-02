//! Mistral through Rig's own client (Mistral's dialect of the OpenAI wire).

use rig_core::driver::Model;
use rig_core::providers::openai::OpenAIConfig;
use rig_core::providers::openai::wire::{Chat, MISTRAL};
use roci_core::models::registry::sources::ResolvedModel;

/// The resolved model on Mistral's API.
pub fn create_model(resolved: &ResolvedModel) -> Model<Chat> {
    OpenAIConfig::with_key(&MISTRAL, resolved.api_key.clone())
        .client()
        .chat(resolved.model_id.clone())
}
