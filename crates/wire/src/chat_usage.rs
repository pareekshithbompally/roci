//! The context ring (`roci_api::ChatUsage`), as the app shows it.

use serde::{Deserialize, Serialize};

/// How full the window is, as the ring is tinted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ContextLevel {
    Normal,
    Warning,
    Danger,
}

/// A chat's use of its model's context window, after its last measured reply.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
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
