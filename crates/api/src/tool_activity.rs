//! What a tool call did and on what, its arguments as lines, and its output as text: read here so the app parses none.

use roci_ai::tools::ToolResultMeta;
use roci_ai::tools::apple_calendar::APPLE_CALENDAR_TOOL;
use roci_ai::tools::apple_notes::APPLE_NOTES_TOOL;
use roci_ai::tools::artifact::ARTIFACT_TOOL;
use roci_ai::tools::chart::CHART_TOOL;
use roci_ai::tools::knowledge::KNOWLEDGE_TOOL;
use roci_ai::tools::memory::MEMORY_TOOL;
use roci_ai::tools::people::PEOPLE_TOOL;
use roci_ai::tools::routine::ROUTINE_TOOL;
use roci_ai::tools::settings::SETTINGS_TOOL;
use roci_ai::tools::skill::SKILL_TOOL;
use roci_ai::tools::todo::TODO_TOOL;
use serde::Serialize;
use serde_json::Value;

/// The names providers give their own web search tool.
const WEB_SEARCH_TOOLS: [&str; 4] = ["webSearch", "web_search", "googleSearch", "browserSearch"];

/// The argument that says which way a built-in tool went, by tool.
const MODE_ARGUMENTS: [(&str, &str); 9] = [
    (ARTIFACT_TOOL, "action"),
    (TODO_TOOL, "action"),
    (MEMORY_TOOL, "action"),
    (CHART_TOOL, "kind"),
    (APPLE_NOTES_TOOL, "action"),
    (APPLE_CALENDAR_TOOL, "action"),
    (SETTINGS_TOOL, "action"),
    (SKILL_TOOL, "action"),
    (ROUTINE_TOOL, "action"),
];

/// What a call did (`key`, such as `roci_knowledge.find.meetings`, `roci_todo.create`, `web_search` or `mcp`) and what it worked on.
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
    if name == KNOWLEDGE_TOOL {
        return read_knowledge_activity(input, meta, text("query"));
    }
    if name == PEOPLE_TOOL {
        return read_people_activity(input);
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
    let subject = match name {
        CHART_TOOL => text("title"),
        // An update names no title: its result carries the artifact's. A read has none.
        ARTIFACT_TOOL => text("title").or_else(|| meta.and_then(|m| m.media.first()).map(|media| media.alt.clone())),
        ROUTINE_TOOL => text("routine").or_else(|| text("name")).or_else(|| text("query")),
        SKILL_TOOL => text("skill").or_else(|| text("name")).or_else(|| text("query")),
        _ => text("text").or_else(|| text("title")).or_else(|| text("query")),
    };
    ToolActivity {
        key: format!("{name}.{mode}"),
        subject,
    }
}

/// A roci_people call: its one change and whose card it is, or how many it suggests. Calls saved before `changes` are the change.
fn read_people_activity(input: &Value) -> ToolActivity {
    let changes = input.get("changes").and_then(Value::as_array).map(Vec::as_slice);
    let one = match changes {
        None => input,
        Some([one]) => one,
        Some(many) => {
            return ToolActivity {
                key: PEOPLE_TOOL.into(),
                subject: Some(many.len().to_string()),
            };
        }
    };
    let text = |field: &str| one.get(field).and_then(Value::as_str).map(str::to_owned);
    ToolActivity {
        key: format!("{PEOPLE_TOOL}.{}", text("action").unwrap_or_else(|| "update".into())),
        subject: text("name"),
    }
}

