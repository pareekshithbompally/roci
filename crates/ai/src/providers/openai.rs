//! OpenAI through Rig's own client: chat (web search on the Responses API, thinking summaries) and image pixel sizes.

use rig_core::DynModel;
use rig_core::completion::ProviderOptions;
use rig_core::operation::Completion;
use rig_core::providers::openai::OpenAIConfig;
use rig_core::providers::openai::extension::{OpenAiOptions, ReasoningSummary};
use roci_core::models::registry::sources::ResolvedModel;

use super::ImageAspectRatio;

/// The voices OpenAI's speech models take, its default first.
pub const VOICES: &[&str] = &[
    "alloy", "ash", "ballad", "coral", "echo", "fable", "nova", "onyx", "sage", "shimmer",
];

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::test_server::{Reply, serve};
    use roci_core::models::registry::{ModelProvider, SavedModel};
    use serde_json::json;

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
}
