//! A meeting's content read once and written out: Markdown (Copy, Export, Apple Notes), plain text or JSON.

use serde::{Deserialize, Serialize};

use super::records::MeetingDetail;
use super::transcripts::SummarySections;
use crate::transcription::format::format_clock;
use crate::transcription::meeting::read_stored_segments;
use crate::transcription::turns::make_turns;

/// The section headings, in the user's language (the apps word them).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteHeadings {
    pub summary: String,
    pub key_points: String,
    pub decisions: String,
    pub action_items: String,
    pub next_steps: String,
    pub chapters: String,
    pub transcript: String,
}

/// What a meeting says, in reading order.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingContent {
    pub title: String,
    pub created_at: i64,
    /// The summary's overview; empty when there is none.
    pub overview: String,
    /// The summary's lists that have items, each under its heading.
    pub sections: Vec<ContentList>,
    pub transcript: Vec<TranscriptLine>,
}

/// A summary list under its heading.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ContentList {
    pub heading: String,
    pub items: Vec<String>,
}

/// One turn of the transcript, with its speaker when known.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TranscriptLine {
    pub speaker: Option<String>,
    pub text: String,
}

/// How Copy and Export write a meeting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Markdown,
    PlainText,
    Json,
}

/// Which part of the meeting is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportPart {
    Summary,
    Transcript,
    All,
}

/// An action item as it is written out: its text.
#[derive(Deserialize)]
struct ActionText {
    text: String,
}

/// The meeting's content under `headings`.
pub fn read_meeting_content(meeting: &MeetingDetail, headings: &NoteHeadings) -> MeetingContent {
    let overview = meeting
        .summary
        .as_ref()
        .map(|s| s.overview.trim().to_string())
        .unwrap_or_default();
    let mut sections = Vec::new();
    if let Some(found) = meeting
        .summary
        .as_ref()
        .and_then(|s| SummarySections::<ActionText>::read(&s.data))
    {
        let actions = found.action_items.into_iter().map(|item| item.text).collect();
        // A chapter as one line: where it starts, its title, and what it covers.
        let chapters = found
            .chapters
            .iter()
            .map(|c| {
                format!(
                    "{} {} — {}",
                    format_clock(c.start_ms as f64 / 1000.0),
                    c.title,
                    c.summary
                )
            })
            .collect();
        let lists = [
            (&headings.key_points, found.key_discussion_points),
            (&headings.decisions, found.decisions_made),
            (&headings.action_items, actions),
            (&headings.next_steps, found.next_steps),
            (&headings.chapters, chapters),
        ];
        sections = lists
            .into_iter()
            .filter(|(_, items)| !items.is_empty())
            .map(|(heading, items)| ContentList {
                heading: heading.clone(),
                items,
            })
            .collect();
    }
    MeetingContent {
        title: meeting.title.clone(),
        created_at: meeting.created_at,
        overview,
        sections,
        transcript: read_transcript_lines(meeting),
    }
}

/// The transcript's speaker turns, as its page shows them; else its plain lines.
fn read_transcript_lines(meeting: &MeetingDetail) -> Vec<TranscriptLine> {
    let segments = read_stored_segments(meeting);
    if !segments.is_empty() {
        return make_turns(&segments)
            .into_iter()
            .map(|turn| TranscriptLine {
                speaker: turn.speaker,
                text: turn.text,
            })
            .collect();
    }
    let text = meeting.transcript.as_ref().map(|t| t.text.as_str()).unwrap_or_default();
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| TranscriptLine {
            speaker: None,
            text: line.to_string(),
        })
        .collect()
}

/// `part` of the meeting written in `format`, headed by the summary and transcript headings.
pub fn export_meeting(
    content: &MeetingContent,
    headings: &NoteHeadings,
    format: ExportFormat,
    part: ExportPart,
) -> String {
    let summary = part != ExportPart::Transcript;
    let transcript = part != ExportPart::Summary;
    match format {
        ExportFormat::Json => {
            let mut shown = content.clone();
            if !summary {
                shown.overview.clear();
                shown.sections.clear();
            }
            if !transcript {
                shown.transcript.clear();
            }
            serde_json::to_string_pretty(&shown).unwrap_or_default()
        }
        ExportFormat::Markdown => write_text(content, headings, summary, transcript, &MARKDOWN),
        ExportFormat::PlainText => write_text(content, headings, summary, transcript, &PLAIN),
    }
}

