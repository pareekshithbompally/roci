//! What our MCP server tells the coding agents that connect to it, naming the app as the user knows it.

/// The server's instructions for an app called `app_name`.
pub fn make_mcp_server_instructions(app_name: &str) -> String {
    format!(
        "{app_name} holds the user's recorded meetings (transcripts, summaries, action items), their todos, and their \
{app_name} chat history. Use roci_knowledge: find (in meetings, chats, todos, memories or people_and_projects), then read for one meeting, \
chat or entity in full."
    )
}
