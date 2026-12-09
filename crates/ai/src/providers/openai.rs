//! OpenAI through Rig's own client: chat on the client's own completion route, web search forcing the Responses API; a
//! thinking model is asked for its reasoning summary; images at a fixed pixel size on any provider's OpenAI wire.

use rig_core::DynModel;
use rig_core::completion::ProviderOptions;
use rig_core::image_generation::ImageGenerationRequestBuilder;
use rig_core::operation::Completion;
use rig_core::providers::openai::extension::{OpenAiOptions, ReasoningSummary};
use rig_core::providers::openai::{OpenAI, OpenAIConfig};
use roci_core::models::registry::sources::ResolvedModel;
use serde_json::json;

use super::{ImageAspectRatio, ImageBytes, ImageRequest, extract_token_usage, make_wire_client, to_ai_error};
use crate::Result;

/// The voices OpenAI's speech models take, its default first.
pub const VOICES: &[&str] = &[
    "alloy", "ash", "ballad", "coral", "echo", "fable", "nova", "onyx", "sage", "shimmer",
];

pub(crate) fn client(resolved: &ResolvedModel, base_url: Option<&str>) -> OpenAI {
    let config = OpenAIConfig::new(resolved.api_key.clone());
    match base_url {
        Some(url) => config.with_base_url(url),
        None => config,
    }
    .client()
}

/// The resolved model on OpenAI's API; `web_search` picks the Responses API, which carries OpenAI's web search tool.
pub fn create_model(resolved: &ResolvedModel, web_search: bool) -> DynModel<Completion> {
    make_model(resolved, web_search, None)
}

pub(crate) fn make_model(resolved: &ResolvedModel, web_search: bool, base_url: Option<&str>) -> DynModel<Completion> {
    let client = client(resolved, base_url);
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

/// One image (`n: 1`) at the size closest to the request's shape, on the provider's own client.
pub(crate) async fn generate_image(resolved: &ResolvedModel, request: &ImageRequest) -> Result<ImageBytes> {
    make_image(&make_wire_client(resolved)?, resolved, request).await
}

pub(crate) async fn make_image(client: &OpenAI, resolved: &ResolvedModel, request: &ImageRequest) -> Result<ImageBytes> {
    let (width, height) = get_image_size(request.aspect_ratio);
    let image = ImageGenerationRequestBuilder::new(request.prompt.clone())
        .width(width)
        .height(height)
        .additional_params(json!({ "n": 1 }))
        .build();
    let reply = client
        .image_generation(resolved.model_id.clone())
        .call(image)
        .await
        .map_err(to_ai_error)?;
    Ok(ImageBytes {
        bytes: reply.image,
        usage: extract_token_usage(&reply.usage),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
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

    #[tokio::test]
    async fn an_image_is_one_at_a_fixed_pixel_size() {
        let server = serve(vec![Reply::json(
            200,
            json!({ "created": 1, "data": [{ "b64_json": "iVBORw0K" }] }),
        )])
        .await;
        let request = ImageRequest {
            prompt: "a fox".into(),
            aspect_ratio: ImageAspectRatio::Wide,
            session_id: None,
        };
        let image = make_image(&client(&resolved(), Some(&server.base_url())), &resolved(), &request).await;
        assert!(image.is_ok(), "{:?}", image.err());
        let sent = server.requests().remove(0).json();
        assert_eq!(sent["size"], "1536x1024");
        assert_eq!(sent["n"], 1);
        assert_eq!(sent["prompt"], "a fox");
    }

    #[tokio::test]
    async fn web_search_takes_the_responses_api() {
        let server = serve(vec![Reply::json(500, json!({})), Reply::json(500, json!({}))]).await;
        let model = |web: bool| make_model(&resolved(), web, Some(&server.base_url()));
        let _ = model(true)
            .call(rig_core::completion::CompletionRequest::new("hi"))
            .await;
        assert_eq!(server.requests()[0].path(), "/v1/responses");
    }
}
