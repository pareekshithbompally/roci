//! What is attached to a chat question: meetings with only the fields asked for, and people and projects, by id.

use roci_core::knowledge::{EntityId, get_entity};
use roci_core::meetings::MeetingId;
use roci_core::meetings::records::get_meeting;
use roci_core::store::Store;
use serde::{Deserialize, Serialize};

use crate::Result;
use crate::structured::{MeetingSummary, excerpt_transcript, parse_meeting_summary};
use crate::tools::MAX_TRANSCRIPT_FOR_LLM;
use crate::tools::read::format_entity;

/// A meeting's transcript as the model reads it: whole, or its opening and end with how to reach the middle.
pub fn make_transcript_section(transcript: &str, meeting_id: &str) -> String {
    let shown = excerpt_transcript(transcript, Some(MAX_TRANSCRIPT_FOR_LLM));
    if shown.len() == transcript.len() {
        return format!("### Transcript\n{shown}");
    }
    format!(
        "### Transcript (long: its opening and end; the middle is left out where it shows […]. To find something in \
         the middle, call find in meetings with meeting_id \"{meeting_id}\" and a query)\n{shown}"
    )
}

/// The newest part of a running meeting's transcript a chat reads, in characters.
pub const CHAT_TAIL_CHARS: usize = 2_000;

/// One note of a meeting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct NoteReference {
    pub id: String,
    pub text: String,
    pub created_at: i64,
}

/// One to-do of a meeting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct TodoReference {
    pub id: String,
    pub text: String,
    pub due_date: Option<String>,
    pub completed: bool,
}

/// A meeting with the context a chat asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MeetingReference {
    pub id: String,
    pub title: String,
    pub created_at: i64,
    pub summary: Option<String>,
    pub notes: Option<Vec<NoteReference>>,
    pub todos: Option<Vec<TodoReference>>,
    pub categories: Vec<String>,
    pub transcript: Option<String>,
    /// A meeting being recorded now: the newest part of its transcript so far.
    pub live_transcript: Option<String>,
}

/// What a reference carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeetingField {
    Summary,
    ActionItems,
    Notes,
    Transcript,
}

fn make_bullets(heading: &str, lines: &[String]) -> String {
    let lines: Vec<String> = lines.iter().map(|line| format!("- {line}")).collect();
    format!("{heading}:\n{}", lines.join("\n"))
}

/// A meeting's summary as plain text for a model: overview, then each list that has entries.
pub fn make_summary_text(summary: &MeetingSummary) -> String {
    let mut parts = Vec::new();
    if !summary.overview.is_empty() {
        parts.push(summary.overview.clone());
    }
    if !summary.key_discussion_points.is_empty() {
        parts.push(make_bullets("Key Discussion Points", &summary.key_discussion_points));
    }
    if !summary.decisions_made.is_empty() {
        parts.push(make_bullets("Decisions Made", &summary.decisions_made));
    }
    if !summary.action_items.is_empty() {
        let items: Vec<String> = summary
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
        parts.push(make_bullets("Action Items", &items));
    }
    if !summary.next_steps.is_empty() {
        parts.push(make_bullets("Next Steps", &summary.next_steps));
    }
    parts.join("\n\n")
}

