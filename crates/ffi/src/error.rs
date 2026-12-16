//! The errors that cross: the API's one error out to Swift, and the ones Swift's implementations of the Apple traits
//! throw back in.

use uniffi::UnexpectedUniFFICallbackError;

use crate::types::{IntegrationKind, ModelChoiceJob};

/// Every failure at the API boundary (`api::ApiError`): a stable snake_case `code` the app keys its sentences on,
/// a `message` for logs, and what the user can do about it when there is something (`recovery`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum ApiError {
    #[error("{code}: {message}")]
    Failed {
        code: String,
        message: String,
        recovery: Option<Recovery>,
    },
}

impl From<roci_api::ApiError> for ApiError {
    fn from(error: roci_api::ApiError) -> Self {
        Self::Failed {
            code: error.code,
            message: error.message,
            recovery: error.recovery.map(Into::into),
        }
    }
}

/// What the user can do about a failure (`core::Recovery`); the app names the place and writes the words.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum Recovery {
    AddApiKey { provider: String },
    ChooseModel { job: ModelChoiceJob },
    ChooseLanguages,
    EnableIntegration { kind: IntegrationKind },
    Retry,
    DownloadAgain,
    AllowKeychain,
}

impl From<roci_core::Recovery> for Recovery {
    fn from(recovery: roci_core::Recovery) -> Self {
        use roci_core::Recovery as Core;
        match recovery {
            Core::AddApiKey { provider } => Self::AddApiKey { provider },
            Core::ChooseModel { job } => Self::ChooseModel { job: job.into() },
            Core::ChooseLanguages => Self::ChooseLanguages,
            Core::EnableIntegration { kind } => Self::EnableIntegration { kind: kind.into() },
            Core::Retry => Self::Retry,
            Core::DownloadAgain => Self::DownloadAgain,
            Core::AllowKeychain => Self::AllowKeychain,
        }
    }
}

/// A failure a platform implementation (PDFs, the calendar, notifications, launching the app) reports.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum PlatformError {
    /// The feature can't run here.
    #[error("unavailable: {message}")]
    Unavailable { message: String },
    #[error("{message}")]
    Failed { message: String },
}

impl From<UnexpectedUniFFICallbackError> for PlatformError {
    fn from(error: UnexpectedUniFFICallbackError) -> Self {
        Self::Failed { message: error.reason }
    }
}

impl From<PlatformError> for roci_core::Error {
    fn from(error: PlatformError) -> Self {
        match error {
            PlatformError::Unavailable { message } => roci_core::Error::Unavailable(message),
            PlatformError::Failed { message } => roci_core::Error::Internal(message),
        }
    }
}

/// A failure of Apple's on-device model, as FoundationModels reports it (`ai::providers::apple_on_device::AppleFailure`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum AppleModelError {
    /// The prompt didn't fit; retry once with a shorter excerpt.
    #[error("context window: {detail:?}")]
    ContextWindow { detail: Option<String> },
    /// Apple's guardrails declined the content.
    #[error("refused: {detail:?}")]
    Refused { detail: Option<String> },
    #[error("unavailable: {detail:?}")]
    Unavailable { detail: Option<String> },
    #[error("timeout: {detail:?}")]
    Timeout { detail: Option<String> },
    #[error("failed: {detail:?}")]
    Failed { detail: Option<String> },
}

impl From<UnexpectedUniFFICallbackError> for AppleModelError {
    fn from(error: UnexpectedUniFFICallbackError) -> Self {
        Self::Failed {
            detail: Some(error.reason),
        }
    }
}

impl From<AppleModelError> for roci_ai::providers::apple_on_device::AppleFailure {
    fn from(error: AppleModelError) -> Self {
        use roci_ai::providers::apple_on_device::AppleFailureKind as Kind;
        let (kind, detail) = match error {
            AppleModelError::ContextWindow { detail } => (Kind::ContextWindow, detail),
            AppleModelError::Refused { detail } => (Kind::Refused, detail),
            AppleModelError::Unavailable { detail } => (Kind::Unavailable, detail),
            AppleModelError::Timeout { detail } => (Kind::Timeout, detail),
            AppleModelError::Failed { detail } => (Kind::Failed, detail),
        };
        Self { kind, detail }
    }
}

/// Why an Apple speech call failed (`core::transcription::apple::AppleSpeechError`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum AppleSpeechError {
    #[error("unavailable: {message}")]
    Unavailable { message: String },
    #[error("timeout")]
    Timeout,
    /// Speech Recognition is off for the app.
    #[error("not authorized")]
    NotAuthorized,
    /// The language's speech model isn't downloaded.
    #[error("model not ready")]
    ModelNotReady,
    #[error("unsupported language")]
    UnsupportedLanguage,
    #[error("{message}")]
    Failed { message: String },
}

impl From<UnexpectedUniFFICallbackError> for AppleSpeechError {
    fn from(error: UnexpectedUniFFICallbackError) -> Self {
        Self::Failed { message: error.reason }
    }
}

impl From<AppleSpeechError> for roci_core::transcription::apple::AppleSpeechError {
    fn from(error: AppleSpeechError) -> Self {
        match error {
            AppleSpeechError::Unavailable { message } => Self::Unavailable(message),
            AppleSpeechError::Timeout => Self::Timeout,
            AppleSpeechError::NotAuthorized => Self::NotAuthorized,
            AppleSpeechError::ModelNotReady => Self::ModelNotReady,
            AppleSpeechError::UnsupportedLanguage => Self::UnsupportedLanguage,
            AppleSpeechError::Failed { message } => Self::Failed(message),
        }
    }
}
