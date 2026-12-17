//! Storage, search, knowledge, meetings, recording and local models: everything the app keeps and runs on-device.
//! Nothing here knows about a UI; the `api` crate combines it with `ai` into the one API the apps call.

pub mod activity;
pub mod error;
pub mod events;
pub mod integrations;
pub mod knowledge;
pub mod library;
pub mod meetings;
pub mod memories;
pub mod models;
pub mod recording;
pub mod search;
pub mod secrets;
pub mod sessions;
pub mod settings;
pub mod speech;
pub mod store;
pub mod transcription;

pub use error::{Error, Recovery, Result};

use std::path::PathBuf;

/// Where everything lives on disk, given at startup (docs/adr/0012). Core never builds these from the app's name.
#[derive(Debug, Clone)]
pub struct Paths {
    /// The app's own folder: the database, `assets/`, models, the MCP config and socket.
    pub app_data: PathBuf,
    /// The database file.
    pub database: PathBuf,
    /// Read-only files shipped with the app (the Silero VAD model).
    pub resources: PathBuf,
    /// Log files.
    pub logs: PathBuf,
    /// The user's Downloads folder.
    pub downloads: PathBuf,
    /// The `llama-server` binary, when the app ships one.
    pub llama_server: Option<PathBuf>,
}

/// The Keychain item that holds the key API keys are encrypted with (docs/adr/0012).
#[derive(Debug, Clone)]
pub struct KeychainItem {
    pub service: String,
    pub account: String,
}

/// The current time as Unix milliseconds, the unit of every `*_at` field.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or_default()
}

/// `text` on one line: every run of whitespace, line breaks included, as one space.
pub fn collapse_spaces(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A new random id, as every row id is made.
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Declares an id newtype: a `String` that names one kind of row, so ids of different kinds can't be mixed up.
#[macro_export]
macro_rules! define_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub String);

        impl $name {
            /// A new random id.
            pub fn new_random() -> Self {
                Self($crate::new_id())
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self(value)
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                Self(value.to_string())
            }
        }

        impl rusqlite::ToSql for $name {
            fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
                self.0.to_sql()
            }
        }

        impl rusqlite::types::FromSql for $name {
            fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
                String::column_result(value).map(Self)
            }
        }
    };
}
