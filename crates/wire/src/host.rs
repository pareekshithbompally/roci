//! The backend's types as the wire's, and back: only a computer that runs the backend needs these.

mod activity;
mod calendar;
mod capabilities;
mod chat;
mod chat_attachments;
mod chat_tools;
mod chat_usage;
mod error;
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

/// Every item of a list, converted.
pub fn convert_all<T, U: From<T>>(items: Vec<T>) -> Vec<U> {
    items.into_iter().map(U::from).collect()
}

/// A JSON value as its text.
fn write_json(value: &serde_json::Value) -> String {
    value.to_string()
}
