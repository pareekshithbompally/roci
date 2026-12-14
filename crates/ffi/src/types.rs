//! The API's types as UniFFI records and enums, one file per domain, each with its `From` conversions. Ids cross as
//! their strings; open-ended JSON (MCP config entries, tool schemas and arguments) as JSON text; a chat's stored messages cross typed
//! (`reply`).

mod activity;
mod calendar;
mod capabilities;
mod chat;
mod chat_attachments;
mod chat_tools;
mod chat_usage;
mod knowledge;
mod library;
mod mcp;
mod meetings;
mod models;
mod personalization;
mod platform;
mod recording;
mod reply;
mod sessions;
mod settings;
mod usage;

pub use activity::*;
pub use calendar::*;
pub use capabilities::*;
pub use chat::*;
pub use chat_attachments::*;
pub use chat_tools::*;
pub use chat_usage::*;
pub use knowledge::*;
pub use library::*;
pub use mcp::*;
pub use meetings::*;
pub use models::*;
pub use personalization::*;
pub use platform::*;
pub use recording::*;
pub use reply::*;
pub use sessions::*;
pub use settings::*;
pub use usage::*;

/// Every item of a list, converted.
pub(crate) fn convert_all<T, U: From<T>>(items: Vec<T>) -> Vec<U> {
    items.into_iter().map(U::from).collect()
}

/// A JSON value as its text.
pub(crate) fn write_json(value: &serde_json::Value) -> String {
    value.to_string()
}
