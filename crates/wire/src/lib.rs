//! The types that cross to an app: in the same process through ffi, or to a paired device through link (docs/adr/0044).

mod activity;
#[cfg(feature = "speech")]
mod apple_speech;
mod calendar;
mod calls;
mod capabilities;
mod chat;
mod chat_attachments;
mod chat_tools;
mod chat_usage;
mod error;
#[cfg(feature = "host")]
mod host;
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
#[cfg(feature = "speech")]
mod speech;
mod usage;

pub use activity::*;
#[cfg(feature = "speech")]
pub use apple_speech::*;
pub use calendar::*;
pub use calls::*;
pub use capabilities::*;
pub use chat::*;
pub use chat_attachments::*;
pub use chat_tools::*;
pub use chat_usage::*;
pub use error::*;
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

uniffi::setup_scaffolding!("wire");

/// Every item of a list, converted.
#[cfg(feature = "speech")]
pub fn convert_all<T, U: From<T>>(items: Vec<T>) -> Vec<U> {
    items.into_iter().map(U::from).collect()
}
