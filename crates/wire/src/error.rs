//! The errors that cross: the API's one error out to Swift.

use serde::{Deserialize, Serialize};

use crate::{IntegrationKind, ModelChoiceJob};

/// Every failure at the API boundary: a stable snake_case `code` the app keys its sentences on, a `message` for logs.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize, Deserialize, uniffi::Error)]
pub enum ApiError {
    #[error("{code}: {message}")]
    Failed {
        code: String,
        message: String,
        recovery: Option<Recovery>,
    },
}

/// What the user can do about a failure (`core::Recovery`); the app names the place and writes the words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum Recovery {
    AddApiKey { provider: String },
    ChooseModel { job: ModelChoiceJob },
    ChooseLanguages,
    EnableIntegration { kind: IntegrationKind },
    Retry,
    DownloadAgain,
    AllowKeychain,
}
