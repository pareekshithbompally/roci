//! The one error the apps see: a stable snake_case `code` they key their sentences on, a `message` for logs.

use roci_core::Recovery;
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
    /// What the user can do about it, set where the failure is raised.
    pub recovery: Option<Recovery>,
}

pub type ApiResult<T> = Result<T, ApiError>;

impl ApiError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            recovery: None,
        }
    }

    /// The feature can't run here (yet).
    pub(crate) fn unavailable(message: impl Into<String>) -> Self {
        Self::new("unavailable", message)
    }
}

impl From<roci_core::Error> for ApiError {
    fn from(error: roci_core::Error) -> Self {
        Self {
            recovery: error.recovery(),
            ..Self::new(error.code(), error.to_string())
        }
    }
}

impl From<roci_ai::Error> for ApiError {
    fn from(error: roci_ai::Error) -> Self {
        Self {
            recovery: error.recovery(),
            ..Self::new(
                error.code(),
                read_provider_words(&error).unwrap_or_else(|| error.to_string()),
            )
        }
    }
}

/// A provider's refusal as the app shows it: its own words, or empty so the app says its own sentence.
fn read_provider_words(error: &roci_ai::Error) -> Option<String> {
    match error {
        roci_ai::Error::Provider(words) | roci_ai::Error::RateLimited(words) => Some(words.clone()),
        _ => None,
    }
}

/// A failed reply's error as it is saved: its code and recovery, and its sentence (`describe_failure`).
pub(crate) fn describe_reply_failure(error: &roci_ai::Error) -> ApiError {
    ApiError {
        code: error.code().into(),
        message: read_provider_words(error).unwrap_or_else(|| describe_failure(error)),
        recovery: error.recovery(),
    }
}

/// An error as the sentence a failed meeting step records: the text inside the error, without its kind.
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
            | Core::SetupRequired { message: m, .. }
            | Core::Internal(m),
        )
        | Ai::Provider(m)
        | Ai::Network(m)
        | Ai::Unauthorized { message: m, .. }
        | Ai::Refused { message: m, .. }
        | Ai::ContextTooLong(m)
        | Ai::InvalidOutput(m)
        | Ai::Mcp(m)
        | Ai::RateLimited(m)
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
            (Core::InUse("x".into()).into(), "in_use"),
            (Core::ArtifactChanged { current: 2 }.into(), "artifact_changed"),
            (Core::InvalidInput("x".into()).into(), "invalid_input"),
            (Core::Constraint("x".into()).into(), "constraint"),
            (Core::Database("x".into()).into(), "database"),
            (Core::NewerData { found: 2, supported: 1 }.into(), "newer_data"),
            (Core::Io(std::io::Error::other("x")).into(), "io"),
            (Core::Network("x".into()).into(), "network"),
            (Core::ChecksumMismatch("x".into()).into(), "checksum_mismatch"),
            (Core::Keychain("x".into()).into(), "keychain"),
            (Core::Unavailable("x".into()).into(), "unavailable"),
            (
                Core::InvalidAddress(roci_core::models::registry::sources::AddressProblem::NeedsHttps).into(),
                "needs_https",
            ),
            (Core::setup_required(Recovery::Retry, "x").into(), "setup_required"),
            (
                Core::MicBusy(roci_core::recording::MicHolder::Meeting).into(),
                "mic_busy_meeting",
            ),
            (
                Core::MicBusy(roci_core::recording::MicHolder::Dictation).into(),
                "mic_busy_dictation",
            ),
            (
                Core::MicBusy(roci_core::recording::MicHolder::Conversation).into(),
                "mic_busy_conversation",
            ),
            (Core::Cancelled.into(), "cancelled"),
            (core().into(), "internal"),
            (
                Ai::Core(Core::setup_required(Recovery::Retry, "x")).into(),
                "setup_required",
            ),
            (Core::Refused("x".into()).into(), "provider"),
            (Ai::Core(core()).into(), "internal"),
            (Ai::Provider("x".into()).into(), "provider"),
            (Ai::Network("x".into()).into(), "network"),
            (
                Ai::Unauthorized {
                    provider: "openai".into(),
                    message: "x".into(),
                }
                .into(),
                "unauthorized",
            ),
            (Ai::ContextTooLong("x".into()).into(), "context_too_long"),
            (Ai::InvalidOutput("x".into()).into(), "invalid_output"),
            (
                Ai::Tool {
                    tool: "probe".into(),
                    message: "x".into(),
                }
                .into(),
                "tool_failed",
            ),
            (Ai::Mcp("x".into()).into(), "mcp"),
            (Ai::MissingLauncher("x".into()).into(), "missing_launcher"),
            (Ai::InvalidInput("x".into()).into(), "invalid_input"),
            (Ai::RateLimited("x".into()).into(), "rate_limited"),
            (Ai::EmptyReply { reason: "stop".into() }.into(), "empty_reply"),
            (
                Ai::Silent {
                    provider: "Gemini".into(),
                    seconds: 60,
                }
                .into(),
                "provider_silent",
            ),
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
            | Core::InUse(_)
            | Core::ArtifactChanged { .. }
            | Core::InvalidInput(_)
            | Core::Constraint(_)
            | Core::Database(_)
            | Core::NewerData { .. }
            | Core::Io(_)
            | Core::Network(_)
            | Core::ChecksumMismatch(_)
            | Core::Keychain(_)
            | Core::Unavailable(_)
            | Core::Refused(_)
            | Core::InvalidAddress(_)
            | Core::SetupRequired { .. }
            | Core::MicBusy(_)
            | Core::Cancelled
            | Core::Internal(_) => {}
        };
        let _ = |error: &Ai| match error {
            Ai::Core(_)
            | Ai::Provider(_)
            | Ai::Network(_)
            | Ai::Unauthorized { .. }
            | Ai::Refused { .. }
            | Ai::ContextTooLong(_)
            | Ai::InvalidOutput(_)
            | Ai::Tool { .. }
            | Ai::Mcp(_)
            | Ai::MissingLauncher(_)
            | Ai::InvalidInput(_)
            | Ai::Silent { .. }
            | Ai::RateLimited(_)
            | Ai::EmptyReply { .. }
            | Ai::Cancelled => {}
        };
    }

    #[test]
    fn the_recovery_crosses_from_where_the_failure_was_raised() {
        use roci_core::Error as Core;
        use roci_core::settings::default_models::ModelChoiceJob;
        let choose = Recovery::ChooseModel {
            job: ModelChoiceJob::Summary,
        };
        let error = ApiError::from(Core::setup_required(choose.clone(), "Choose one"));
        assert_eq!(error.recovery, Some(choose));
        assert_eq!(
            ApiError::from(Core::ChecksumMismatch("x".into())).recovery,
            Some(Recovery::DownloadAgain)
        );
        assert_eq!(
            ApiError::from(Core::Keychain("x".into())).recovery,
            Some(Recovery::AllowKeychain)
        );
        assert_eq!(
            ApiError::from(roci_ai::Error::Network("x".into())).recovery,
            Some(Recovery::Retry)
        );
        assert_eq!(ApiError::from(Core::NotFound("x".into())).recovery, None);
    }
}
