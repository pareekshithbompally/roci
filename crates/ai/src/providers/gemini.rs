//! Gemini through Rig's own client: chat (a thinking model is asked to include its thoughts), its model list (a context
//! window per model; its methods say embedding or image models), images by aspect ratio, speech and transcription.

use rig_core::audio_generation::AudioGenerationRequestBuilder;
use rig_core::completion::ProviderOptions;
use rig_core::driver::Model;
use rig_core::image_generation::ImageGenerationRequestBuilder;
use rig_core::providers::gemini::completion::GenerateContent;
use rig_core::providers::gemini::extension::GeminiOptions;
use rig_core::providers::gemini::image_generation::ImageOptions;
use rig_core::providers::gemini::{Gemini, GeminiConfig};
use roci_core::models::registry::report::{ListedModel, ModelReport};
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::models::registry::spine::Modality;
use serde_json::Value;

use super::audio::make_transcription_request;
use super::{
    ImageAspectRatio, ImageBytes, ImageRequest, ListConnection, OPENAI_MODELS_PATH, as_array,
    extract_token_usage, get_json, to_ai_error, trimmed,
};
use crate::{Error, Result};

/// The voices Gemini's speech models take, its default first.
pub const VOICES: &[&str] = &["Kore", "Puck", "Charon", "Fenrir", "Aoede", "Leda", "Orus", "Zephyr"];

/// Gemini's list returns 50 per page unless asked; this asks for its maximum, so the whole list arrives at once.
const PAGE_SIZE: u32 = 1000;

fn client(resolved: &ResolvedModel, base_url: Option<&str>) -> Gemini {
    let config = GeminiConfig::new(resolved.api_key.clone());
    match base_url {
        Some(url) => config.with_base_url(url),
        None => config,
    }
    .client()
}

/// The resolved model on Gemini's API.
pub fn create_model(resolved: &ResolvedModel) -> Model<GenerateContent> {
    client(resolved, None).completion(resolved.model_id.clone())
}

/// Gemini returns a thinking model's thoughts only when asked.
pub(crate) fn make_show_thinking() -> ProviderOptions {
    ProviderOptions::new().set(GeminiOptions::new().include_thoughts(true))
}

/// Only what a model's methods imply: embedding (embedContent) or image (predict); generateContent says nothing.
fn read_method_modalities(methods: &[&str], report: &mut ModelReport) {
    if methods.contains(&"generateContent") {
        return;
    }
    if methods.contains(&"embedContent") {
        report.input = Some(vec![Modality::Text]);
        report.output = Some(vec![Modality::Vector]);
    } else if methods.contains(&"predict") {
        report.input = Some(vec![Modality::Text]);
        report.output = Some(vec![Modality::Image]);
    }
}

fn read_entry(entry: &Value) -> ListedModel {
    let name = entry["name"].as_str().unwrap_or_default();
    let mut report = ModelReport {
        context_tokens: entry["inputTokenLimit"].as_u64().filter(|n| *n != 0),
        ..ModelReport::default()
    };
    let methods: Vec<&str> = as_array(entry.get("supportedGenerationMethods"))
        .iter()
        .filter_map(Value::as_str)
        .collect();
    read_method_modalities(&methods, &mut report);
    ListedModel {
        id: name.strip_prefix("models/").unwrap_or(name).to_string(),
        report,
        loaded: None,
    }
}

/// `{ models: [{ name: "models/…", inputTokenLimit, supportedGenerationMethods }] }`.
pub fn read_listing(data: &Value) -> Vec<ListedModel> {
    as_array(data.get("models"))
        .iter()
        .map(read_entry)
        .filter(|m| !m.id.is_empty())
        .collect()
}

/// Gemini's list (`GET {base}/models?pageSize=…&key=…`). The key travels in the query; Google refuses a Bearer header
/// that isn't an OAuth token, so no header is sent.
pub async fn list_models(connection: &ListConnection) -> Result<Vec<ListedModel>> {
    let page_size = PAGE_SIZE.to_string();
    let key = connection.api_key.clone().unwrap_or_default();
    let url = reqwest::Url::parse_with_params(
        &format!("{}{OPENAI_MODELS_PATH}", trimmed(&connection.base_url)),
        [("pageSize", page_size.as_str()), ("key", key.as_str())],
    )
    .map_err(|e| Error::InvalidInput(e.to_string()))?;
    let plain = ListConnection {
        headers: Vec::new(),
        ..connection.clone()
    };
    Ok(read_listing(&get_json(url.as_str(), &plain).await?))
}

