//! Core's one error type.

use serde::{Deserialize, Serialize};

use crate::models::registry::sources::AddressProblem;
use crate::recording::MicHolder;
use crate::settings::default_models::ModelChoiceJob;
use crate::settings::integrations::IntegrationKind;

/// What the user can do about a failure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Recovery {
    /// Add (or fix) the provider's API key in Settings › Providers.
    AddApiKey { provider: String },
    /// Choose a model for the job in Settings › Default Models.
    ChooseModel { job: ModelChoiceJob },
    /// Choose the languages spoken in Settings › Personalization › Speech & Vocabulary.
    ChooseLanguages,
    /// Turn the integration on.
    EnableIntegration { kind: IntegrationKind },
    /// Try again (the network, or an app that wasn't running).
    Retry,
    /// Download the model again (its files are damaged).
    DownloadAgain,
    /// Let the app use its Keychain item.
    AllowKeychain,
}

impl Recovery {
    /// Whether setting up AI (a key, a model, a download) fixes it: the app offers Set up AI.
    pub fn is_setup(&self) -> bool {
        matches!(
            self,
            Self::AddApiKey { .. } | Self::ChooseModel { .. } | Self::DownloadAgain
        )
    }
}

/// Every core failure.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not found: {0}")]
    NotFound(String),
    #[error("conflict: {0}")]
    Conflict(String),
    /// An artifact was changed since the version a change was based on: read it again, then change it.
    #[error("the artifact is at version {current}, not the version this change was based on")]
    ArtifactChanged { current: u32 },
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// It can't be deleted while these use it (their names, joined by commas).
    #[error("in use by {0}")]
    InUse(String),
    #[error("constraint failed: {0}")]
    Constraint(String),
    #[error("database: {0}")]
    Database(String),
    /// A newer build of the app wrote the data: only an update can open it.
    #[error("the data is schema v{found}, newer than this build's v{supported}")]
    NewerData { found: u32, supported: u32 },
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("network: {0}")]
    Network(String),
    #[error("checksum mismatch: {0}")]
    ChecksumMismatch(String),
    #[error("keychain: {0}")]
    Keychain(String),
    #[error("unavailable: {0}")]
    Unavailable(String),
    /// A model's provider said no (the key, a limit, the request itself): asking again now gets the same answer.
    #[error("{0}")]
    Refused(String),
    /// A server address that can't be used (Add Server, a server's base URL): its code says why.
    #[error("invalid address: {0:?}")]
    InvalidAddress(AddressProblem),
    /// The user must set something up first: the message says what, the recovery where.
    #[error("setup required: {message}")]
    SetupRequired { message: String, recovery: Recovery },
    /// The microphone is taken: a recording, a dictation and a voice conversation never run together. Its code names the holder.
    #[error("microphone busy: {0:?}")]
    MicBusy(MicHolder),
    #[error("cancelled")]
    Cancelled,
    #[error("{0}")]
    Internal(String),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

impl Error {
    /// The stable code the apps key their messages on.
    pub fn code(&self) -> &'static str {
        match self {
            Error::NotFound(_) => "not_found",
            Error::Conflict(_) => "conflict",
            Error::ArtifactChanged { .. } => "artifact_changed",
            Error::InvalidInput(_) => "invalid_input",
            Error::InUse(_) => "in_use",
            Error::Constraint(_) => "constraint",
            Error::Database(_) => "database",
            Error::NewerData { .. } => "newer_data",
            Error::Io(_) => "io",
            Error::Network(_) => "network",
            Error::ChecksumMismatch(_) => "checksum_mismatch",
            Error::Keychain(_) => "keychain",
            Error::Unavailable(_) => "unavailable",
            Error::Refused(_) => "provider",
            Error::InvalidAddress(AddressProblem::Invalid) => "invalid_address",
            Error::InvalidAddress(AddressProblem::NeedsHttps) => "needs_https",
            Error::SetupRequired { .. } => "setup_required",
            Error::MicBusy(MicHolder::Meeting) => "mic_busy_meeting",
            Error::MicBusy(MicHolder::Dictation) => "mic_busy_dictation",
            Error::MicBusy(MicHolder::Conversation) => "mic_busy_conversation",
            Error::Cancelled => "cancelled",
            Error::Internal(_) => "internal",
        }
    }
}

