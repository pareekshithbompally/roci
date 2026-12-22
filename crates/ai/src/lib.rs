//! The LLM layer, on Rig (docs/adr/0013): providers, the agent loop, its tools, MCP, structured output and the prompts.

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
    /// The provider rejected the API key, or there is none to send; `provider` names it where known.
    #[error("unauthorized: {message}")]
    Unauthorized { provider: String, message: String },
    /// The provider answered with an HTTP failure `status` (a model list): 401 and 403 are a key it refused.
    #[error("provider refused ({status}): {message}")]
    Refused {
        provider: String,
        status: u16,
        message: String,
    },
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
    /// The program that launches an MCP server isn't installed; the command as the server's entry names it.
    #[error("{0} isn't installed")]
    MissingLauncher(String),
    /// The caller asked for something invalid.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// The provider sent nothing for `seconds` while the reply waited on it; `provider` is its name as the user knows it.
    #[error("{provider} didn't answer in {seconds} seconds")]
    Silent { provider: String, seconds: u64 },
    /// The provider is limiting this key's requests for now.
    #[error("rate limited: {0}")]
    RateLimited(String),
    /// The model answered with no words; `reason` is how its last call ended, as the provider said.
    #[error("no reply (finish reason: {reason})")]
    EmptyReply { reason: String },
    /// The run was cancelled.
    #[error("cancelled")]
    Cancelled,
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// An ai failure as core reads it, for core's seams that ai implements (docs/adr/0009); core's own kept as it was.
impl From<Error> for roci_core::Error {
    fn from(error: Error) -> Self {
        match error {
            Error::Core(error) => error,
            Error::Cancelled => roci_core::Error::Cancelled,
            Error::InvalidInput(message) => roci_core::Error::InvalidInput(message),
            Error::Network(message) => roci_core::Error::Network(message),
            refused @ (Error::Provider(_)
            | Error::Unauthorized { .. }
            | Error::Refused { .. }
            | Error::RateLimited(_)) => roci_core::Error::Refused(refused.to_string()),
            other => roci_core::Error::Internal(other.to_string()),
        }
    }
}

impl Error {
    /// The stable code the apps key their messages on.
    pub fn code(&self) -> &'static str {
        match self {
            Error::Core(error) => error.code(),
            Error::Provider(_) => "provider",
            Error::Network(_) => "network",
            Error::Unauthorized { .. } => "unauthorized",
            Error::Refused { status: 401 | 403, .. } => "unauthorized",
            Error::Refused { .. } => "provider",
            Error::ContextTooLong(_) => "context_too_long",
            Error::InvalidOutput(_) => "invalid_output",
            Error::Tool { .. } => "tool_failed",
            Error::Mcp(_) => "mcp",
            Error::MissingLauncher(_) => "missing_launcher",
            Error::InvalidInput(_) => "invalid_input",
            Error::Silent { .. } => "provider_silent",
            Error::RateLimited(_) => "rate_limited",
            Error::EmptyReply { .. } => "empty_reply",
            Error::Cancelled => "cancelled",
        }
    }
}

impl Error {
    /// What the user can do about it, when there is something.
    pub fn recovery(&self) -> Option<roci_core::Recovery> {
        match self {
            Error::Core(error) => error.recovery(),
            Error::Network(_) | Error::Silent { .. } | Error::RateLimited(_) | Error::EmptyReply { .. } => {
                Some(roci_core::Recovery::Retry)
            }
            Error::Unauthorized { provider, .. }
            | Error::Refused {
                provider,
                status: 401 | 403,
                ..
            } if !provider.is_empty() => Some(roci_core::Recovery::AddApiKey {
                provider: provider.clone(),
            }),
            _ => None,
        }
    }

    /// The error naming `provider` (the one whose call failed) where it names none yet.
    pub fn for_provider(self, provider: &str) -> Self {
        match self {
            Error::Unauthorized {
                provider: named,
                message,
            } if named.is_empty() => Error::Unauthorized {
                provider: provider.to_string(),
                message,
            },
            Error::Refused {
                provider: named,
                status,
                message,
            } if named.is_empty() => Error::Refused {
                provider: provider.to_string(),
                status,
                message,
            },
            other => other,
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

    #[test]
    fn a_refused_key_names_its_provider_so_the_app_can_ask_for_it() {
        let refused = Error::Refused {
            provider: String::new(),
            status: 401,
            message: "401 Unauthorized".into(),
        };
        assert_eq!(refused.code(), "unauthorized");
        assert_eq!(refused.recovery(), None);
        assert_eq!(
            refused.for_provider("openai").recovery(),
            Some(roci_core::Recovery::AddApiKey {
                provider: "openai".into()
            })
        );
        let unauthorized = Error::Unauthorized {
            provider: String::new(),
            message: "bad key".into(),
        };
        assert_eq!(
            unauthorized.for_provider("groq").recovery(),
            Some(roci_core::Recovery::AddApiKey {
                provider: "groq".into()
            })
        );
        let missing = Error::Refused {
            provider: "openai".into(),
            status: 404,
            message: "404 Not Found".into(),
        };
        assert_eq!(missing.code(), "provider");
        assert_eq!(missing.recovery(), None);
    }
}
