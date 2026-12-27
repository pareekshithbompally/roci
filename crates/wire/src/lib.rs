//! The types that cross to an app: in the same process through ffi, or to a paired device through link (docs/adr/0044).

#[cfg(feature = "speech")]
/// The conversions both ways between a core enum and its twin here.
macro_rules! convert_enum {
    ($name:ident, $core:path, [$($case:ident),+]) => {
        impl From<$core> for $name {
            fn from(value: $core) -> Self {
                use $core as C;
                match value { $(C::$case => Self::$case),+ }
            }
        }

        impl From<$name> for $core {
            fn from(value: $name) -> Self {
                match value { $($name::$case => Self::$case),+ }
            }
        }
    };
}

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
mod conversation;
#[cfg(feature = "speech")]
mod duplex_audio;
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
mod sound;
#[cfg(feature = "speech")]
mod speech;
mod start_page;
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
pub use conversation::*;
#[cfg(feature = "speech")]
pub use duplex_audio::*;
pub use error::*;
#[cfg(feature = "host")]
pub use host::*;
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
pub use sound::*;
pub use start_page::*;
pub use usage::*;

uniffi::setup_scaffolding!("wire");

/// Every item of a list, converted.
#[cfg(feature = "speech")]
pub fn convert_all<T, U: From<T>>(items: Vec<T>) -> Vec<U> {
    items.into_iter().map(U::from).collect()
}
