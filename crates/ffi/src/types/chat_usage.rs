//! The context ring (`roci_api::ChatUsage`), as the app shows it.

/// How full the window is, as the ring is tinted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ContextLevel {
    Normal,
    Warning,
    Danger,
}

impl From<roci_api::ContextLevel> for ContextLevel {
    fn from(level: roci_api::ContextLevel) -> Self {
        match level {
            roci_api::ContextLevel::Normal => Self::Normal,
            roci_api::ContextLevel::Warning => Self::Warning,
            roci_api::ContextLevel::Danger => Self::Danger,
        }
    }
}

/// A chat's use of its model's context window, after its last measured reply.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ChatUsage {
    pub window: u64,
    pub used: u64,
    /// `used` over `window`, 0 to 1.
    pub fraction: f64,
    pub level: ContextLevel,
    pub prompt: u64,
    pub cached: u64,
    pub reply: u64,
    /// The chat's priced calls' total, dollars; none when none has a price.
    pub cost: Option<f64>,
    pub unpriced_calls: u32,
}

impl From<roci_api::ChatUsage> for ChatUsage {
    fn from(usage: roci_api::ChatUsage) -> Self {
        Self {
            window: usage.window,
            used: usage.used,
            fraction: usage.fraction,
            level: usage.level.into(),
            prompt: usage.prompt,
            cached: usage.cached,
            reply: usage.reply,
            cost: usage.cost,
            unpriced_calls: usage.unpriced_calls,
        }
    }
}