/// How a text format marks the title, headings, list items and speakers.
struct TextStyle {
    title: &'static str,
    heading: &'static str,
    item: &'static str,
    speaker: fn(&str) -> String,
    /// Between two turns: Markdown needs a blank line to keep them apart.
    turn_break: &'static str,
}

const MARKDOWN: TextStyle = TextStyle {
    title: "# ",
    heading: "## ",
    item: "- ",
    speaker: markdown_speaker,
    turn_break: "\n\n",
};
const PLAIN: TextStyle = TextStyle {
    title: "",
    heading: "",
    item: "• ",
    speaker: plain_speaker,
    turn_break: "\n",
};

fn markdown_speaker(speaker: &str) -> String {
    format!("**{speaker}**  \n")
}

fn plain_speaker(speaker: &str) -> String {
    format!("{speaker}: ")
}

fn write_text(
    content: &MeetingContent,
    headings: &NoteHeadings,
    summary: bool,
    transcript: bool,
    style: &TextStyle,
) -> String {
    let mut blocks = vec![format!("{}{}", style.title, content.title)];
    if summary {
        if !content.overview.is_empty() {
            blocks.push(format!("{}{}\n\n{}", style.heading, headings.summary, content.overview));
        }
        for list in &content.sections {
            let items: Vec<String> = list.items.iter().map(|item| format!("{}{item}", style.item)).collect();
            blocks.push(format!("{}{}\n\n{}", style.heading, list.heading, items.join("\n")));
        }
    }
    if transcript && !content.transcript.is_empty() {
        let lines: Vec<String> = content
            .transcript
            .iter()
            .map(|line| {
                format!(
                    "{}{}",
                    line.speaker.as_deref().map(style.speaker).unwrap_or_default(),
                    line.text
                )
            })
            .collect();
        blocks.push(format!(
            "{}{}\n\n{}",
            style.heading,
            headings.transcript,
            lines.join(style.turn_break)
        ));
    }
    blocks.join("\n\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headings() -> NoteHeadings {
        NoteHeadings {
            summary: "Summary".into(),
            key_points: "Key points".into(),
            decisions: "Decisions".into(),
            action_items: "Action items".into(),
            next_steps: "Next steps".into(),
            chapters: "Chapters".into(),
            transcript: "Transcript".into(),
        }
    }

    fn content() -> MeetingContent {
        MeetingContent {
            title: "Planning".into(),
            created_at: 1,
            overview: "We agreed to ship.".into(),
            sections: vec![ContentList {
                heading: "Decisions".into(),
                items: vec!["Ship Friday".into()],
            }],
            transcript: vec![TranscriptLine {
                speaker: Some("Ana".into()),
                text: "Let's ship.".into(),
            }],
        }
    }

    #[test]
    fn each_format_writes_the_part_asked_for() {
        let h = headings();
        let all = export_meeting(&content(), &h, ExportFormat::Markdown, ExportPart::All);
        assert_eq!(
            all,
            "# Planning\n\n## Summary\n\nWe agreed to ship.\n\n## Decisions\n\n- Ship Friday\n\n## Transcript\n\n**Ana**  \nLet's ship.\n"
        );
        let transcript = export_meeting(&content(), &h, ExportFormat::PlainText, ExportPart::Transcript);
        assert_eq!(transcript, "Planning\n\nTranscript\n\nAna: Let's ship.\n");
        let summary: serde_json::Value =
            serde_json::from_str(&export_meeting(&content(), &h, ExportFormat::Json, ExportPart::Summary)).unwrap();
        assert_eq!(summary["transcript"], serde_json::json!([]));
        assert_eq!(summary["sections"][0]["items"][0], "Ship Friday");
    }
}
