//! The errors a platform implementation answers with.

use uniffi::UnexpectedUniFFICallbackError;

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
