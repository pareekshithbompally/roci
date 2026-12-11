//! The composer's context ring: how full the chat's context window is, and what the chat has cost.

use roci_ai::structured::find_context_tokens;
use roci_core::models::usage::list_session_usage;
use roci_core::sessions::SessionId;
use roci_core::sessions::chats;

use crate::chat_parts::read_row;
use crate::{ApiResult, Backend};

/// From this share of the window the ring warns.
const WARNING_SHARE: f64 = 0.8;
/// From this share the next replies may not fit.
const DANGER_SHARE: f64 = 0.95;

/// How full the window is, as the ring is tinted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextLevel {
    Normal,
    Warning,
    Danger,
}

/// A chat's use of its model's context window, after its last measured reply.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatUsage {
    /// The tokens the model holds.
    pub window: u64,
    /// The conversation so far (the last call's prompt and reply).
    pub used: u64,
    /// `used` over `window`, 0 to 1.
    pub fraction: f64,
    pub level: ContextLevel,
    pub prompt: u64,
    /// Of the prompt, read from the provider's cache.
    pub cached: u64,
    pub reply: u64,
    /// The chat's priced calls' total, dollars (as Settings › Usage prices them); none when none has a price.
    pub cost: Option<f64>,
    /// Calls with no price (a model with none known).
    pub unpriced_calls: u32,
}

impl Backend {
    /// The context ring for chat `chat_id`; none until a reply has measured the window, or when its size is unknown.
    pub async fn get_chat_usage(&self, chat_id: String) -> ApiResult<Option<ChatUsage>> {
        let chat = self.get_chat(chat_id.clone()).await?;
        let id = SessionId(chat_id.clone());
        let saved = self
            .store()
            .read_blocking(move |conn| chats::get_chat(conn, &id))
            .await?;
        let Some(context) = saved.messages.iter().rev().find_map(|row| read_row(row).context) else {
            return Ok(None);
        };
        let (settings, providers) = self.read_settings_and_providers().await?;
        let Some((resolved, _)) = self
            .resolve_reply_model(chat.model.as_ref(), &settings, &providers)
            .await?
        else {
            return Ok(None);
        };
        let catalog = self.inner.models_dev.get_catalog();
        let window = find_context_tokens(&resolved, &catalog, self.inner.apple_on_device.as_deref(), None);
        let Some(window) = window.filter(|w| *w > 0) else {
            return Ok(None);
        };
        let used = context.prompt + context.reply;
        let fraction = (used as f64 / window as f64).min(1.0);
        let calls = list_session_usage(self.store(), chat_id).await?;
        let priced: Vec<f64> = calls.iter().filter_map(|call| call.estimated_cost).collect();
        let unpriced_calls = u32::try_from(calls.len() - priced.len()).unwrap_or(u32::MAX);
        Ok(Some(ChatUsage {
            window,
            used,
            fraction,
            level: match fraction {
                f if f >= DANGER_SHARE => ContextLevel::Danger,
                f if f >= WARNING_SHARE => ContextLevel::Warning,
                _ => ContextLevel::Normal,
            },
            prompt: context.prompt,
            cached: context.cached.min(context.prompt),
            reply: context.reply,
            cost: (!priced.is_empty()).then(|| priced.iter().sum()),
            unpriced_calls,
        }))
    }
}
