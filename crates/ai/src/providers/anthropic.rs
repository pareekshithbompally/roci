//! Anthropic's Messages API through Rig's own client. Every chat asks for Anthropic's prompt cache
//! (`make_chat_settings`: one top-level marker caches the whole conversation).

use rig_core::driver::Model;
use rig_core::providers::anthropic::{AnthropicConfig, Messages};
use roci_core::models::registry::sources::ResolvedModel;

/// The resolved model on Anthropic's API.
pub fn create_model(resolved: &ResolvedModel) -> Model<Messages> {
    make_model(&resolved.api_key, &resolved.model_id, None)
}

/// The model `model_id` with `api_key`, at `base_url` when given (tests), else Anthropic's own.
pub(crate) fn make_model(api_key: &str, model_id: &str, base_url: Option<&str>) -> Model<Messages> {
    let config = AnthropicConfig::new(api_key.to_string());
    let config = match base_url {
        Some(url) => config.with_base_url(url),
        None => config,
    };
    config.connect(super::http()).completion(model_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::test_server::{Reply, serve};
    use crate::providers::{ReasoningEffort, make_chat_settings};
    use rig_core::completion::CompletionRequest;
    use roci_core::models::Catalog;
    use roci_core::models::registry::{ModelProvider, SavedModel};
    use serde_json::json;

    #[tokio::test]
    async fn every_chat_asks_for_the_prompt_cache() {
        let model_id = rig_core::providers::anthropic::CLAUDE_SONNET_4_6;
        let server = serve(vec![Reply::json(
            200,
            json!({
                "id": "msg_1", "type": "message", "role": "assistant", "model": model_id,
                "content": [{ "type": "text", "text": "Hi." }], "stop_reason": "end_turn",
                "usage": { "input_tokens": 3, "output_tokens": 2 }
            }),
        )])
        .await;
        let resolved = ResolvedModel {
            model_id: model_id.into(),
            provider: "anthropic".into(),
            api_key: "sk-ant".into(),
            base_url: String::new(),
            model: SavedModel::new(model_id),
            provider_config: ModelProvider::default(),
        };
        let settings = make_chat_settings(&resolved, ReasoningEffort::ProviderDefault, &Catalog::empty());
        let model = make_model("sk-ant", model_id, Some(&server.root()));
        let mut request = settings.apply(CompletionRequest::new("Hello").preamble("Be brief."));
        request.cache_points = vec![rig_core::completion::CachePoint::System];
        let reply = model.call(request).await;
        assert!(reply.is_ok(), "{reply:?}");
        let sent = server.requests().remove(0);
        assert_eq!(sent.path(), "/v1/messages");
        assert_eq!(sent.json()["cache_control"], json!({ "type": "ephemeral" }));
        assert_eq!(
            sent.json()["system"][0]["cache_control"],
            json!({ "type": "ephemeral" })
        );
        assert_eq!(sent.header("x-api-key"), Some("sk-ant"));
    }
}