/// The meetings by id with only the requested fields, to keep the chat's context small; one that's gone is left out.
pub async fn load_meeting_references(
    store: &Store,
    ids: Vec<MeetingId>,
    fields: Vec<MeetingField>,
) -> Result<Vec<MeetingReference>> {
    let references = store
        .read_blocking(move |conn| {
            let mut references = Vec::new();
            for id in &ids {
                let detail = match get_meeting(conn, id) {
                    Ok(detail) => detail,
                    Err(roci_core::Error::NotFound(_)) => continue,
                    Err(error) => return Err(error),
                };
                let want = |field| fields.contains(&field);
                let summary = detail
                    .summary
                    .as_ref()
                    .filter(|_| want(MeetingField::Summary))
                    .map(|row| {
                        let mut data: serde_json::Value = serde_json::from_str(&row.data).unwrap_or_default();
                        if !data.is_object() {
                            data = serde_json::json!({});
                        }
                        data["overview"] = serde_json::json!(row.overview);
                        make_summary_text(&parse_meeting_summary(&data))
                    });
                let transcript = detail
                    .transcript
                    .as_ref()
                    .filter(|t| want(MeetingField::Transcript) && !t.text.is_empty())
                    .map(|t| t.text.clone());
                let notes = (want(MeetingField::Notes) && !detail.notes.text.trim().is_empty()).then(|| {
                    vec![NoteReference {
                        id: detail.id.to_string(),
                        text: detail.notes.text.clone(),
                        created_at: detail.notes.created_at.unwrap_or(detail.created_at),
                    }]
                });
                let meeting_todos = if want(MeetingField::ActionItems) {
                    roci_core::meetings::todos::list_meeting_todos(conn, id)?
                } else {
                    Vec::new()
                };
                let todos = (!meeting_todos.is_empty()).then(|| {
                    meeting_todos
                        .iter()
                        .map(|t| TodoReference {
                            id: t.id.to_string(),
                            text: t.text.clone(),
                            due_date: t.due_date.clone(),
                            completed: t.completed,
                        })
                        .collect()
                });
                references.push(MeetingReference {
                    id: detail.id.to_string(),
                    title: detail.title.clone(),
                    created_at: detail.created_at,
                    summary,
                    notes,
                    todos,
                    categories: detail.categories.clone(),
                    transcript,
                    live_transcript: None,
                });
            }
            Ok(references)
        })
        .await?;
    Ok(references)
}

/// The references as the model reads them, one section per meeting.
pub fn format_meeting_references(references: &[MeetingReference]) -> String {
    references
        .iter()
        .map(|reference| {
            let mut parts = vec![format!("## Meeting: {}", reference.title)];
            if let Some(summary) = reference.summary.as_deref().filter(|s| !s.is_empty()) {
                parts.push(format!("### Summary\n{summary}"));
            }
            if let Some(notes) = reference.notes.as_ref().filter(|n| !n.is_empty()) {
                let lines: Vec<String> = notes.iter().map(|n| format!("- {}", n.text)).collect();
                parts.push(format!("### Notes\n{}", lines.join("\n")));
            }
            if let Some(todos) = reference.todos.as_ref().filter(|t| !t.is_empty()) {
                let lines: Vec<String> = todos
                    .iter()
                    .map(|t| {
                        let status = if t.completed { "✓" } else { "○" };
                        let due = t.due_date.as_deref().filter(|d| !d.is_empty()).map(|d| format!(" (Due: {d})")).unwrap_or_default();
                        format!("- {status} {}{due}", t.text)
                    })
                    .collect();
                parts.push(format!("### Action Items\n{}", lines.join("\n")));
            }
            if let Some(transcript) = reference.transcript.as_deref().filter(|t| !t.is_empty()) {
                parts.push(make_transcript_section(transcript, &reference.id));
            }
            if let Some(live) = reference.live_transcript.as_deref().filter(|t| !t.is_empty()) {
                parts.push(format!(
                    "### Live transcript (recording now, meeting ID {}; its newest part. For earlier parts, find in meetings with this meeting_id and a query, or read its transcript)\n{live}",
                    reference.id
                ));
            }
            parts.join("\n\n")
        })
        .collect::<Vec<_>>()
        .join("\n\n---\n\n")
}

/// The question's attached meetings as prompt text, and which they were.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MentionedMeetings {
    pub text: String,
    pub meeting_ids: Vec<String>,
}

