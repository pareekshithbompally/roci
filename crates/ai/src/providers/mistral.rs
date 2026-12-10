//! Mistral through Rig's own client (Mistral's dialect of the OpenAI wire).

use rig_core::driver::Model;
use rig_core::providers::openai::OpenAIConfig;
use rig_core::providers::openai::wire::{Chat, MISTRAL};
use roci_core::models::registry::sources::ResolvedModel;

/// The key for Mistral's API: chat connects it through `http()`, media through Rig's own client.
pub(crate) fn config(resolved: &ResolvedModel) -> OpenAIConfig {
    OpenAIConfig::with_key(&MISTRAL, resolved.api_key.clone())
}

/// The resolved model on Mistral's API.
pub fn create_model(resolved: &ResolvedModel) -> Model<Chat> {
    config(resolved).connect(super::http()).chat(resolved.model_id.clone())
}
