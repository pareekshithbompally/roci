//! The one error the apps see (docs/adr/0007): a stable snake_case `code` they key their sentences on, and a `message`
//! for logs. Core's and ai's codes pass through unchanged.

use serde::Serialize;

/// Every failure at the API boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error)]
#[serde(rename_all = "snake_case")]
#[error("{code}: {message}")]
pub struct ApiError {
    /// Stable snake_case; changing one is a breaking change to the app.
    pub code: String,
    /// For logs; the app writes its own sentence from `code`.
    pub message: String,
}

pub type ApiResult<T> = Result<T, ApiError>;

impl ApiError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }

    /// The feature can't run here (yet).
    pub(crate) fn unavailable(message: impl Into<String>) -> Self {
        Self::new("unavailable", message)
    }
}

impl From<roci_core::Error> for ApiError {
    fn from(error: roci_core::Error) -> Self {
        Self::new(error.code(), error.to_string())
    }
}

impl From<roci_ai::Error> for ApiError {
    fn from(error: roci_ai::Error) -> Self {
        Self::new(error.code(), error.to_string())
    }
}

/// An error as the sentence a failed meeting step records (the user reads it under the meeting): the text inside the
/// error, without its kind.
pub(crate) fn describe_failure(error: &roci_ai::Error) -> String {
    use roci_ai::Error as Ai;
    use roci_core::Error as Core;
    let text = match error {
        Ai::Core(
            Core::NotFound(m)
            | Core::Conflict(m)
            | Core::InvalidInput(m)
            | Core::Constraint(m)
            | Core::Database(m)
            | Core::Network(m)
            | Core::ChecksumMismatch(m)
            | Core::Keychain(m)
            | Core::Unavailable(m)
            | Core::SetupRequired(m)
            | Core::Internal(m),
        )
        | Ai::Provider(m)
        | Ai::Network(m)
        | Ai::Unauthorized(m)
        | Ai::ContextTooLong(m)
        | Ai::InvalidOutput(m)
        | Ai::Mcp(m)
        | Ai::InvalidInput(m)
        | Ai::Tool { message: m, .. } => m.clone(),
        other => other.to_string(),
    };
    if text.is_empty() {
        "Something went wrong".into()
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_core_and_ai_error_keeps_its_stable_code() {
        use roci_ai::Error as Ai;
        use roci_core::Error as Core;
        let core = || Core::Internal("x".into());
        let cases: Vec<(ApiError, &str)> = vec![
            (Core::NotFound("x".into()).into(), "not_found"),
            (Core::Conflict("x".into()).into(), "conflict"),
            (Core::InvalidInput("x".into()).into(), "invalid_input"),
            (Core::Constraint("x".into()).into(), "constraint"),
            (Core::Database("x".into()).into(), "database"),
            (Core::Io(std::io::Error::other("x")).into(), "io"),
            (Core::Network("x".into()).into(), "network"),
            (Core::ChecksumMismatch("x".into()).into(), "checksum_mismatch"),
            (Core::Keychain("x".into()).into(), "keychain"),
            (Core::Unavailable("x".into()).into(), "unavailable"),
            (Core::SetupRequired("x".into()).into(), "setup_required"),
            (Core::Cancelled.into(), "cancelled"),
            (core().into(), "internal"),
            (Ai::Core(Core::SetupRequired("x".into())).into(), "setup_required"),
            (Ai::Core(core()).into(), "internal"),
            (Ai::Provider("x".into()).into(), "provider"),
            (Ai::Network("x".into()).into(), "network"),
            (Ai::Unauthorized("x".into()).into(), "unauthorized"),
            (Ai::ContextTooLong("x".into()).into(), "context_too_long"),
            (Ai::InvalidOutput("x".into()).into(), "invalid_output"),
            (
                Ai::Tool {
                    tool: "find".into(),
                    message: "x".into(),
                }
                .into(),
                "tool_failed",
            ),
            (Ai::Mcp("x".into()).into(), "mcp"),
            (Ai::InvalidInput("x".into()).into(), "invalid_input"),
            (Ai::Cancelled.into(), "cancelled"),
        ];
        for (error, code) in cases {
            assert_eq!(error.code, code, "{error:?}");
            assert!(!error.message.is_empty(), "{error:?}");
        }
        // A variant added to either error stops this compiling until the table above has a row for it.
        let _ = |error: &Core| match error {
            Core::NotFound(_)
            | Core::Conflict(_)
            | Core::InvalidInput(_)
            | Core::Constraint(_)
            | Core::Database(_)
            | Core::Io(_)
            | Core::Network(_)
            | Core::ChecksumMismatch(_)
            | Core::Keychain(_)
            | Core::Unavailable(_)
            | Core::SetupRequired(_)
            | Core::Cancelled
            | Core::Internal(_) => {}
        };
        let _ = |error: &Ai| match error {
            Ai::Core(_)
            | Ai::Provider(_)
            | Ai::Network(_)
            | Ai::Unauthorized(_)
            | Ai::ContextTooLong(_)
            | Ai::InvalidOutput(_)
            | Ai::Tool { .. }
            | Ai::Mcp(_)
            | Ai::InvalidInput(_)
            | Ai::Cancelled => {}
        };
    }
}