/// The attached meetings' summary, notes and to-dos; a failure is logged and gives no text.
pub async fn load_mentioned_meetings(
    store: &Store,
    ids: Vec<MeetingId>,
    live_tail: impl Fn(&str, usize) -> Option<String>,
) -> MentionedMeetings {
    if ids.is_empty() {
        return MentionedMeetings::default();
    }
    let fields = vec![MeetingField::Summary, MeetingField::Notes, MeetingField::ActionItems];
    let references = match load_meeting_references(store, ids, fields).await {
        Ok(references) => references,
        Err(error) => {
            tracing::error!("mentioned meetings failed (fail-open): {error}");
            return MentionedMeetings::default();
        }
    };
    let references: Vec<MeetingReference> = references
        .into_iter()
        .map(|reference| MeetingReference {
            live_transcript: live_tail(&reference.id, CHAT_TAIL_CHARS),
            ..reference
        })
        .collect();
    let text = format_meeting_references(&references);
    if text.is_empty() {
        return MentionedMeetings::default();
    }
    MentionedMeetings {
        text,
        meeting_ids: references.into_iter().map(|r| r.id).collect(),
    }
}

/// The attached people, organizations and projects, as `read` gives them; one gone or unreadable is left out.
pub async fn load_mentioned_entities(store: &Store, ids: Vec<EntityId>) -> String {
    if ids.is_empty() {
        return String::new();
    }
    let read = store
        .read_blocking(move |conn| ids.iter().map(|id| get_entity(conn, id)).collect::<Result<Vec<_>, _>>())
        .await;
    match read {
        Ok(found) => {
            let entities: Vec<String> = found.iter().flatten().map(format_entity).collect();
            entities.join("\n\n---\n\n")
        }
        Err(error) => {
            tracing::error!("mentioned entities failed (fail-open): {error}");
            String::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::structured::SummaryActionItem;

    #[test]
    fn a_cut_transcript_says_how_to_reach_its_middle() {
        assert_eq!(make_transcript_section("short", "m1"), "### Transcript\nshort");
        let line = "[00:01] You: a routine line of the meeting.\n";
        let long = line.repeat(usize::try_from(MAX_TRANSCRIPT_FOR_LLM).unwrap() / line.len() + 10);
        let section = make_transcript_section(&long, "m1");
        assert!(section.contains("[…]"));
        assert!(section.contains("find in meetings with meeting_id \"m1\" and a query"));
        assert!(section.len() < long.len());
    }

    #[test]
    fn a_summary_reads_as_overview_then_its_lists() {
        let summary = MeetingSummary {
            overview: "We met.".into(),
            key_discussion_points: vec!["Budget".into()],
            action_items: vec![SummaryActionItem {
                text: "Send it".into(),
                owner: Some("Ana".into()),
                due_date: Some("2026-12-01".into()),
            }],
            ..Default::default()
        };
        assert_eq!(
            make_summary_text(&summary),
            "We met.\n\nKey Discussion Points:\n- Budget\n\nAction Items:\n- Send it (Ana) — due 2026-12-01"
        );
    }

    #[test]
    fn references_read_as_one_section_per_meeting() {
        let references = vec![
            MeetingReference {
                id: "m1".into(),
                title: "Sync".into(),
                summary: Some("We met.".into()),
                notes: Some(vec![NoteReference {
                    id: "n".into(),
                    text: "Ask about Q3".into(),
                    created_at: 0,
                }]),
                todos: Some(vec![
                    TodoReference {
                        id: "t".into(),
                        text: "Send".into(),
                        due_date: Some("Fri".into()),
                        completed: true,
                    },
                    TodoReference {
                        id: "u".into(),
                        text: "Call".into(),
                        due_date: None,
                        completed: false,
                    },
                ]),
                ..Default::default()
            },
            MeetingReference {
                id: "m2".into(),
                title: "Live".into(),
                live_transcript: Some("[00:01] You: hi".into()),
                ..Default::default()
            },
        ];
        assert_eq!(
            format_meeting_references(&references),
            "## Meeting: Sync\n\n### Summary\nWe met.\n\n### Notes\n- Ask about Q3\n\n### Action Items\n- ✓ Send (Due: Fri)\n- ○ Call\n\n---\n\n## Meeting: Live\n\n### Live transcript (recording now, meeting ID m2; its newest part. For earlier parts, find in meetings with this meeting_id and a query, or read its transcript)\n[00:01] You: hi"
        );
    }
}
