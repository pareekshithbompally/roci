//! From the backend's chat usage types to the wire's, and back.

use crate::*;

impl From<roci_api::ContextLevel> for ContextLevel {
    fn from(level: roci_api::ContextLevel) -> Self {
        match level {
            roci_api::ContextLevel::Normal => Self::Normal,
            roci_api::ContextLevel::Warning => Self::Warning,
            roci_api::ContextLevel::Danger => Self::Danger,
        }
    }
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
