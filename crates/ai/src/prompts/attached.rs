//! What a question names or has attached, as its model reads it: things to read, and things to use.

use roci_core::knowledge::{EntityBrief, EntityId, get_entity};
use roci_core::meetings::MeetingId;
use roci_core::meetings::records::{MeetingDetail, find_meeting};
use roci_core::meetings::todos::{TodoWithReminder, list_meeting_todos};
use roci_core::search::get_knowledge_file;
use roci_core::sessions::SessionId;
use roci_core::sessions::chats::get_chat;
use roci_core::skills::{SkillId, get_skill};
use roci_core::store::Store;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Result;
use crate::prompts::make_attached_context_text;
use crate::structured::excerpt_transcript;
use crate::tools::MAX_TRANSCRIPT_FOR_LLM;
use crate::tools::knowledge::read::{
    DEFAULT_PARTS, describe_brief, format_chat, format_entity, format_meeting_header, format_meeting_part,
};

/// What a reference points to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceKind {
    Skill,
    /// One of the app's own tools, by its name.
    Tool,
    /// A connected MCP server, by its name.
    App,
    Meeting,
    /// A person, organization or project.
    Entity,
    /// A document in the app.
    File,
    Chat,
}

/// Something a question names with "@": what it is, which one, and its name when it was picked.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Reference {
    pub kind: ReferenceKind,
    /// Its id; a tool's or app's name, a file's app path.
    pub id: String,
    pub label: String,
}

/// A question's part that keeps its references, and what they said when it was sent.
pub const REFERENCES_PART: &str = "data-references";

/// Most tools of a connected app that load at once when it is named; a bigger app's are found with `tool_search`.
pub const MAX_APP_TOOLS: usize = 20;

/// The references `part` keeps; none for any other part.
pub fn read_references(part: &Value) -> Vec<Reference> {
    if part.get("type").and_then(Value::as_str) != Some(REFERENCES_PART) {
        return Vec::new();
    }
    let kept = part
        .pointer("/data/references")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    kept.filter_map(|one| Reference::deserialize(one.get("reference")?).ok())
        .collect()
}

/// Between two things a question names.
const SEPARATOR: &str = "\n\n---\n\n";

/// What `references` say to the model: what to read, then what to use. One that is gone, or a tool or app that isn't `is_usable`, is said to be; empty for none.
pub async fn load_references(
    store: &Store,
    references: &[Reference],
    is_usable: impl Fn(&Reference) -> bool,
    live_tail: impl Fn(&str, usize) -> Option<String>,
) -> Result<String> {
    let (mut to_read, mut to_use) = (Vec::new(), Vec::new());
    for reference in references {
        let text = read_reference(store, reference, &is_usable, &live_tail).await?;
        let text = text.unwrap_or_else(|| make_gone_text(reference));
        if is_for_use(reference.kind) {
            to_use.push(text);
        } else if !text.is_empty() {
            to_read.push(text);
        }
    }
    let blocks = [
        (!to_read.is_empty()).then(|| make_attached_context_text(&to_read.join(SEPARATOR))),
        (!to_use.is_empty()).then(|| format!("## What the user asks you to use\n\n{}", to_use.join(SEPARATOR))),
    ];
    Ok(blocks.into_iter().flatten().collect::<Vec<_>>().join("\n\n"))
}

/// Those in People a question's words name, a line each; empty for none.
pub fn make_named_people_text(people: &[EntityBrief]) -> String {
    if people.is_empty() {
        return String::new();
    }
    let lines: Vec<String> = people
        .iter()
        .map(|one| format!("- {} — ID: {}", describe_brief(one), one.id.as_str()))
        .collect();
    format!(
        "## In the user's People, by a name in this message\n\nThe message may mean them. roci_knowledge read with the ID as entity_id says more.\n\n{}",
        lines.join("\n")
    )
}

fn is_for_use(kind: ReferenceKind) -> bool {
    matches!(kind, ReferenceKind::Skill | ReferenceKind::Tool | ReferenceKind::App)
}

