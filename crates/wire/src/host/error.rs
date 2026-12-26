//! From the backend's error types to the wire's, and back.

use crate::*;

impl From<roci_api::ApiError> for ApiError {
    fn from(error: roci_api::ApiError) -> Self {
        Self::Failed {
            code: error.code,
            message: error.message,
            recovery: error.recovery.map(Into::into),
        }
    }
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