/// The aspect ratio as the width and height Rig's Gemini image wire reads it.
fn aspect_parts(aspect: ImageAspectRatio) -> (u32, u32) {
    match aspect {
        ImageAspectRatio::Square => (1, 1),
        ImageAspectRatio::Wide => (16, 9),
        ImageAspectRatio::Tall => (9, 16),
        ImageAspectRatio::Landscape => (4, 3),
        ImageAspectRatio::Portrait => (3, 4),
    }
}

/// One image in the request's aspect ratio.
pub(crate) async fn generate_image(resolved: &ResolvedModel, request: &ImageRequest) -> Result<ImageBytes> {
    let (width, height) = aspect_parts(request.aspect_ratio);
    let image = ImageGenerationRequestBuilder::new(request.prompt.clone())
        .width(width)
        .height(height)
        .additional_params(ImageOptions::new().aspect_ratio(request.aspect_ratio.as_str()).params())
        .build();
    let reply = client(resolved, None)
        .image_generation(resolved.model_id.clone())
        .call(image)
        .await
        .map_err(to_ai_error)?;
    Ok(ImageBytes {
        bytes: reply.image,
        usage: extract_token_usage(&reply.usage),
    })
}

/// `text` spoken by the model in `voice`; the API answers WAV.
pub(crate) async fn generate_speech(resolved: &ResolvedModel, text: &str, voice: &str) -> Result<Vec<u8>> {
    let speech = AudioGenerationRequestBuilder::new(text, voice).build();
    let reply = client(resolved, None)
        .audio_generation(resolved.model_id.clone())
        .call(speech)
        .await
        .map_err(to_ai_error)?;
    Ok(reply.audio)
}

/// One WAV part's text, spoken in `language`.
pub(crate) async fn transcribe_audio(resolved: &ResolvedModel, wav: Vec<u8>, language: &str) -> Result<String> {
    let reply = client(resolved, None)
        .transcription(resolved.model_id.clone())
        .call(make_transcription_request(wav, language))
        .await
        .map_err(to_ai_error)?;
    Ok(reply.text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::test_server::{Reply, serve};
    use serde_json::json;

    #[test]
    fn keeps_the_context_window_and_reads_embedding_and_image_models_from_their_methods() {
        let listed = read_listing(&json!({
            "models": [
                { "name": "models/gemini-3.5-flash", "inputTokenLimit": 1_048_576, "supportedGenerationMethods": ["generateContent", "countTokens"] },
                { "name": "models/gemini-embedding-001", "inputTokenLimit": 2048, "supportedGenerationMethods": ["embedContent"] },
                { "name": "models/imagen-4.0-generate-001", "supportedGenerationMethods": ["predict"] },
            ],
        }));
        assert_eq!(listed[0].id, "gemini-3.5-flash");
        assert_eq!(
            listed[0].report,
            ModelReport {
                context_tokens: Some(1_048_576),
                ..Default::default()
            }
        );
        assert_eq!(listed[1].report.context_tokens, Some(2048));
        assert_eq!(listed[1].report.output, Some(vec![Modality::Vector]));
        assert_eq!(listed[2].report.input, Some(vec![Modality::Text]));
        assert_eq!(listed[2].report.output, Some(vec![Modality::Image]));
    }

    #[test]
    fn an_empty_or_odd_response_lists_nothing() {
        assert!(read_listing(&json!({})).is_empty());
        assert!(read_listing(&Value::Null).is_empty());
    }

    #[tokio::test]
    async fn the_list_carries_the_key_in_its_query_and_asks_for_one_page() {
        let server = serve(vec![Reply::json(200, json!({ "models": [{ "name": "models/g" }] }))]).await;
        let connection = ListConnection {
            base_url: format!("{}/v1beta", server.root()),
            api_key: Some("k&1".into()),
            headers: vec![("Authorization".into(), "Bearer k".into())],
            timeout: None,
        };
        let listed = list_models(&connection).await.unwrap_or_default();
        assert_eq!(listed.len(), 1);
        let sent = server.requests().remove(0);
        assert_eq!(sent.path(), "/v1beta/models?pageSize=1000&key=k%261");
        assert!(sent.header("authorization").is_none());
    }
}
