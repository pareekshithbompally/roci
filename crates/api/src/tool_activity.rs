//! What a tool call did and on what, its arguments as lines, and its output as text: read here so the app parses none.

use roci_ai::tools::ToolResultMeta;
use roci_ai::tools::apple_calendar::APPLE_CALENDAR_TOOL;
use roci_ai::tools::apple_notes::APPLE_NOTES_TOOL;
use roci_ai::tools::find::FIND_TOOL;
use roci_ai::tools::read::READ_TOOL;
use roci_ai::tools::roci_settings::ROCI_SETTINGS_TOOL;
use roci_ai::tools::show::SHOW_TOOL;
use roci_ai::tools::suggest_memory::SUGGEST_MEMORY_TOOL;
use roci_ai::tools::suggest_todo::SUGGEST_TODO_TOOL;
use serde::Serialize;
use serde_json::Value;

/// The names providers give their own web search tool.
const WEB_SEARCH_TOOLS: [&str; 4] = ["webSearch", "web_search", "googleSearch", "browserSearch"];

/// The argument that says which way a built-in tool went, by tool.
const MODE_ARGUMENTS: [(&str, &str); 7] = [
    (FIND_TOOL, "in"),
    (SUGGEST_TODO_TOOL, "action"),
    (SUGGEST_MEMORY_TOOL, "action"),
    (SHOW_TOOL, "kind"),
    (APPLE_NOTES_TOOL, "action"),
    (APPLE_CALENDAR_TOOL, "action"),
    (ROCI_SETTINGS_TOOL, "action"),
];

/// What a call did (`key`, such as `find.meetings`, `read.document`, `web_search` or `mcp`) and what it worked on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ToolActivity {
    pub key: String,
    /// The query, the title, the site, the listing's limit, or the MCP server; None when the call names none.
    pub subject: Option<String>,
}

/// One argument as the call's row lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ToolArgument {
    pub name: String,
    pub value: String,
}

/// What a call to `name` is about to do, from its tool alone: its arguments aren't written yet.
pub(crate) fn read_preparing(name: &str, server: Option<&str>) -> ToolActivity {
    let key = match server {
        Some(_) => "mcp",
        None if WEB_SEARCH_TOOLS.contains(&name) => "web_search",
        None => name,
    };
    ToolActivity {
        key: key.into(),
        subject: server.map(str::to_string),
    }
}

/// The activity of a call to `name` with `input`; `meta` is what its result showed, `server` the MCP server it ran on.
pub(crate) fn read_activity(
    name: &str,
    input: &Value,
    meta: Option<&ToolResultMeta>,
    server: Option<&str>,
) -> ToolActivity {
    if server.is_some() {
        return read_preparing(name, server);
    }
    let text = |field: &str| {
        input
            .get(field)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string)
    };
    if WEB_SEARCH_TOOLS.contains(&name) {
        let site = input.get("url").and_then(Value::as_str).and_then(read_host);
        return match (text("query"), site) {
            (None, Some(site)) => ToolActivity {
                key: "web_search.site".into(),
                subject: Some(site.to_string()),
            },
            (query, _) => ToolActivity {
                key: "web_search".into(),
                subject: query,
            },
        };
    }
    if name == READ_TOOL {
        let (key, subject) = if input.get("chat_id").is_some() {
            (
                "read.chat",
                meta.and_then(|m| m.chat_citations.first())
                    .map(|c| c.chat_title.clone()),
            )
        } else if input.get("entity_id").is_some() {
            (
                "read.entity",
                meta.and_then(|m| m.entity_citations.first()).map(|e| e.name.clone()),
            )
        } else if input.get("document_id").is_some() {
            (
                "read.document",
                meta.and_then(|m| m.document_citations.first()).map(|c| c.name.clone()),
            )
        } else {
            (
                "read.meeting",
                meta.and_then(|m| m.citations.first()).map(|c| c.meeting_title.clone()),
            )
        };
        return ToolActivity {
            key: key.into(),
            subject,
        };
    }
    let mode = MODE_ARGUMENTS
        .iter()
        .find(|(tool, _)| *tool == name)
        .and_then(|(_, field)| input.get(*field))
        .and_then(Value::as_str);
    let Some(mode) = mode else {
        return ToolActivity {
            key: name.into(),
            subject: text("query"),
        };
    };
    let query = text("query");
    match name {
        FIND_TOOL if query.is_none() => ToolActivity {
            key: format!("find.{mode}.list"),
            subject: input.get("limit").and_then(Value::as_u64).map(|l| l.to_string()),
        },
        FIND_TOOL => ToolActivity {
            key: format!("find.{mode}"),
            subject: query,
        },
        SHOW_TOOL => ToolActivity {
            key: format!("show.{mode}"),
            subject: text("title"),
        },
        _ => ToolActivity {
            key: format!("{name}.{mode}"),
            subject: text("text").or_else(|| text("title")).or(query),
        },
    }
}

/// The host of a web address.
fn read_host(url: &str) -> Option<&str> {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split(['/', '?', '#']).next().filter(|host| !host.is_empty())
}

/// Each argument by name: text as it is, a list joined, anything nested as JSON; none empty.
pub(crate) fn list_arguments(input: &Value) -> Vec<ToolArgument> {
    let Some(fields) = input.as_object() else {
        return Vec::new();
    };
    let mut arguments: Vec<ToolArgument> = fields
        .iter()
        .filter_map(|(name, value)| {
            let value = match value {
                Value::Null => return None,
                Value::String(text) => text.clone(),
                Value::Array(items) => items
                    .iter()
                    .map(|item| item.as_str().map_or_else(|| item.to_string(), str::to_string))
                    .collect::<Vec<_>>()
                    .join(", "),
                other => other.to_string(),
            };
            (!value.is_empty()).then(|| ToolArgument {
                name: name.clone(),
                value,
            })
        })
        .collect();
    arguments.sort_by(|a, b| a.name.cmp(&b.name));
    arguments
}

/// Output that is a JSON object or list, indented; anything else as it is.
pub(crate) fn make_pretty_output(content: &str) -> String {
    match serde_json::from_str::<Value>(content) {
        Ok(value @ (Value::Object(_) | Value::Array(_))) => {
            serde_json::to_string_pretty(&value).unwrap_or_else(|_| content.to_string())
        }
        _ => content.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_find_reads_as_its_kind_and_query_and_an_mcp_call_as_its_server() {
        let find = read_activity("find", &json!({"in": "meetings", "query": " budget "}), None, None);
        assert_eq!(find.key, "find.meetings");
        assert_eq!(find.subject.as_deref(), Some("budget"));
        let listing = read_activity("find", &json!({"in": "chats", "limit": 5}), None, None);
        assert_eq!(
            (listing.key.as_str(), listing.subject.as_deref()),
            ("find.chats.list", Some("5"))
        );
        let mcp = read_activity("create_issue", &json!({"title": "x"}), None, Some("linear"));
        assert_eq!((mcp.key.as_str(), mcp.subject.as_deref()), ("mcp", Some("linear")));
    }
}
