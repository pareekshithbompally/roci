//! MCP: connected servers, and the coding agents (Claude Code, Codex, OpenCode) the app is registered with as their
//! MCP server (docs/adr/0004).
//
// wired when ai::mcp merges: every method answers `unavailable` until then.

use crate::{ApiError, ApiResult, Backend};

const NOT_YET: &str = "MCP is not wired into the backend yet";

impl Backend {
    /// Registers the app as an MCP server in a coding agent's config (`claude_code`, `codex`, `opencode`).
    pub async fn register_coding_agent(&self, agent: String) -> ApiResult<()> {
        let _ = agent;
        Err(ApiError::unavailable(NOT_YET))
    }

    /// Removes the app from a coding agent's config.
    pub async fn unregister_coding_agent(&self, agent: String) -> ApiResult<()> {
        let _ = agent;
        Err(ApiError::unavailable(NOT_YET))
    }

    /// Relays a coding agent's stdio to the app's MCP socket (the app launched with the `mcp` argument).
    pub async fn run_mcp_relay(&self) -> ApiResult<()> {
        Err(ApiError::unavailable(NOT_YET))
    }
}
