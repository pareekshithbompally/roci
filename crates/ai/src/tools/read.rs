//! read: one meeting (chosen parts: summary, notes, to-dos with their ids, transcript), one earlier chat (its latest
//! messages when long), one document (its pages, the first ones when long) or one entity (its open to-dos, what the user
//! approved about it, its relations, the meetings that discussed it), by the id `find` returned; read from the database
//! as it is now, and a meeting being recorded reads its transcript so far.

use crate::prompts::meetings::make_transcript_section;
use crate::prompts::tool_results::make_unreadable_document;
use futures::future::BoxFuture;
use roci_core::knowledge::{EntityId, get_entity};
use roci_core::meetings::MeetingId;
use roci_core::meetings::records::{MeetingDetail, SummaryRow, find_meeting};
use roci_core::meetings::todos::{TodoWithReminder, list_meeting_todos};
use roci_core::sessions::SessionId;
use roci_core::sessions::chats::get_chat;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    AgentTool, Args, ChatCitation, DocumentCitation, MAX_CHAT_MESSAGES_FOR_LLM, MAX_CITATION_EXCERPT_CHARS,
    MeetingCitation, ToolContext, ToolData, ToolResult, ToolResultMeta, core_error, fail, format_todo_line,
    format_tool_date, meeting_not_found, more_of, ok, read_document, take_chars,
};
use crate::Result;

pub const READ_TOOL: &str = "read";

const PARTS: [&str; 4] = ["summary", "notes", "todos", "transcript"];
const DEFAULT_PARTS: [&str; 3] = ["summary", "notes", "todos"];

/// Most of an entity's meetings listed to a model.
const MAX_ENTITY_MEETINGS: usize = 20;
/// Longest message text read back from a chat.
const MESSAGE_CHARS: usize = 800;

const DESCRIPTION: &str = "Read one meeting, chat, document or entity in full, by the id find returned. A meeting gives its summary, notes and to-dos (its transcript only when asked for); a document its pages (the first ones when long); an entity gives its open to-dos, what the user approved about it, its relations and the meetings that discussed it, the newest of each.";

pub struct ReadTool {
    data: ToolData,
}

impl ReadTool {
    pub fn new(data: ToolData) -> Self {
        Self { data }
    }
}

impl AgentTool for ReadTool {
    fn name(&self) -> &str {
        READ_TOOL
    }

    fn description(&self) -> String {
        DESCRIPTION.into()
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "meeting_id": { "type": "string", "minLength": 1, "description": "The meeting to read. Copy it exactly from find in meetings." },
                "chat_id": { "type": "string", "minLength": 1, "description": "The chat to read. Copy it exactly from find in chats." },
                "entity_id": { "type": "string", "minLength": 1, "description": "The person, organization or project to read. Copy it exactly from find in people_and_projects." },
                "document_id": { "type": "string", "minLength": 1, "description": "The document to read. Copy it exactly from find in documents or the attached file's note." },
                "parts": {
                    "type": "array",
                    "items": { "type": "string", "enum": PARTS },
                    "minItems": 1,
                    "default": DEFAULT_PARTS,
                    "description": "Meeting only: which parts to read. The transcript is long: ask for it only when the summary is not enough."
                }
            }
        })
    }

    fn execute<'a>(&'a self, args: Value, _context: &'a ToolContext) -> BoxFuture<'a, Result<ToolResult>> {
        Box::pin(async move {
            let mut args = Args::new(args);
            let meeting_id = args.read_id("meeting_id");
            let chat_id = args.read_id("chat_id");
            let entity_id = args.read_id("entity_id");
            let document_id = args.read_id("document_id");
            let parts = read_parts(&mut args);
            if let Some(bad) = args.finish_args(READ_TOOL) {
                return Ok(bad);
            }
            let given = [&meeting_id, &chat_id, &entity_id, &document_id]
                .iter()
                .filter(|id| id.is_some())
                .count();
            if given != 1 {
                return Ok(fail(
                    "Give one of meeting_id, chat_id, document_id or entity_id: the id find returned.",
                ));
            }
            if let Some(id) = meeting_id {
                return self.read_meeting(id, &parts).await;
            }
            if let Some(id) = chat_id {
                return self.read_chat(id).await;
            }
            if let Some(path) = document_id {
                return Ok(self.read_document_for(&path).await);
            }
            self.read_entity(entity_id.unwrap_or_default()).await
        })
    }
}

