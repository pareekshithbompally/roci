//! Mistral through Rig's own client (Mistral's dialect of the OpenAI wire).

use rig_core::driver::Model;
use rig_core::providers::openai::wire::{Chat, MISTRAL};
use rig_core::providers::openai::{OpenAI, OpenAIConfig};
use roci_core::models::registry::sources::ResolvedModel;

/// Rig's client on Mistral's API.
pub(crate) fn client(resolved: &ResolvedModel) -> OpenAI {
    OpenAIConfig::with_key(&MISTRAL, resolved.api_key.clone()).client()
}

/// The resolved model on Mistral's API.
pub fn create_model(resolved: &ResolvedModel) -> Model<Chat> {
    client(resolved).chat(resolved.model_id.clone())
}
