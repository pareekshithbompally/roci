//! Media the tools make: images on the chosen image model, and every tool file (images, audio) saved with its row.

use futures::future::BoxFuture;
use roci_core::library::gallery::ImageFacts;
use roci_core::models::registry::sources::ResolvedModel;
use serde::{Deserialize, Serialize};

use super::{ProviderType, TokenUsage, gemini, get_provider_type, openai, read_settings_and_providers};
use crate::tools::{MediaKind, ToolMedia};
use crate::Result;

/// The shapes an image can take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ImageAspectRatio {
    #[default]
    #[serde(rename = "1:1")]
    Square,
    #[serde(rename = "16:9")]
    Wide,
    #[serde(rename = "9:16")]
    Tall,
    #[serde(rename = "4:3")]
    Landscape,
    #[serde(rename = "3:4")]
    Portrait,
}

impl ImageAspectRatio {
    /// Its name as providers and the image's meta take it (`16:9`).
    pub fn as_str(self) -> &'static str {
        match self {
            ImageAspectRatio::Square => "1:1",
            ImageAspectRatio::Wide => "16:9",
            ImageAspectRatio::Tall => "9:16",
            ImageAspectRatio::Landscape => "4:3",
            ImageAspectRatio::Portrait => "3:4",
        }
    }
}

/// One image to make.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ImageRequest {
    pub prompt: String,
    pub aspect_ratio: ImageAspectRatio,
    /// The chat the image is for: its usage counts toward that chat.
    pub session_id: Option<String>,
}

/// A made image, saved under app data as the reply shows it, with the model that made it (for the tool's reply).
#[derive(Debug, Clone, PartialEq)]
pub struct GeneratedImage {
    pub media: ToolMedia,
    pub model: String,
}

/// Makes one image with the chosen image model; the tools call it without knowing providers.
pub trait ImageGenerator: Send + Sync {
    /// One image, saved under app data, its usage recorded; `Error::Core(SetupRequired)` when no image model can run.
    fn generate_image(&self, request: ImageRequest) -> BoxFuture<'_, Result<GeneratedImage>>;
}

/// The image generator over the saved settings and providers: OpenAI and Gemini image models.
#[derive(Clone)]
pub struct CloudImageGenerator {
    pub store: roci_core::store::Store,
    pub models_dev: roci_core::models::ModelsDev,
}

impl ImageGenerator for CloudImageGenerator {
    fn generate_image(&self, request: ImageRequest) -> BoxFuture<'_, Result<GeneratedImage>> {
        Box::pin(async move {
            let (settings, providers) = read_settings_and_providers(&self.store).await?;
            let resolved = roci_core::models::registry::images::resolve_image_model(&settings, &providers)?;
            let image = match get_provider_type(&resolved.provider) {
                ProviderType::Gemini => gemini::generate_image(&resolved, &request).await?,
                _ => openai::generate_image(&resolved, &request).await?,
            };
            roci_core::models::usage::log_usage(
                &self.store,
                &self.models_dev,
                roci_core::models::usage::UsageCall {
                    category: "image".into(),
                    session_id: request.session_id.clone(),
                    provider: Some(resolved.provider.clone()),
                    model: Some(resolved.model_id.clone()),
                    usage: Some(image.usage.to_core()),
                    reasoning_tokens: image
                        .usage
                        .reasoning_tokens
                        .map(|n| i64::try_from(n).unwrap_or(i64::MAX)),
                    audio_seconds: None,
                },
            )
            .await;
            save_image(&self.store, &image.bytes, &request, &resolved).await
        })
    }
}

/// An image a provider returned, before it is saved.
pub(crate) struct ImageBytes {
    pub bytes: Vec<u8>,
    pub usage: TokenUsage,
}

/// The image's type from its first bytes (PNG, JPEG, WebP), as the AI SDK read it; PNG when unknown.
pub(crate) fn sniff_image_type(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else {
        "image/png"
    }
}

/// A file a tool made, to be saved with its row: its kind, bytes, type, length and stored facts (`meta`).
pub(crate) struct NewMedia<'a> {
    pub kind: MediaKind,
    pub bytes: &'a [u8],
    pub media_type: &'a str,
    pub duration_seconds: Option<f64>,
    /// The kind's one stored shape (`ImageFacts`, `AudioFacts`) as JSON.
    pub meta: String,
}

/// Saves a tool's file with its row (unkept: its chat claims it); returns it as the reply shows it, with `alt`.
pub(crate) async fn save_media_asset(
    store: &roci_core::store::Store,
    media: NewMedia<'_>,
    alt: String,
) -> Result<ToolMedia> {
    let file = roci_core::library::NewFile {
        kind: media.kind.asset_kind(),
        bytes: media.bytes,
        media_type: media.media_type,
        duration_seconds: media.duration_seconds,
        meta: media.meta,
        kept: false,
    };
    let path = roci_core::library::save_file(store, file).await?;
    Ok(ToolMedia {
        kind: media.kind,
        path,
        media_type: media.media_type.into(),
        alt,
        duration_seconds: media.duration_seconds,
        removed: false,
    })
}

/// An image a tool made (any provider's, any MCP server's), saved with its facts.
pub(crate) async fn save_image_media(
    store: &roci_core::store::Store,
    bytes: &[u8],
    facts: &ImageFacts,
    alt: String,
) -> Result<ToolMedia> {
    let media = NewMedia {
        kind: MediaKind::Image,
        bytes,
        media_type: sniff_image_type(bytes),
        duration_seconds: None,
        meta: serde_json::to_string(facts)?,
    };
    save_media_asset(store, media, alt).await
}

/// A drawn image saved with its prompt, provider, model and aspect ratio.
async fn save_image(
    store: &roci_core::store::Store,
    bytes: &[u8],
    request: &ImageRequest,
    resolved: &ResolvedModel,
) -> Result<GeneratedImage> {
    let facts = ImageFacts {
        prompt: request.prompt.clone(),
        provider: resolved.provider.clone(),
        model: resolved.model_id.clone(),
        aspect_ratio: request.aspect_ratio.as_str().into(),
    };
    let media = save_image_media(store, bytes, &facts, request.prompt.clone()).await?;
    Ok(GeneratedImage {
        media,
        model: resolved.model_id.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_types_come_from_their_first_bytes() {
        assert_eq!(sniff_image_type(&[0xFF, 0xD8, 0xFF, 0xE0]), "image/jpeg");
        assert_eq!(sniff_image_type(b"RIFF\0\0\0\0WEBPVP8 "), "image/webp");
        assert_eq!(sniff_image_type(b"\x89PNG\r\n"), "image/png");
    }
}