/// The meeting parts asked for (each once, in the order asked), else summary, notes and to-dos.
fn read_parts(args: &mut Args) -> Vec<&'static str> {
    let Some(value) = args.get_value("parts").cloned() else {
        return DEFAULT_PARTS.to_vec();
    };
    let Some(items) = value.as_array() else {
        args.add_problem("parts", "Invalid input: expected array");
        return Vec::new();
    };
    if items.is_empty() {
        args.add_problem("parts", "Too small: expected array to have >=1 items");
        return Vec::new();
    }
    let mut parts = Vec::new();
    for (i, item) in items.iter().enumerate() {
        match item.as_str().and_then(|s| PARTS.iter().find(|p| **p == s)) {
            Some(part) if !parts.contains(part) => parts.push(*part),
            Some(_) => {}
            None => args.add_problem(
                &format!("parts.{i}"),
                "Invalid option: expected one of \"summary\"|\"notes\"|\"todos\"|\"transcript\"",
            ),
        }
    }
    parts
}

/// A summary's lists as the stored JSON keeps them (camelCase, docs/adr/0015).
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct StoredSummary {
    key_discussion_points: Vec<String>,
    decisions_made: Vec<String>,
    action_items: Vec<StoredActionItem>,
    next_steps: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct StoredActionItem {
    text: String,
    owner: Option<String>,
    due_date: Option<String>,
}

fn bullets(heading: &str, lines: &[String]) -> String {
    let items: Vec<String> = lines.iter().map(|line| format!("- {line}")).collect();
    format!("{heading}:\n{}", items.join("\n"))
}

/// A meeting's summary as plain text for a model: overview, then each list that has entries.
fn format_summary(summary: &SummaryRow) -> String {
    let stored: StoredSummary = serde_json::from_str(&summary.data).unwrap_or_default();
    let mut parts = Vec::new();
    if !summary.overview.is_empty() {
        parts.push(summary.overview.clone());
    }
    if !stored.key_discussion_points.is_empty() {
        parts.push(bullets("Key Discussion Points", &stored.key_discussion_points));
    }
    if !stored.decisions_made.is_empty() {
        parts.push(bullets("Decisions Made", &stored.decisions_made));
    }
    if !stored.action_items.is_empty() {
        let items: Vec<String> = stored
            .action_items
            .iter()
            .map(|a| {
                let owner = a
                    .owner
                    .as_deref()
                    .filter(|o| !o.is_empty())
                    .map(|o| format!(" ({o})"))
                    .unwrap_or_default();
                let due = a
                    .due_date
                    .as_deref()
                    .filter(|d| !d.is_empty())
                    .map(|d| format!(" — due {d}"))
                    .unwrap_or_default();
                format!("{}{owner}{due}", a.text)
            })
            .collect();
        parts.push(bullets("Action Items", &items));
    }
    if !stored.next_steps.is_empty() {
        parts.push(bullets("Next Steps", &stored.next_steps));
    }
    parts.join("\n\n")
}

impl ReadTool {
    // ── Meeting ──

    async fn read_meeting(&self, id: String, parts: &[&str]) -> Result<ToolResult> {
        let meeting_id = MeetingId(id.clone());
        let found: Option<(MeetingDetail, Vec<TodoWithReminder>)> = self
            .data
            .store
            .read_blocking(move |conn| {
                let Some(detail) = find_meeting(conn, &meeting_id)? else {
                    return Ok(None);
                };
                let todos = list_meeting_todos(conn, &meeting_id)?;
                Ok(Some((detail, todos)))
            })
            .await
            .map_err(|e| core_error(READ_TOOL, e))?;
        let Some((detail, todos)) = found else {
            return Ok(meeting_not_found(&id));
        };
        let sections: Vec<String> = parts
            .iter()
            .filter_map(|part| self.format_section(part, &detail, &todos))
            .collect();
        let header = format!(
            "## Meeting: {}\n{} — ID: {}",
            detail.title,
            format_tool_date(detail.created_at),
            detail.id.as_str()
        );
        let body = if sections.is_empty() {
            format!("This meeting has no {} yet.", parts.join(" or "))
        } else {
            sections.join("\n\n")
        };
        // An explicit read: the meeting is a source of the answer.
        let citation = MeetingCitation {
            meeting_id: detail.id.0.clone(),
            meeting_title: detail.title.clone(),
            meeting_at: detail.created_at,
            excerpt: take_chars(&body, MAX_CITATION_EXCERPT_CHARS),
            score: 1.0,
        };
        Ok(ok(
            format!("{header}\n\n{body}"),
            ToolResultMeta {
                result_count: Some(1),
                citations: vec![citation],
                ..ToolResultMeta::default()
            },
        ))
    }

    fn format_section(&self, part: &str, detail: &MeetingDetail, todos: &[TodoWithReminder]) -> Option<String> {
        match part {
            "summary" => detail
                .summary
                .as_ref()
                .map(|s| format!("### Summary\n{}", format_summary(s))),
            "notes" => {
                (!detail.notes.text.trim().is_empty()).then(|| format!("### Notes\n{}", detail.notes.text.trim()))
            }
            "todos" => (!todos.is_empty()).then(|| {
                let lines: Vec<String> = todos.iter().map(format_todo_line).collect();
                format!("### To-dos\n{}", lines.join("\n"))
            }),
            _ => {
                let saved = detail
                    .transcript
                    .as_ref()
                    .map(|t| t.text.clone())
                    .filter(|t| !t.is_empty());
                let text = saved.or_else(|| {
                    self.data
                        .live
                        .as_ref()
                        .and_then(|live| live.running_transcript(detail.id.as_str()))
                })?;
                (!text.is_empty()).then(|| make_transcript_section(&text, detail.id.as_str()))
            }
        }
    }

    // ── Chat ──

    async fn read_chat(&self, id: String) -> Result<ToolResult> {
        let chat_id = SessionId(id.clone());
        let session = self
            .data
            .store
            .read_blocking(move |conn| Ok(get_chat(conn, &chat_id).ok()))
            .await;
        let Some(session) = session.map_err(|e| core_error(READ_TOOL, e))? else {
            return Ok(fail(format!(
                "No chat has the ID \"{id}\". Get chat IDs from find in chats."
            )));
        };
        // The most recent messages, to stay within the model's context.
        let total = session.messages.len();
        let shown = &session.messages[total.saturating_sub(MAX_CHAT_MESSAGES_FOR_LLM)..];
        let mut lines = vec![
            format!("Chat: \"{}\"", session.title),
            format!("Date: {}", format_tool_date(session.last_message_at)),
            format!("Messages: {total}"),
            if total > MAX_CHAT_MESSAGES_FOR_LLM {
                format!("(showing last {MAX_CHAT_MESSAGES_FOR_LLM} of {total} messages)\n")
            } else {
                String::new()
            },
            "--- Conversation ---".to_owned(),
        ];
        for message in shown {
            let full = &message.text;
            if full.trim().is_empty() {
                continue;
            }
            let said = if full.chars().count() > MESSAGE_CHARS {
                format!("{}...[truncated]", take_chars(full, MESSAGE_CHARS))
            } else {
                full.clone()
            };
            let who = if message.role == "user" { "User" } else { "Assistant" };
            lines.push(format!("{who}: {said}"));
            lines.push(String::new());
        }
        // An explicit read: the chat is a source of the answer, cited by its first words.
        let excerpt = shown
            .iter()
            .map(|m| m.text.trim())
            .find(|text| !text.is_empty())
            .map(|text| take_chars(text, MAX_CITATION_EXCERPT_CHARS))
            .unwrap_or_default();
        let citation = ChatCitation {
            chat_id: session.id.0.clone(),
            chat_title: session.title.clone(),
            excerpt,
            score: 1.0,
        };
        Ok(ok(
            lines.join("\n"),
            ToolResultMeta {
                result_count: Some(1),
                chat_citations: vec![citation],
                ..ToolResultMeta::default()
            },
        ))
    }

    // ── Document ──

    async fn read_document_for(&self, path: &str) -> ToolResult {
        let Some(document) = read_document(&self.data.indexer, path).await else {
            return fail(format!(
                "No document can be read at \"{path}\". Get document IDs from find in documents."
            ));
        };
        let pages = if document.page_count > 1 {
            format!(" — {} pages", document.page_count)
        } else {
            String::new()
        };
        let header = format!("## Document: {}{pages} — ID: {path}", document.name);
        let body = if document.text.is_empty() {
            &make_unreadable_document(&self.data.app_name)
        } else {
            &document.text
        };
        // An explicit read: the document is a source of the answer.
        let citation = DocumentCitation {
            path: path.to_owned(),
            name: document.name.clone(),
            page: None,
            excerpt: take_chars(&document.text, MAX_CITATION_EXCERPT_CHARS),
            score: 1.0,
        };
        let more = if document.cut {
            format!("\n\n{}", more_of(path))
        } else {
            String::new()
        };
        ok(
            format!("{header}\n\n{body}{more}"),
            ToolResultMeta {
                result_count: Some(1),
                document_citations: vec![citation],
                ..ToolResultMeta::default()
            },
        )
    }

    // ── Entity ──

    async fn read_entity(&self, id: String) -> Result<ToolResult> {
        let entity_id = EntityId(id.clone());
        let detail = self
            .data
            .store
            .read_blocking(move |conn| get_entity(conn, &entity_id))
            .await
            .map_err(|e| core_error(READ_TOOL, e))?;
        let Some(detail) = detail else {
            return Ok(fail(format!(
                "Nothing known has the ID \"{id}\". Get IDs from find in people_and_projects."
            )));
        };
        let entity = &detail.entity;
        let mut sections = vec![format!(
            "## {} ({}) — discussed in {} meeting(s) — ID: {}",
            entity.name,
            entity.entity_type,
            entity.meetings,
            entity.id.as_str()
        )];
        if !detail.other_names.is_empty() {
            sections.push(format!("Also called: {}", detail.other_names.join(", ")));
        }
        if !detail.open_todos.is_empty() {
            let todos: Vec<String> = detail.open_todos.iter().map(format_todo_line).collect();
            sections.push(format!(
                "### Open to-dos ({})\n{}",
                detail.open_todo_count,
                todos.join("\n")
            ));
        }
        if !detail.facts.is_empty() {
            let facts: Vec<String> = detail.facts.iter().map(|f| format!("- {f}")).collect();
            sections.push(format!(
                "### What the user approved about it ({})\n{}",
                detail.fact_count,
                facts.join("\n")
            ));
        }
        if !detail.relations.is_empty() {
            let relations: Vec<String> = detail
                .relations
                .iter()
                .map(|r| {
                    let said = if r.outgoing {
                        format!("{} {} {}", entity.name, r.relation, r.other)
                    } else {
                        format!("{} {} {}", r.other, r.relation, entity.name)
                    };
                    format!("- {said} (from \"{}\")", r.meeting.title)
                })
                .collect();
            sections.push(format!(
                "### Relations ({})\n{}",
                detail.relation_count,
                relations.join("\n")
            ));
        }
        if !detail.meetings.is_empty() {
            let meetings: Vec<String> = detail
                .meetings
                .iter()
                .take(MAX_ENTITY_MEETINGS)
                .map(|m| {
                    format!(
                        "- \"{}\" — {} — ID: {}",
                        m.title,
                        format_tool_date(m.created_at),
                        m.id.as_str()
                    )
                })
                .collect();
            sections.push(format!(
                "### Meetings ({}), newest first\n{}",
                entity.meetings,
                meetings.join("\n")
            ));
        }
        Ok(ok(
            sections.join("\n\n"),
            ToolResultMeta {
                result_count: Some(1),
                entity_citations: vec![detail.entity],
                ..ToolResultMeta::default()
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::testing::{chat_context, insert_meeting, open_test_data};
    use crate::tools::{LiveTranscript, run_tool, start_of_day_ms};
    use std::sync::Arc;

    async fn read(tool: &ReadTool, args: Value) -> ToolResult {
        run_tool(tool, args, &chat_context().0, "call").await
    }

    struct Live;

    impl LiveTranscript for Live {
        fn running_transcript(&self, meeting_id: &str) -> Option<String> {
            (meeting_id == "m1").then(|| "Them: we ship Friday".to_owned())
        }
    }

    #[tokio::test]
    async fn reads_a_meeting_and_cites_it() {
        let data = open_test_data();
        let day = start_of_day_ms("2026-11-18", 0).unwrap();
        insert_meeting(&data.store, "m1", "Standup", day);
        let tool = ReadTool::new(data);
        let out = read(&tool, json!({"meeting_id": "m1"})).await;
        assert_eq!(
            out.content,
            "## Meeting: Standup\nWed, Nov 18, 2026 — ID: m1\n\nThis meeting has no summary or notes or todos yet."
        );
        assert_eq!(out.meta.citations[0].meeting_id, "m1");
        assert_eq!(out.meta.citations[0].score, 1.0);
    }

    #[tokio::test]
    async fn a_meeting_being_recorded_reads_its_transcript_so_far() {
        let mut data = open_test_data();
        insert_meeting(&data.store, "m1", "Live", 0);
        data.live = Some(Arc::new(Live));
        let tool = ReadTool::new(data);
        let out = read(&tool, json!({"meeting_id": "m1", "parts": ["transcript"]})).await;
        assert!(
            out.content.ends_with("### Transcript\nThem: we ship Friday"),
            "{}",
            out.content
        );
    }

    #[tokio::test]
    async fn needs_exactly_one_id() {
        let tool = ReadTool::new(open_test_data());
        let out = read(&tool, json!({})).await;
        assert!(out.is_error);
        assert_eq!(
            out.content,
            "Give one of meeting_id, chat_id, document_id or entity_id: the id find returned."
        );
        let out = read(&tool, json!({"meeting_id": "a", "chat_id": "b"})).await;
        assert!(out.is_error);
    }

    #[tokio::test]
    async fn says_what_is_missing() {
        let tool = ReadTool::new(open_test_data());
        assert_eq!(
            read(&tool, json!({"meeting_id": "nope"})).await.content,
            "No meeting has the ID \"nope\". Get meeting IDs from find in meetings."
        );
        assert_eq!(
            read(&tool, json!({"chat_id": "nope"})).await.content,
            "No chat has the ID \"nope\". Get chat IDs from find in chats."
        );
        assert_eq!(
            read(&tool, json!({"entity_id": "nope"})).await.content,
            "Nothing known has the ID \"nope\". Get IDs from find in people_and_projects."
        );
        assert_eq!(
            read(&tool, json!({"document_id": "assets/x.pdf"})).await.content,
            "No document can be read at \"assets/x.pdf\". Get document IDs from find in documents."
        );
    }

    #[test]
    fn a_summary_reads_as_plain_text() {
        let summary = SummaryRow {
            overview: "We planned Q3.".into(),
            data: r#"{"keyDiscussionPoints":["Budget"],"decisionsMade":[],"actionItems":[{"text":"Send deck","owner":"Sam","dueDate":"2026-11-20"}],"nextSteps":[]}"#.into(),
            created_at: 0,
            updated_at: 0,
        };
        assert_eq!(
            format_summary(&summary),
            "We planned Q3.\n\nKey Discussion Points:\n- Budget\n\nAction Items:\n- Send deck (Sam) — due 2026-11-20"
        );
    }
}
