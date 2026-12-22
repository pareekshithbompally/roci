//! A meeting's content read once and written out: Markdown (Copy, Export, Apple Notes), plain text or JSON.

use serde::Serialize;

use super::records::MeetingDetail;
use super::todos::TodoWithReminder;
use super::transcripts::Chapter;
use crate::transcription::format::format_clock;
use crate::transcription::meeting::read_stored_segments;
use crate::transcription::turns::{make_turns, read_chapter_starts};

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

/// As a model reads them; the apps word their own.
impl Default for NoteHeadings {
    fn default() -> Self {
        Self {
            summary: "Summary".into(),
            key_points: "Key points".into(),
            decisions: "Decisions".into(),
            action_items: "Action items".into(),
            next_steps: "Next steps".into(),
            chapters: "Chapters".into(),
            transcript: "Transcript".into(),
        }
    }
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
    /// The summary's chapters, for one chapter's section (Copy Section).
    #[serde(skip)]
    pub chapters: Vec<Chapter>,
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
    /// The chapter it falls in.
    #[serde(skip)]
    pub chapter: Option<usize>,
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
    /// One chapter: its title, its line and its transcript.
    Chapter(usize),
}

/// The meeting's content under `headings`, its action items being its to-dos as they are now.
pub fn read_meeting_content(
    meeting: &MeetingDetail,
    todos: &[TodoWithReminder],
    headings: &NoteHeadings,
) -> MeetingContent {
    let summary = meeting.read_summary().unwrap_or_default();
    let actions = todos.iter().map(|todo| todo.text.clone()).collect();
    // A chapter as one line: where it starts, its title, and what it covers.
    let chapter_lines = summary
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
        (&headings.key_points, summary.key_points),
        (&headings.decisions, summary.decisions),
        (&headings.action_items, actions),
        (&headings.next_steps, summary.next_steps),
        (&headings.chapters, chapter_lines),
    ];
    let sections = lists
        .into_iter()
        .filter(|(_, items)| !items.is_empty())
        .map(|(heading, items)| ContentList {
            heading: heading.clone(),
            items,
        })
        .collect();
    MeetingContent {
        title: meeting.title.clone(),
        created_at: meeting.created_at,
        overview: summary.overview.trim().to_string(),
        sections,
        transcript: read_transcript_lines(meeting),
        chapters: summary.chapters,
    }
}

impl MeetingContent {
    /// Chapter `index` as content of its own: its title, its line for the overview, and its transcript.
    fn read_chapter(&self, index: usize) -> Option<Self> {
        let chapter = self.chapters.get(index)?;
        Some(Self {
            title: chapter.title.clone(),
            created_at: self.created_at,
            overview: chapter.summary.trim().to_string(),
            sections: Vec::new(),
            transcript: self
                .transcript
                .iter()
                .filter(|line| line.chapter == Some(index))
                .cloned()
                .collect(),
            chapters: Vec::new(),
        })
    }
}

/// The transcript's speaker turns, as its page shows them; else its plain lines.
fn read_transcript_lines(meeting: &MeetingDetail) -> Vec<TranscriptLine> {
    let segments = read_stored_segments(meeting);
    if !segments.is_empty() {
        return make_turns(&segments, &read_chapter_starts(meeting.summary.as_ref()))
            .into_iter()
            .map(|turn| TranscriptLine {
                speaker: turn.speaker,
                text: turn.text,
                chapter: turn.chapter,
            })
            .collect();
    }
    let text = meeting.transcript.as_ref().map(|t| t.text.as_str()).unwrap_or_default();
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| TranscriptLine {
            speaker: None,
            text: line.to_string(),
            chapter: None,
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
    if let ExportPart::Chapter(index) = part {
        return content
            .read_chapter(index)
            .map(|chapter| export_meeting(&chapter, headings, format, ExportPart::All))
            .unwrap_or_default();
    }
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

    fn content() -> MeetingContent {
        MeetingContent {
            title: "Planning".into(),
            created_at: 1,
            overview: "We agreed to ship.".into(),
            sections: vec![ContentList {
                heading: "Decisions".into(),
                items: vec!["Ship Friday".into()],
            }],
            transcript: vec![
                TranscriptLine {
                    speaker: Some("Ana".into()),
                    text: "Let's ship.".into(),
                    chapter: Some(0),
                },
                TranscriptLine {
                    speaker: Some("Ben".into()),
                    text: "Then the docs.".into(),
                    chapter: Some(1),
                },
            ],
            chapters: vec![
                Chapter {
                    title: "Release".into(),
                    summary: "We ship Friday.".into(),
                    start_ms: 0,
                },
                Chapter {
                    title: "Docs".into(),
                    summary: String::new(),
                    start_ms: 60_000,
                },
            ],
        }
    }

    #[test]
    fn each_format_writes_the_part_asked_for() {
        let h = NoteHeadings::default();
        let all = export_meeting(&content(), &h, ExportFormat::Markdown, ExportPart::All);
        assert_eq!(
            all,
            "# Planning\n\n## Summary\n\nWe agreed to ship.\n\n## Decisions\n\n- Ship Friday\n\n## Transcript\n\n**Ana**  \nLet's ship.\n\n**Ben**  \nThen the docs.\n"
        );
        let transcript = export_meeting(&content(), &h, ExportFormat::PlainText, ExportPart::Transcript);
        assert_eq!(
            transcript,
            "Planning\n\nTranscript\n\nAna: Let's ship.\nBen: Then the docs.\n"
        );
        let summary: serde_json::Value =
            serde_json::from_str(&export_meeting(&content(), &h, ExportFormat::Json, ExportPart::Summary)).unwrap();
        assert_eq!(summary["transcript"], serde_json::json!([]));
        assert_eq!(summary["sections"][0]["items"][0], "Ship Friday");
    }

    #[test]
    fn a_chapter_is_written_as_its_own_section() {
        let h = NoteHeadings::default();
        let chapter = export_meeting(&content(), &h, ExportFormat::Markdown, ExportPart::Chapter(0));
        assert_eq!(
            chapter,
            "# Release\n\n## Summary\n\nWe ship Friday.\n\n## Transcript\n\n**Ana**  \nLet's ship.\n"
        );
        assert_eq!(
            export_meeting(&content(), &h, ExportFormat::Markdown, ExportPart::Chapter(2)),
            ""
        );
    }
}
