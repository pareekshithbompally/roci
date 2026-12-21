//! What is attached to a chat question: meetings as roci_knowledge's read gives them, and people and projects, by id.

use roci_core::knowledge::{EntityId, get_entity};
use roci_core::meetings::MeetingId;
use roci_core::meetings::records::{MeetingDetail, find_meeting};
use roci_core::meetings::todos::{TodoWithReminder, list_meeting_todos};
use roci_core::store::Store;
use serde::{Deserialize, Serialize};

use crate::Result;
use crate::structured::excerpt_transcript;
use crate::tools::MAX_TRANSCRIPT_FOR_LLM;
use crate::tools::knowledge::read::{DEFAULT_PARTS, format_entity, format_meeting_header, format_meeting_part};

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

/// The question's attached meetings as prompt text, and which they were.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MentionedMeetings {
    pub text: String,
    pub meeting_ids: Vec<String>,
}

/// The attached meetings as roci_knowledge's read gives them, a live one with its newest words; a failure is logged and gives no text.
pub async fn load_mentioned_meetings(
    store: &Store,
    ids: Vec<MeetingId>,
    live_tail: impl Fn(&str, usize) -> Option<String>,
) -> MentionedMeetings {
    if ids.is_empty() {
        return MentionedMeetings::default();
    }
    let read = store
        .read_blocking(move |conn| {
            let mut found = Vec::new();
            for id in &ids {
                if let Some(detail) = find_meeting(conn, id)? {
                    let todos = list_meeting_todos(conn, id)?;
                    found.push((detail, todos));
                }
            }
            Ok(found)
        })
        .await;
    let found = match read {
        Ok(found) => found,
        Err(error) => {
            tracing::error!("mentioned meetings failed (fail-open): {error}");
            return MentionedMeetings::default();
        }
    };
    let sections: Vec<String> = found
        .iter()
        .map(|(detail, todos)| format_mentioned_meeting(detail, todos, live_tail(detail.id.as_str(), CHAT_TAIL_CHARS)))
        .collect();
    MentionedMeetings {
        text: sections.join("\n\n---\n\n"),
        meeting_ids: found.into_iter().map(|(detail, _)| detail.id.0).collect(),
    }
}

/// One attached meeting: its heading, its saved parts that have content, then the newest of its live transcript.
fn format_mentioned_meeting(detail: &MeetingDetail, todos: &[TodoWithReminder], live: Option<String>) -> String {
    let parts = DEFAULT_PARTS
        .iter()
        .filter_map(|part| format_meeting_part(part, detail, todos));
    let live = live.filter(|text| !text.is_empty()).map(|text| {
        format!(
            "### Live transcript (recording now, meeting ID {}; its newest part. For earlier parts, roci_knowledge find in meetings with this meeting_id and a query, or read its transcript)\n{text}",
            detail.id.as_str()
        )
    });
    std::iter::once(format_meeting_header(detail))
        .chain(parts)
        .chain(live)
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// The attached people, organizations and projects, as roci_knowledge's read gives them; one gone or unreadable is left out.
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

    #[tokio::test]
    async fn an_attached_meeting_reads_as_read_gives_it_with_its_live_words() {
        let data = open_test_data();
        insert_meeting(&data.store, "m1", "Live", 0);
        let mentioned = load_mentioned_meetings(&data.store, vec!["m1".into(), "gone".into()], |_, _| {
            Some("[00:01] You: hi".into())
        })
        .await;
        assert_eq!(mentioned.meeting_ids, ["m1"]);
        assert!(mentioned.text.starts_with("## Meeting: Live\n"), "{}", mentioned.text);
        assert!(mentioned.text.ends_with("\n[00:01] You: hi"), "{}", mentioned.text);
    }
}
