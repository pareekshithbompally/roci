//! The API's types as UniFFI records and enums, one file per domain, each with its `From` conversions.

mod activity;
mod calendar;
mod capabilities;
mod chat;
mod chat_attachments;
mod chat_tools;
mod chat_usage;
mod conversation;
mod knowledge;
mod library;
mod markup;
mod mcp;
mod meetings;
mod models;
mod overview;
mod personalization;
mod platform;
mod recording;
mod references;
mod reply;
mod routines;
mod sessions;
mod settings;
mod skills;
mod usage;

pub use activity::*;
pub use calendar::*;
pub use capabilities::*;
pub use chat::*;
pub use chat_attachments::*;
pub use chat_tools::*;
pub use chat_usage::*;
pub use conversation::*;
pub use knowledge::*;
pub use library::*;
pub use markup::*;
pub use mcp::*;
pub use meetings::*;
pub use models::*;
pub use overview::*;
pub use personalization::*;
pub use platform::*;
pub use recording::*;
pub use references::*;
pub use reply::*;
pub use routines::*;
pub use sessions::*;
pub use settings::*;
pub use skills::*;
pub use usage::*;

/// Every item of a list, converted.
pub(crate) fn convert_all<T, U: From<T>>(items: Vec<T>) -> Vec<U> {
    items.into_iter().map(U::from).collect()
}

/// A JSON value as its text.
pub(crate) fn write_json(value: &serde_json::Value) -> String {
    value.to_string()
}
