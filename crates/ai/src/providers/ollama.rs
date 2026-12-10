//! Ollama, on this device or another (`local:ollama`, any server named as Ollama) and Ollama's hosted models (Ollama
//! (Remote)), through Rig's native Ollama client: its `/api/chat`, the route that holds a reply to a JSON schema
//! (`format`), takes the thinking level (`think`) and keeps thinking out of the answer. Its model lists stay on the
//! OpenAI-compatible module (`openai_compatible::list_ollama_models`).

use rig_core::providers::ollama::OllamaConfig;
use roci_core::models::registry::sources::{REMOTE_OLLAMA_PROVIDER, ResolvedModel, find_server_app};

use super::openai_compatible::LOCAL_SERVER_DEFAULT_API_KEY;
use super::{ProviderModel, root_of};

/// The server app id Ollama is saved under.
const OLLAMA_APP: &str = "ollama";

/// Whether `resolved` runs on Ollama: Ollama (Remote), or a server the user runs that is named as Ollama.
pub fn serves(resolved: &ResolvedModel) -> bool {
    resolved.provider == REMOTE_OLLAMA_PROVIDER
        || find_server_app(&resolved.provider, resolved.provider_config.server_app.as_deref())
            .is_some_and(|app| app.id == OLLAMA_APP)
}

/// The resolved model on Ollama's native chat, at its server's root (its saved address ends in the OpenAI-compatible
/// `/v1`). A key goes only when the user gave one: a local server's placeholder key stays home.
pub fn create_model(resolved: &ResolvedModel) -> ProviderModel {
    let mut config = OllamaConfig::new().with_base_url(root_of(&resolved.base_url));
    let key = resolved.api_key.trim();
    if !key.is_empty() && key != LOCAL_SERVER_DEFAULT_API_KEY {
        config = config.with_api_key(key.to_string());
    }
    ProviderModel::plain(
        config
            .connect(super::http())
            .native_completion(resolved.model_id.clone()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::{ModelOptions, Runtimes, create_model};
    use roci_core::models::registry::{ModelProvider, SavedModel};

    fn resolved(provider: &str, server_app: Option<&str>) -> ResolvedModel {
        ResolvedModel {
            model_id: "qwen3".into(),
            provider: provider.into(),
            api_key: String::new(),
            base_url: "http://127.0.0.1:11434/v1".into(),
            model: SavedModel::new("qwen3"),
            provider_config: ModelProvider {
                server_app: server_app.map(str::to_string),
                ..Default::default()
            },
        }
    }

    /// Ollama on this device, a server named as Ollama elsewhere, and Ollama (Remote) take Ollama's own client and write
    /// a schema into the instructions; other servers and providers don't.
    #[test]
    fn ollama_is_routed_to_its_own_client() {
        let cases = [
            (resolved("local:ollama", None), true),
            (resolved("local:mac-mini.ts.net", Some("ollama")), true),
            (resolved(REMOTE_OLLAMA_PROVIDER, None), true),
            (resolved("local:lmstudio", None), false),
            (resolved("openai", None), false),
        ];
        for (model, ollama) in cases {
            assert_eq!(serves(&model), ollama, "{}", model.provider);
            let created = create_model(&model, &ModelOptions::default(), &Runtimes::default()).unwrap();
            assert_eq!(created.schema_in_prompt, ollama, "{}", model.provider);
        }
    }
}
