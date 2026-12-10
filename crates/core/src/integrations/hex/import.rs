//! One-way import of Hex's meetings as `hex-<id>` meetings: never writes to Hex, never deletes the app's copy. A
//! meeting is imported once it has finished, with its transcript; Hex's own notes, when it wrote them, become the
//! summary on a catch-up (a backlog isn't re-summarized), otherwise the meeting goes to the summary pipeline.

use super::meetings::{HexEntry, HexMeeting, HexMeetingDetail};
use crate::Result;
use crate::meetings::records::MeetingCreateInput;
use crate::meetings::transcripts::{SummarySaveInput, SummarySections};
use crate::meetings::{self, MeetingId};
use crate::recording::MeetingSource;
use crate::store::Store;
use crate::transcription::echo::label_source;
use crate::transcription::format::make_stored_transcript;
use crate::transcription::types::{TranscriptResult, TranscriptSegment};

/// A Hex meeting's id in the app: `hex-<id>`.
const ID_PREFIX: &str = "hex-";
/// A Hex meeting's `input_source` in the app, as the old app named it (docs/adr/0015).
pub const HEX_INPUT_SOURCE: &str = "hex";
/// The status a meeting that arrives with its transcript starts at.
const TRANSCRIBED: &str = "transcribed";
/// Hex's name for the user's side of the transcript (the other is `system`).
const MICROPHONE: &str = "microphone";

/// The app's id for Hex meeting `hex_id`.
pub fn make_hex_meeting_id(hex_id: &str) -> MeetingId {
    MeetingId(format!("{ID_PREFIX}{hex_id}"))
}

/// A meeting with something to read: finished (one in progress arrives later).
pub fn is_importable(meeting: &HexMeeting) -> bool {
    !meeting.in_progress
}

/// The meeting a finished Hex meeting becomes, with its transcript; None while it is in progress or has no lines.
pub fn make_hex_import(detail: &HexMeetingDetail) -> Result<Option<MeetingCreateInput>> {
    if !is_importable(&detail.meeting) || detail.entries.is_empty() {
        return Ok(None);
    }
    let segments: Vec<TranscriptSegment> = detail.entries.iter().map(make_segment).collect();
    let result = TranscriptResult {
        text: String::new(),
        segments,
        words: Vec::new(),
    };
    Ok(Some(MeetingCreateInput {
        id: make_hex_meeting_id(&detail.meeting.id),
        title: read_title(detail).to_string(),
        // It arrives with its transcript (`create_meeting` saves both in one write).
        status: TRANSCRIBED.into(),
        input_source: Some(HEX_INPUT_SOURCE.into()),
        recording_filename: None,
        calendar_event_id: None,
        calendar_meta: None,
        created_at: i64::try_from(detail.meeting.timestamp_ms).ok(),
        transcript: Some(make_stored_transcript(&result, None)?),
    }))
}

/// Hex's notes title, else its meeting title.
fn read_title(detail: &HexMeetingDetail) -> &str {
    detail
        .notes
        .as_ref()
        .map(|notes| notes.title.as_str())
        .filter(|title| !title.trim().is_empty())
        .unwrap_or(&detail.meeting.title)
}

fn make_segment(entry: &HexEntry) -> TranscriptSegment {
    let source = if entry.source == MICROPHONE {
        MeetingSource::Microphone
    } else {
        MeetingSource::System
    };
    TranscriptSegment {
        text: entry.text.clone(),
        start_second: entry.start_ms as f64 / 1000.0,
        end_second: entry.end_ms as f64 / 1000.0,
        speaker: Some(label_source(source).into()),
    }
}

/// Imports a finished Hex meeting with its transcript in one write; false when there is nothing to import yet or the
/// app already has it.
pub async fn import_hex_meeting(store: &Store, detail: &HexMeetingDetail) -> Result<bool> {
    match make_hex_import(detail)? {
        Some(input) => meetings::create_meeting(store, input).await,
        None => Ok(false),
    }
}

/// Keeps Hex's notes as the imported meeting's summary; false when Hex wrote none.
pub async fn keep_hex_notes(store: &Store, detail: &HexMeetingDetail) -> Result<bool> {
    let Some(notes) = detail.notes.as_ref().filter(|notes| !notes.summary.trim().is_empty()) else {
        return Ok(false);
    };
    let sections: SummarySections<String> = SummarySections {
        key_discussion_points: Vec::new(),
        decisions_made: Vec::new(),
        action_items: Vec::new(),
        next_steps: Vec::new(),
        enhanced_notes: None,
        filled_notes: Vec::new(),
        chapters: detail.chapters.clone(),
    };
    meetings::save_summary(
        store,
        SummarySaveInput {
            meeting_id: make_hex_meeting_id(&detail.meeting.id),
            title: read_title(detail).to_string(),
            overview: notes.summary.clone(),
            data: sections.to_json(),
            categories: Vec::new(),
            action_items: Vec::new(),
            knowledge: None,
        },
    )
    .await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integrations::hex::HexNotes;
    use crate::meetings::records::get_meeting;
    use crate::search::testing::open_test_store;

    fn detail(in_progress: bool, notes: Option<&str>) -> HexMeetingDetail {
        let entry = |source: &str, start: u64, text: &str| HexEntry {
            source: source.into(),
            start_ms: start,
            end_ms: start + 1_000,
            text: text.into(),
        };
        HexMeetingDetail {
            meeting: HexMeeting {
                id: "h1".into(),
                title: "Untitled".into(),
                timestamp_ms: 1_700_000_000_000,
                duration_ms: 2_000,
                status: "complete".into(),
                in_progress,
            },
            notes: notes.map(|summary| HexNotes {
                title: "Pricing review".into(),
                summary: summary.into(),
            }),
            entries: vec![entry("microphone", 0, "Ship Friday?"), entry("system", 1_000, "Yes.")],
            chapters: Vec::new(),
        }
    }

    // T1: a finished Hex meeting is imported once as `hex-<id>` with its transcript labelled You / Others and Hex's
    // notes title; one still in progress isn't; Hex's notes become the summary when it wrote them.
    #[tokio::test]
    async fn a_finished_hex_meeting_is_imported_once_with_its_notes() {
        let store = open_test_store();
        assert!(!import_hex_meeting(&store, &detail(true, None)).await.unwrap());
        let finished = detail(false, Some("We ship Friday."));
        assert!(import_hex_meeting(&store, &finished).await.unwrap());
        assert!(!import_hex_meeting(&store, &finished).await.unwrap());
        assert!(keep_hex_notes(&store, &finished).await.unwrap());
        assert!(!keep_hex_notes(&store, &detail(false, None)).await.unwrap());

        let id = make_hex_meeting_id("h1");
        let meeting = store.write_blocking(move |conn| get_meeting(conn, &id)).await.unwrap();
        assert_eq!(meeting.title, "Pricing review");
        assert_eq!(meeting.input_source.as_deref(), Some(HEX_INPUT_SOURCE));
        let transcript = meeting.transcript.unwrap().text;
        assert_eq!(transcript, "[00:00] You: Ship Friday?\n[00:01] Others: Yes.");
        assert_eq!(meeting.summary.unwrap().overview, "We ship Friday.");
    }
}
