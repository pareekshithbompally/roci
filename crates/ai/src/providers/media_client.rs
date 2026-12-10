//! The one provider switch for media: a provider's Rig client, each media operation as Rig's `DynModel`.

use rig_core::DynModel;
use rig_core::audio_generation::{AudioGenerationRequest, AudioGenerationRequestBuilder};
use rig_core::image_generation::{ImageGenerationRequest, ImageGenerationRequestBuilder};
use rig_core::operation::{AudioGeneration, ImageGeneration, Transcription};
use rig_core::providers::gemini::Gemini;
use rig_core::providers::gemini::image_generation::ImageOptions;
use rig_core::providers::openai::OpenAI;
use roci_core::models::registry::sources::ResolvedModel;
use serde_json::json;

use super::{ImageRequest, ProviderType, gemini, get_provider_type, groq, mistral, openai, openai_compatible};
use crate::{Error, Result};

/// A provider's Rig client for images, speech and transcription: Gemini's own, or the OpenAI wire in Rig's dialect.
pub(crate) enum MediaClient {
    Gemini(Box<Gemini>),
    Wire(Box<OpenAI>),
}

impl MediaClient {
    /// The provider's client on Rig's own transport (a multipart upload can't be resent); no media client is refused.
    pub(crate) fn of(resolved: &ResolvedModel) -> Result<Self> {
        Ok(match get_provider_type(&resolved.provider) {
            ProviderType::Gemini => MediaClient::Gemini(Box::new(gemini::config(resolved, None).client())),
            ProviderType::Openai => MediaClient::Wire(Box::new(openai::config(resolved, None).client())),
            ProviderType::Mistral => MediaClient::Wire(Box::new(mistral::config(resolved).client())),
            ProviderType::Groq => MediaClient::Wire(Box::new(groq::config(resolved).client())),
            ProviderType::OpenaiCompatible => MediaClient::Wire(Box::new(openai_compatible::config(resolved).client())),
            ProviderType::Anthropic | ProviderType::AppleIntelligence | ProviderType::OnDevice => {
                return Err(Error::InvalidInput(format!(
                    "{} has no image or audio API here.",
                    resolved.provider
                )));
            }
        })
    }

    pub(crate) fn speech(&self, model: &str) -> DynModel<AudioGeneration> {
        match self {
            MediaClient::Gemini(client) => client.audio_generation(model).into(),
            MediaClient::Wire(client) => client.audio_generation(model).into(),
        }
    }

    pub(crate) fn transcription(&self, model: &str) -> DynModel<Transcription> {
        match self {
            MediaClient::Gemini(client) => client.transcription(model).into(),
            MediaClient::Wire(client) => client.transcription(model).into(),
        }
    }

    pub(crate) fn image(&self, model: &str) -> DynModel<ImageGeneration> {
        match self {
            MediaClient::Gemini(client) => client.image_generation(model).into(),
            MediaClient::Wire(client) => client.image_generation(model).into(),
        }
    }

    /// `text` in `voice`, as WAV so its length can be measured: Gemini answers WAV, the OpenAI wire is asked for it.
    pub(crate) fn speech_request(&self, text: &str, voice: &str) -> AudioGenerationRequest {
        let request = AudioGenerationRequestBuilder::new(text, voice);
        match self {
            MediaClient::Gemini(_) => request.build(),
            MediaClient::Wire(_) => request.additional_params(json!({ "response_format": "wav" })).build(),
        }
    }

    /// One image of the request's shape: Gemini's aspect ratio, or the OpenAI wire's closest pixel size.
    pub(crate) fn image_request(&self, request: &ImageRequest) -> ImageGenerationRequest {
        let image = ImageGenerationRequestBuilder::new(request.prompt.clone());
        match self {
            MediaClient::Gemini(_) => {
                let (width, height) = gemini::aspect_parts(request.aspect_ratio);
                let options = ImageOptions::new().aspect_ratio(request.aspect_ratio.as_str()).params();
                image.width(width).height(height).additional_params(options).build()
            }
            MediaClient::Wire(_) => {
                let (width, height) = openai::get_image_size(request.aspect_ratio);
                image
                    .width(width)
                    .height(height)
                    .additional_params(json!({ "n": 1 }))
                    .build()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::ImageAspectRatio;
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

    // T1: an OpenAI-wire image asks for more than one, or at a size its shape doesn't take.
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
        let client = MediaClient::Wire(Box::new(openai::config(&resolved(), Some(&server.base_url())).client()));
        let image = client.image("gpt-image-1").call(client.image_request(&request)).await;
        assert!(image.is_ok(), "{:?}", image.err());
        let sent = server.requests().remove(0).json();
        assert_eq!(sent["size"], "1536x1024");
        assert_eq!(sent["n"], 1);
        assert_eq!(sent["prompt"], "a fox");
    }

    // T2: a provider with no media client in Rig is sent to another provider's host instead of refused.
    #[test]
    fn a_provider_without_a_media_client_is_refused() {
        let anthropic = ResolvedModel {
            provider: "anthropic".into(),
            ..resolved()
        };
        assert!(MediaClient::of(&anthropic).is_err());
        assert!(matches!(MediaClient::of(&resolved()), Ok(MediaClient::Wire(_))));
    }
}
