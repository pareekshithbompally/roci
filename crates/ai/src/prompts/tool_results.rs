//! Text the tools give the model that names the app: from `src/extensions/tools`, byte-identical apart from the app's
//! name, which comes from the identity values (docs/adr/0012).

/// How suggest_todo's description says a change is confirmed in the app's own chat (the same description goes to MCP
/// agents, whose changes save at once, so it names chat).
pub fn make_confirmed_on_a_card(app_name: &str) -> String {
    format!(
        "In {app_name}'s chat the user confirms it on a card before it is saved: there, say you proposed it, never that it is done."
    )
}

/// find in one document that has no text to search.
pub fn make_unsearchable_document(app_name: &str) -> String {
    format!("Nothing in that document can be searched: it has no text {app_name} can read (a scan?), or it is gone.")
}

/// find in memories while Memory is off.
pub fn make_memory_off(app_name: &str) -> String {
    format!("Memory is off in {app_name}.")
}

/// read of a document that has no text.
pub fn make_unreadable_document(app_name: &str) -> String {
    format!("It has no text {app_name} can read (a scan?): ask the user to send it whole.")
}

/// find's description of its `in` argument.
pub fn make_find_scopes(app_name: &str) -> String {
    format!(
        "meetings: what was said or decided. chats: only when the user means an earlier chat. documents: the files the user added to Knowledge, or one attached to this chat (give its document id), searched passage by passage, each with its page. todos: their to-dos. memories: what {app_name} remembers. people_and_projects: the people, organizations and projects across meetings and memory, by name or by what they work on; read one by its id for its open to-dos, relations and meetings."
    )
}