impl Error {
    pub fn setup_required(recovery: Recovery, message: impl Into<String>) -> Self {
        Error::SetupRequired {
            message: message.into(),
            recovery,
        }
    }

    /// Whether the same call would fail the same way until something changes: a provider's refusal, or setup to do.
    pub fn is_lasting(&self) -> bool {
        matches!(self, Error::Refused(_) | Error::SetupRequired { .. })
    }

    /// What the user can do about it, when there is something.
    pub fn recovery(&self) -> Option<Recovery> {
        match self {
            Error::SetupRequired { recovery, .. } => Some(recovery.clone()),
            Error::Network(_) => Some(Recovery::Retry),
            Error::ChecksumMismatch(_) => Some(Recovery::DownloadAgain),
            Error::Keychain(_) => Some(Recovery::AllowKeychain),
            _ => None,
        }
    }
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        match &error {
            rusqlite::Error::QueryReturnedNoRows => Error::NotFound("Entity not found".to_string()),
            rusqlite::Error::SqliteFailure(failure, _) if failure.code == rusqlite::ErrorCode::ConstraintViolation => {
                match failure.extended_code {
                    rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE | rusqlite::ffi::SQLITE_CONSTRAINT_PRIMARYKEY => {
                        Error::Conflict(error.to_string())
                    }
                    _ => Error::Constraint(error.to_string()),
                }
            }
            _ => Error::Database(error.to_string()),
        }
    }
}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Error::InvalidInput(error.to_string())
    }
}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        Error::Network(error.to_string())
    }
}

impl From<tokio::task::JoinError> for Error {
    fn from(error: tokio::task::JoinError) -> Self {
        Error::Internal(format!("background task failed: {error}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    /// Schema with UNIQUE, CHECK and FOREIGN KEY constraints, to trigger real `SqliteFailure` values.
    fn open_test_connection() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE parents (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
             CREATE TABLE children (
                 id INTEGER PRIMARY KEY,
                 parent_id INTEGER NOT NULL,
                 age INTEGER CHECK (age >= 0),
                 FOREIGN KEY (parent_id) REFERENCES parents(id)
             );",
        )
        .unwrap();
        conn
    }

    #[test]
    fn unique_violation_maps_to_conflict() {
        let conn = open_test_connection();
        conn.execute("INSERT INTO parents (name) VALUES ('alice')", []).unwrap();
        let error = Error::from(
            conn.execute("INSERT INTO parents (name) VALUES ('alice')", [])
                .unwrap_err(),
        );
        assert_eq!(error.code(), "conflict");
    }

    #[test]
    fn check_violation_maps_to_constraint() {
        let conn = open_test_connection();
        conn.execute("INSERT INTO parents (name) VALUES ('alice')", []).unwrap();
        let error = Error::from(
            conn.execute("INSERT INTO children (parent_id, age) VALUES (1, -1)", [])
                .unwrap_err(),
        );
        assert_eq!(error.code(), "constraint");
    }

    #[test]
    fn foreign_key_violation_maps_to_constraint() {
        let conn = open_test_connection();
        let error = Error::from(
            conn.execute("INSERT INTO children (parent_id, age) VALUES (999, 1)", [])
                .unwrap_err(),
        );
        assert_eq!(error.code(), "constraint");
    }

    #[test]
    fn query_returned_no_rows_maps_to_not_found() {
        let conn = open_test_connection();
        let error = Error::from(
            conn.query_row("SELECT id FROM parents WHERE id = 1", [], |row| row.get::<_, i64>(0))
                .unwrap_err(),
        );
        assert_eq!(error.code(), "not_found");
        assert_eq!(error.to_string(), "not found: Entity not found");
    }
}
