//! MCP: the client for the user's MCP servers (rig-rmcp, following `tools/list_changed`), whose tools join the agent's
//! registry as deferred tools (docs/adr/0014), and our own server, which serves the tool registry to coding agents over
//! a Unix socket and the stdio relay, and registers itself in their configs (docs/adr/0004). MCP Apps screens are not
//! ported (docs/adr/0005).

pub mod agents;
pub mod client;
pub mod config;
pub mod edit;
pub mod launcher;
pub mod pasted;
pub mod relay;
pub mod server;
pub mod shell_path;
pub mod stdio;
pub mod tools;

use std::path::{Path, PathBuf};

pub use client::{McpClient, McpServerInfo, McpToolInfo, McpToolOutput};
pub use config::McpSettings;
pub use relay::run_mcp_relay;
pub use server::{McpHost, McpServerIdentity};
pub use tools::{
    McpApprovalRequest, McpApprover, McpDecision, estimate_mcp_tool_tokens, load_mcp_tools, make_mcp_tool_key,
    register_mcp_tools,
};

/// The argument that turns the app binary into the stdio relay (`<app> mcp`).
pub const RELAY_ARG: &str = "mcp";

const SOCKET_FILE: &str = "mcp.sock";

/// `<app data>/mcp.sock`, shared by the server and the relay.
pub fn get_socket_path(app_data: &Path) -> PathBuf {
    app_data.join(SOCKET_FILE)
}