/// One reference as the model reads it; None when it is gone, empty for a file, which goes as a file.
async fn read_reference(
    store: &Store,
    reference: &Reference,
    is_usable: impl Fn(&Reference) -> bool,
    live_tail: impl Fn(&str, usize) -> Option<String>,
) -> Result<Option<String>> {
    let id = reference.id.clone();
    let label = &reference.label;
    Ok(match reference.kind {
        ReferenceKind::Skill => {
            let read = store.read_blocking(move |conn| get_skill(conn, &SkillId(id))).await;
            keep_found(read)?.map(|skill| format!("Follow the skill \"{}\":\n\n{}", skill.name, skill.body))
        }
        ReferenceKind::Tool => is_usable(reference).then(|| format!("Use {label} (the tool {id}).")),
        ReferenceKind::App => is_usable(reference).then(|| format!("Use the tools of the connected app {label}.")),
        ReferenceKind::Meeting => read_meeting(store, MeetingId(id), live_tail).await?,
        ReferenceKind::Entity => {
            let read = store.read_blocking(move |conn| get_entity(conn, &EntityId(id))).await?;
            read.as_ref().map(format_entity)
        }
        ReferenceKind::File => {
            let is_there = store
                .read_blocking(move |conn| Ok(get_knowledge_file(conn, &id)?.is_some()))
                .await?;
            is_there.then(String::new)
        }
        ReferenceKind::Chat => {
            let read = store.read_blocking(move |conn| get_chat(conn, &SessionId(id))).await;
            keep_found(read)?.as_ref().map(format_chat)
        }
    })
}

async fn read_meeting(
    store: &Store,
    id: MeetingId,
    live_tail: impl Fn(&str, usize) -> Option<String>,
) -> Result<Option<String>> {
    let live = live_tail(id.as_str(), CHAT_TAIL_CHARS);
    let read = store
        .read_blocking(move |conn| {
            let Some(detail) = find_meeting(conn, &id)? else {
                return Ok(None);
            };
            Ok(Some((detail, list_meeting_todos(conn, &id)?)))
        })
        .await?;
    Ok(read.map(|(detail, todos)| format_attached_meeting(&detail, &todos, live)))
}

/// What was read, or None when it is gone; any other failure stays one.
fn keep_found<T>(read: roci_core::Result<T>) -> roci_core::Result<Option<T>> {
    match read {
        Ok(found) => Ok(Some(found)),
        Err(roci_core::Error::NotFound(_)) => Ok(None),
        Err(error) => Err(error),
    }
}

fn make_gone_text(reference: &Reference) -> String {
    let what = match reference.kind {
        ReferenceKind::Skill => "skill",
        ReferenceKind::Tool => "tool",
        ReferenceKind::App => "connected app",
        ReferenceKind::Meeting => "meeting",
        ReferenceKind::Entity => "person or project",
        ReferenceKind::File => "file",
        ReferenceKind::Chat => "chat",
    };
    let gone = match reference.kind {
        ReferenceKind::Tool | ReferenceKind::App => "can't be used right now",
        _ => "was deleted",
    };
    format!(
        "The {what} \"{}\" {gone}. Say so if the answer needs it.",
        reference.label
    )
}

/// A meeting's transcript as the model reads it: whole, or its opening and end with how to reach the middle.
pub fn make_transcript_section(transcript: &str, meeting_id: &str) -> String {
    let shown = excerpt_transcript(transcript, Some(MAX_TRANSCRIPT_FOR_LLM));
    if shown.len() == transcript.len() {
        return format!("### Transcript\n{shown}");
    }
    format!(
        "### Transcript (long: its opening and end; the middle is left out where it shows […]. To find something in \
         the middle, call roci_knowledge find in meetings with meeting_id \"{meeting_id}\" and a query)\n{shown}"
    )
}

/// The newest part of a running meeting's transcript a chat reads, in characters.
pub const CHAT_TAIL_CHARS: usize = 2_000;