/// A roci_knowledge call: a find by its scope and query (a list by its limit), a read by what it read.
fn read_knowledge_activity(input: &Value, meta: Option<&ToolResultMeta>, query: Option<String>) -> ToolActivity {
    let field = |name: &str| input.get(name).and_then(Value::as_str);
    match (field("action"), field("in")) {
        (Some("read"), _) => read_read_activity(input, meta),
        (Some("find"), Some(scope)) if query.is_none() => ToolActivity {
            key: format!("{KNOWLEDGE_TOOL}.find.{scope}.list"),
            subject: input.get("limit").and_then(Value::as_u64).map(|l| l.to_string()),
        },
        (Some("find"), Some(scope)) => ToolActivity {
            key: format!("{KNOWLEDGE_TOOL}.find.{scope}"),
            subject: query,
        },
        _ => ToolActivity {
            key: KNOWLEDGE_TOOL.into(),
            subject: query,
        },
    }
}

/// A read by the id it was given; its subject is the title its result cited.
fn read_read_activity(input: &Value, meta: Option<&ToolResultMeta>) -> ToolActivity {
    let (kind, subject) = if input.get("chat_id").is_some() {
        (
            "chat",
            meta.and_then(|m| m.chat_citations.first())
                .map(|c| c.chat_title.clone()),
        )
    } else if input.get("entity_id").is_some() {
        (
            "entity",
            meta.and_then(|m| m.entity_citations.first()).map(|e| e.name.clone()),
        )
    } else if input.get("document_id").is_some() {
        (
            "document",
            meta.and_then(|m| m.document_citations.first()).map(|c| c.name.clone()),
        )
    } else {
        (
            "meeting",
            meta.and_then(|m| m.citations.first()).map(|c| c.meeting_title.clone()),
        )
    };
    ToolActivity {
        key: format!("{KNOWLEDGE_TOOL}.read.{kind}"),
        subject,
    }
}

/// The host of a web address.
fn read_host(url: &str) -> Option<&str> {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split(['/', '?', '#']).next().filter(|host| !host.is_empty())
}

/// Each argument by name: text as it is, a list joined, anything nested as JSON; none empty.
pub fn list_arguments(input: &Value) -> Vec<ToolArgument> {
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
    fn a_knowledge_call_reads_as_its_action_and_scope() {
        let call = |input: Value| read_activity(KNOWLEDGE_TOOL, &input, None, None);
        let find = call(json!({"action": "find", "in": "meetings", "query": " budget "}));
        assert_eq!(find.key, "roci_knowledge.find.meetings");
        assert_eq!(find.subject.as_deref(), Some("budget"));
        let listing = call(json!({"action": "find", "in": "chats", "limit": 5}));
        assert_eq!(
            (listing.key.as_str(), listing.subject.as_deref()),
            ("roci_knowledge.find.chats.list", Some("5"))
        );
        assert_eq!(
            call(json!({"action": "read", "document_id": "assets/x.pdf"})).key,
            "roci_knowledge.read.document"
        );
        assert_eq!(
            call(json!({"action": "read", "meeting_id": "m1"})).key,
            "roci_knowledge.read.meeting"
        );
        // A call still being written, or one with no action, is the tool alone.
        assert_eq!(call(json!({"in": "meetings"})).key, "roci_knowledge");
        assert_eq!(read_preparing(KNOWLEDGE_TOOL, None).key, "roci_knowledge");
    }

    #[test]
    fn a_change_reads_as_its_tool_and_action_and_an_mcp_call_as_its_server() {
        let todo = read_activity(
            TODO_TOOL,
            &json!({"action": "create", "text": "Book flights"}),
            None,
            None,
        );
        assert_eq!(
            (todo.key.as_str(), todo.subject.as_deref()),
            ("roci_todo.create", Some("Book flights"))
        );
        let chart = read_activity(CHART_TOOL, &json!({"kind": "stats", "title": "Q3"}), None, None);
        assert_eq!(
            (chart.key.as_str(), chart.subject.as_deref()),
            ("roci_chart.stats", Some("Q3"))
        );
        let mcp = read_activity("create_issue", &json!({"title": "x"}), None, Some("linear"));
        assert_eq!((mcp.key.as_str(), mcp.subject.as_deref()), ("mcp", Some("linear")));
    }
}
