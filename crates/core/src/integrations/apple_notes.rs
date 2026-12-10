//! Settings › Integrations › Notes: one-way meeting export to Apple Notes (ADR 0011). A meeting created after the
//! switch went on becomes a note in the app's folder, found again by its tag line and updated in place on later saves.
//! This module decides whether a meeting is exported and renders the note; the Mac app writes it (Notes automation)
//! and puts the meeting's date, in the user's locale, under the title.

pub use crate::meetings::export::NoteHeadings;
use crate::meetings::export::{MeetingContent, read_meeting_content};
use crate::meetings::records::MeetingDetail;
use crate::settings::integrations::IntegrationSetting;

/// A meeting as a note: where it goes, how it is found again, and its content around the date line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppleNote {
    /// The app's folder in Notes.
    pub folder: String,
    /// The line that finds the note again (`<app> meeting <id>`).
    pub tag: String,
    pub title: String,
    pub created_at: i64,
    /// The title heading, which the date line follows.
    pub head_html: String,
    /// Everything after the date line: summary sections, the transcript, the tag line.
    pub body_html: String,
}

/// The note for `meeting` while the Notes switch is on and the meeting was created after it went on; None otherwise.
pub fn make_apple_note(
    meeting: &MeetingDetail,
    setting: &IntegrationSetting,
    app_name: &str,
    headings: &NoteHeadings,
) -> Option<AppleNote> {
    if !setting.enabled || setting.since.is_some_and(|since| meeting.created_at < since) {
        return None;
    }
    let tag = format!("{app_name} meeting {}", meeting.id.0);
    let content = read_meeting_content(meeting, headings);
    let mut body = render_summary(&content, &headings.summary);
    body += &render_transcript(&content, &headings.transcript);
    body += &format!("<div><small>{}</small></div>", escape(&tag));
    Some(AppleNote {
        folder: app_name.to_string(),
        tag,
        title: meeting.title.clone(),
        created_at: meeting.created_at,
        head_html: format!("<h1>{}</h1>", escape(&meeting.title)),
        body_html: body,
    })
}

/// The overview and the summary's lists.
fn render_summary(content: &MeetingContent, heading: &str) -> String {
    let mut html = String::new();
    if !content.overview.is_empty() {
        html += &format!("<h2>{}</h2><p>{}</p>", escape(heading), escape(&content.overview));
    }
    for list in &content.sections {
        let rows: String = list
            .items
            .iter()
            .map(|item| format!("<li>{}</li>", escape(item)))
            .collect();
        html += &format!("<h3>{}</h3><ul>{rows}</ul>", escape(&list.heading));
    }
    html
}

/// The transcript, a line each, speakers in bold.
fn render_transcript(content: &MeetingContent, heading: &str) -> String {
    if content.transcript.is_empty() {
        return String::new();
    }
    let rows: String = content
        .transcript
        .iter()
        .map(|line| match &line.speaker {
            Some(speaker) => format!("<div><b>{}:</b> {}</div>", escape(speaker), escape(&line.text)),
            None => format!("<div>{}</div>", escape(&line.text)),
        })
        .collect();
    format!("<h2>{}</h2>{rows}", escape(heading))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meetings::records::{MeetingCreateInput, get_meeting};
    use crate::meetings::transcripts::{SummarySaveInput, SummarySections};
    use crate::meetings::{self, MeetingId};
    use crate::search::testing::open_test_store;
    use crate::transcription::format::make_stored_transcript;
    use crate::transcription::types::{TranscriptResult, TranscriptSegment};

    async fn saved_meeting() -> MeetingDetail {
        let store = open_test_store();
        let id = MeetingId("m1".into());
        let mut said = TranscriptSegment::new("Ship <Friday>?", 0.0, 1.0);
        said.speaker = Some("You".into());
        let result = TranscriptResult {
            text: String::new(),
            segments: vec![said],
            words: Vec::new(),
        };
        let input = MeetingCreateInput {
            id: id.clone(),
            title: "Pricing & plans".into(),
            status: "transcribed".into(),
            input_source: None,
            recording_filename: None,
            calendar_event_id: None,
            calendar_meta: None,
            created_at: Some(2_000),
            transcript: Some(make_stored_transcript(&result, None).unwrap()),
        };
        meetings::create_meeting(&store, input).await.unwrap();
        let sections = SummarySections {
            key_discussion_points: vec!["Price up 5%".to_string()],
            decisions_made: Vec::new(),
            action_items: vec![serde_json::json!({ "text": "Email Ana", "owner": null })],
            next_steps: Vec::new(),
            enhanced_notes: None,
            filled_notes: Vec::new(),
            chapters: Vec::new(),
        };
        let summary = SummarySaveInput {
            meeting_id: id.clone(),
            title: "Pricing & plans".into(),
            overview: "We agreed.".into(),
            data: sections.to_json(),
            categories: Vec::new(),
            action_items: Vec::new(),
            knowledge: None,
        };
        meetings::save_summary(&store, summary).await.unwrap();
        store.write_blocking(move |conn| get_meeting(conn, &id)).await.unwrap()
    }

    // T1: a meeting is exported only while the switch is on and when created after it went on; the note escapes its
    // text, shows the sections it has (not the empty ones), speakers in bold, and ends with the tag that finds it.
    #[tokio::test]
    async fn meetings_export_after_the_switch_with_their_sections() {
        let meeting = saved_meeting().await;
        let on = |since| IntegrationSetting {
            enabled: true,
            since,
            list_id: None,
        };
        let off = IntegrationSetting {
            enabled: false,
            ..on(None)
        };
        let headings = NoteHeadings {
            summary: "Summary".into(),
            key_points: "Key points".into(),
            decisions: "Decisions".into(),
            action_items: "Action items".into(),
            next_steps: "Next steps".into(),
            chapters: "Chapters".into(),
            transcript: "Transcript".into(),
        };
        assert_eq!(make_apple_note(&meeting, &off, "Roci", &headings), None);
        assert_eq!(make_apple_note(&meeting, &on(Some(3_000)), "Roci", &headings), None);

        let note = make_apple_note(&meeting, &on(Some(1_000)), "Roci", &headings).unwrap();
        assert_eq!((note.folder.as_str(), note.tag.as_str()), ("Roci", "Roci meeting m1"));
        assert_eq!(note.head_html, "<h1>Pricing &amp; plans</h1>");
        assert_eq!(
            note.body_html,
            "<h2>Summary</h2><p>We agreed.</p>\
             <h3>Key points</h3><ul><li>Price up 5%</li></ul>\
             <h3>Action items</h3><ul><li>Email Ana</li></ul>\
             <h2>Transcript</h2><div><b>You:</b> Ship &lt;Friday&gt;?</div>\
             <div><small>Roci meeting m1</small></div>"
        );
    }
}
