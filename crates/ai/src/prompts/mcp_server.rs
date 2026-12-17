//! What our MCP server tells the coding agents that connect to it (`initialize`'s `instructions`), naming the app as the
//! user knows it (docs/adr/0012: the name is given, never written here).

/// The server's instructions for an app called `app_name`.
pub fn make_mcp_server_instructions(app_name: &str) -> String {
    format!(
        "{app_name} holds the user's recorded meetings (transcripts, summaries, action items), their todos, and their \
{app_name} chat history. Use find (in meetings, chats, todos, memories or people_and_projects), then read for one meeting, chat or \
entity in full."
    )
}
