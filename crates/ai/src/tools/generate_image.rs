//! generate_image: the chat model writes the prompt; the image model chosen in Settings › Default Models draws it.

use std::sync::Arc;
use std::time::Duration;

use futures::future::BoxFuture;
use roci_core::sessions::SessionId;
use serde_json::{Value, json};

use super::{AgentTool, Args, GeneratedImage, ToolContext, ToolResult, ToolResultMeta, ok};
use crate::Result;

pub const GENERATE_IMAGE_TOOL: &str = "generate_image";

/// The shapes an image may take.
pub const IMAGE_ASPECT_RATIOS: [&str; 5] = ["1:1", "16:9", "9:16", "4:3", "3:4"];
const DEFAULT_ASPECT_RATIO: &str = "1:1";
/// Image models are slow: the bridge waits this long instead of its usual timeout.
const IMAGE_TIMEOUT: Duration = Duration::from_secs(120);

const DESCRIPTION: &str = "Create images from a text description, only when the user asks for one. Write a detailed visual prompt: subject, setting, style, lighting, composition and colours. One image per call unless the user asks for more. It appears in the chat on its own, so add at most one short line.";

/// An image one call drew, saved in the app's files.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnImage {
    /// The image model's name, as the model is told it.
    pub model: String,
    pub media_type: String,
    /// Its app path (`assets/…`), kept for the chat's message.
    pub path: String,
}

/// Draws one image with the image model chosen in Settings and saves it. The providers implement it; api passes it in.
pub trait ImageGenerator: Send + Sync {
    /// Draws `prompt` at `aspect_ratio` (one of [`IMAGE_ASPECT_RATIOS`]), recording its usage under the chat `session_id`.
    fn generate_image<'a>(
        &'a self,
        prompt: &'a str,
        aspect_ratio: &'a str,
        session_id: Option<&'a SessionId>,
    ) -> BoxFuture<'a, Result<DrawnImage>>;
}

/// The tool for one chat, bound to that chat's image model.
pub struct GenerateImageTool {
    generator: Arc<dyn ImageGenerator>,
}

impl GenerateImageTool {
    pub fn new(generator: Arc<dyn ImageGenerator>) -> Self {
        Self { generator }
    }
}

impl AgentTool for GenerateImageTool {
    fn name(&self) -> &str {
        GENERATE_IMAGE_TOOL
    }

    fn description(&self) -> String {
        DESCRIPTION.into()
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "prompt": { "type": "string", "minLength": 1, "description": "Detailed description of the image to create." },
                "aspect_ratio": { "type": "string", "enum": IMAGE_ASPECT_RATIOS, "default": DEFAULT_ASPECT_RATIO, "description": "Shape of the image." }
            },
            "required": ["prompt"]
        })
    }

    fn timeout(&self) -> Option<Duration> {
        Some(IMAGE_TIMEOUT)
    }

    fn deferred(&self) -> bool {
        true
    }

    fn execute<'a>(&'a self, args: Value, context: &'a ToolContext) -> BoxFuture<'a, Result<ToolResult>> {
        Box::pin(async move {
            let mut args = Args::new(args);
            let prompt = args.read_text("prompt", true);
            let aspect_ratio = args
                .read_choice("aspect_ratio", &IMAGE_ASPECT_RATIOS, Some(DEFAULT_ASPECT_RATIO))
                .unwrap_or(DEFAULT_ASPECT_RATIO);
            if let Some(bad) = args.finish_args(GENERATE_IMAGE_TOOL) {
                return Ok(bad);
            }
            let prompt = prompt.unwrap_or_default();
            let image = self
                .generator
                .generate_image(&prompt, aspect_ratio, context.session_id.as_ref())
                .await?;
            // No file path for the model: it would echo it as a link. The image joins the reply right after this tool's row.
            Ok(ok(
                format!(
                    "Created a {aspect_ratio} image with {}. It is already shown to the user in this reply, so don't link, embed or describe where it is saved.",
                    image.model
                ),
                ToolResultMeta {
                    image: Some(GeneratedImage {
                        media_type: image.media_type,
                        path: image.path,
                        alt: prompt,
                    }),
                    ..ToolResultMeta::default()
                },
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::run_tool;
    use crate::tools::testing::chat_context;
    use parking_lot::Mutex;

    struct Painter(Mutex<Vec<(String, String, Option<String>)>>);

    impl ImageGenerator for Painter {
        fn generate_image<'a>(
            &'a self,
            prompt: &'a str,
            aspect_ratio: &'a str,
            session_id: Option<&'a SessionId>,
        ) -> BoxFuture<'a, Result<DrawnImage>> {
            self.0
                .lock()
                .push((prompt.into(), aspect_ratio.into(), session_id.map(|s| s.0.clone())));
            Box::pin(async {
                Ok(DrawnImage {
                    model: "GPT Image".into(),
                    media_type: "image/png".into(),
                    path: "assets/i.png".into(),
                })
            })
        }
    }

    #[tokio::test]
    async fn draws_with_the_chats_image_model_and_hands_the_image_to_the_reply() {
        let painter = Arc::new(Painter(Mutex::new(Vec::new())));
        let tool = GenerateImageTool::new(painter.clone());
        let out = run_tool(&tool, json!({"prompt": " A red fox at dawn "}), &chat_context().0, "c").await;
        assert_eq!(
            out.content,
            "Created a 1:1 image with GPT Image. It is already shown to the user in this reply, so don't link, embed or describe where it is saved."
        );
        assert_eq!(
            out.meta.image,
            Some(GeneratedImage {
                media_type: "image/png".into(),
                path: "assets/i.png".into(),
                alt: "A red fox at dawn".into()
            })
        );
        assert_eq!(
            painter.0.lock()[0],
            ("A red fox at dawn".to_owned(), "1:1".to_owned(), Some("c1".to_owned()))
        );
        let bad = run_tool(
            &tool,
            json!({"prompt": "x", "aspect_ratio": "2:1"}),
            &chat_context().0,
            "c",
        )
        .await;
        assert!(bad.is_error);
    }
}
