//! The LLM layer, on Rig (docs/adr/0013): model providers, the agent loop and its rules, the tools it calls (which call
//! core directly), MCP as client and server, structured output and the prompts. It knows nothing about a UI; the `api`
//! crate combines it with `core`.

pub mod agent;
pub mod mcp;
pub mod prompts;
pub mod providers;
pub mod structured;
pub mod tools;

/// The ai crate's one error type (docs/adr/0007). Every code is stable snake_case; api passes it on as `ApiError.code`.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A failure from core (storage, search, models), with core's own code.
    #[error(transparent)]
    Core(#[from] roci_core::Error),
    /// The provider refused the request or failed (HTTP status, rate limit, bad request).
    #[error("provider: {0}")]
    Provider(String),
    /// The provider couldn't be reached.
    #[error("network: {0}")]
    Network(String),
    /// The provider rejected the API key.
    #[error("unauthorized: {0}")]
    Unauthorized(String),
    /// The request didn't fit the model's context window.
    #[error("context too long: {0}")]
    ContextTooLong(String),
    /// The model's output didn't match the schema it was given.
    #[error("invalid output: {0}")]
    InvalidOutput(String),
    /// A tool failed.
    #[error("tool {tool}: {message}")]
    Tool { tool: String, message: String },
    /// An MCP server failed or refused.
    #[error("mcp: {0}")]
    Mcp(String),
    /// The caller asked for something invalid.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// The run was cancelled.
    #[error("cancelled")]
    Cancelled,
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

impl Error {
    /// The stable code the apps key their messages on.
    pub fn code(&self) -> &'static str {
        match self {
            Error::Core(error) => error.code(),
            Error::Provider(_) => "provider",
            Error::Network(_) => "network",
            Error::Unauthorized(_) => "unauthorized",
            Error::ContextTooLong(_) => "context_too_long",
            Error::InvalidOutput(_) => "invalid_output",
            Error::Tool { .. } => "tool_failed",
            Error::Mcp(_) => "mcp",
            Error::InvalidInput(_) => "invalid_input",
            Error::Cancelled => "cancelled",
        }
    }
}

impl Error {
    /// What the user can do about it, when there is something: core's recovery, or try again when the provider
    /// couldn't be reached.
    pub fn recovery(&self) -> Option<roci_core::Recovery> {
        match self {
            Error::Core(error) => error.recovery(),
            Error::Network(_) => Some(roci_core::Recovery::Retry),
            _ => None,
        }
    }
}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Error::InvalidOutput(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_errors_keep_their_code() {
        let error = Error::from(roci_core::Error::setup_required(
            roci_core::Recovery::Retry,
            "add a key",
        ));
        assert_eq!(error.code(), "setup_required");
        assert_eq!(Error::ContextTooLong("x".into()).code(), "context_too_long");
    }
}
