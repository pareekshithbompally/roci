//! The backend's types as the wire's, and back: only a computer that runs the backend needs these.

mod activity;
mod calendar;
mod capabilities;
mod chat;
mod chat_attachments;
mod chat_tools;
mod chat_usage;
mod conversation;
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
mod start_page;
mod usage;

pub use conversation::{read_piece, write_told};

/// A JSON value as its text.
fn write_json(value: &serde_json::Value) -> String {
    value.to_string()
}
