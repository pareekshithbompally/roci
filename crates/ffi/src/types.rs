//! The API's types as UniFFI records and enums, one file per domain, each with its `From` conversions. Ids cross as
//! their strings; open-ended JSON (settings values, MCP config entries and schemas, stored message data) as JSON text.

mod chat;
mod knowledge;
mod library;
mod mcp;
mod meetings;
mod models;
mod personalization;
mod platform;
mod recording;
mod sessions;
mod settings;

pub use chat::*;
pub use knowledge::*;
pub use library::*;
pub use mcp::*;
pub use meetings::*;
pub use models::*;
pub use personalization::*;
pub use platform::*;
pub use recording::*;
pub use sessions::*;
pub use settings::*;

/// Every item of a list, converted.
pub(crate) fn convert_all<T, U: From<T>>(items: Vec<T>) -> Vec<U> {
    items.into_iter().map(U::from).collect()
}

/// A JSON value as its text.
pub(crate) fn write_json(value: &serde_json::Value) -> String {
    value.to_string()
}