/// Said in place of a saved transcript; how to read it is the system prompt's to say, as a reply may lack the tool.
const TRANSCRIPT_LEFT_OUT: &str = "### Transcript\nSaved, but not included here.";

/// One attached meeting: its heading, its saved parts that have content, then the newest of its live transcript, or that a saved one is left out.
fn format_attached_meeting(detail: &MeetingDetail, todos: &[TodoWithReminder], live: Option<String>) -> String {
    let parts = DEFAULT_PARTS
        .iter()
        .filter_map(|part| format_meeting_part(part, detail, todos));
    let live = live.filter(|text| !text.is_empty()).map(|text| {
        format!(
            "### Live transcript (recording now, meeting ID {}; its newest part. For earlier parts, roci_knowledge find in meetings with this meeting_id and a query, or read its transcript)\n{text}",
            detail.id.as_str()
        )
    });
    let has_saved = detail.transcript.as_ref().is_some_and(|saved| !saved.text.is_empty());
    let transcript = live.or_else(|| has_saved.then(|| TRANSCRIPT_LEFT_OUT.to_owned()));
    std::iter::once(format_meeting_header(detail))
        .chain(parts)
        .chain(transcript)
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::testing::{insert_meeting, open_test_data};

    #[test]
    fn a_cut_transcript_says_how_to_reach_its_middle() {
        assert_eq!(make_transcript_section("short", "m1"), "### Transcript\nshort");
        let line = "[00:01] You: a routine line of the meeting.\n";
        let long = line.repeat(usize::try_from(MAX_TRANSCRIPT_FOR_LLM).unwrap() / line.len() + 10);
        let section = make_transcript_section(&long, "m1");
        assert!(section.contains("[…]"));
        assert!(section.contains("roci_knowledge find in meetings with meeting_id \"m1\" and a query"));
        assert!(section.len() < long.len());
    }

    fn refer(kind: ReferenceKind, id: &str, label: &str) -> Reference {
        Reference {
            kind,
            id: id.into(),
            label: label.into(),
        }
    }

    #[tokio::test]
    async fn an_attached_meeting_reads_with_its_live_words_and_a_deleted_one_is_said() {
        let data = open_test_data();
        insert_meeting(&data.store, "m1", "Live", 0);
        insert_meeting(&data.store, "m2", "Saved", 0);
        let transcript =
            "INSERT INTO transcripts (meeting_id, text, created_at) VALUES ('m2', 'We ship on Friday.', 0)";
        data.store.write_now(|conn| Ok(conn.execute(transcript, [])?)).unwrap();
        let references = vec![
            refer(ReferenceKind::Meeting, "m1", "Live"),
            refer(ReferenceKind::Meeting, "m2", "Saved"),
            refer(ReferenceKind::Meeting, "gone", "Atlas kickoff"),
            refer(ReferenceKind::Skill, "gone", "Weekly Review"),
            refer(ReferenceKind::Tool, "roci_todos", "To-dos"),
            refer(ReferenceKind::App, "Linear", "Linear"),
        ];
        let is_usable = |one: &Reference| one.kind == ReferenceKind::Tool;
        let live = |id: &str, _| (id == "m1").then(|| "[00:01] You: hi".into());
        let text = load_references(&data.store, &references, is_usable, live)
            .await
            .unwrap();
        let (read, used) = text.split_once("## What the user asks you to use").unwrap();
        assert!(read.contains("## Meeting: Live\n"), "{text}");
        assert!(read.contains("\n[00:01] You: hi"), "{text}");
        assert_eq!(read.matches(TRANSCRIPT_LEFT_OUT).count(), 1, "{text}");
        assert!(!read.contains("We ship on Friday."), "{text}");
        assert!(read.contains("The meeting \"Atlas kickoff\" was deleted."), "{text}");
        assert!(used.contains("The skill \"Weekly Review\" was deleted."), "{text}");
        assert!(used.contains("Use To-dos (the tool roci_todos)."), "{text}");
        assert!(
            used.contains("The connected app \"Linear\" can't be used right now."),
            "{text}"
        );
    }
}
