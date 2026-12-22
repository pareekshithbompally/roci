//! A meeting's transcript and summary: saving each moves the meeting on.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::knowledge::{MeetingKnowledge, record_meeting_knowledge};
use crate::meetings::categories::{save_categories, sync_meeting_categories};
use crate::meetings::due::normalize_due;
use crate::meetings::records::{MeetingStatus, NewTranscript, set_meeting_status};
use crate::meetings::steps::is_redoing;
use crate::meetings::versions::keep_version;
use crate::meetings::{MeetingId, TodoId};
use crate::{Result, now_ms};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ActionItemInput {
    pub text: String,
    pub owner: Option<String>,
    pub due_date: Option<String>,
}

/// A summary's sections as `summaries.data` keeps them; older rows' `actionItems` go unread (to-dos live in `todos`).
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SummarySections {
    #[serde(default)]
    pub key_discussion_points: Vec<String>,
    #[serde(default)]
    pub decisions_made: Vec<String>,
    #[serde(default)]
    pub next_steps: Vec<String>,
    /// Older rows' filled-in note texts, by line order; new ones write `filled_notes` only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enhanced_notes: Option<Vec<String>>,
    /// Each note line with its filled-in text, paired when the summary was written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub filled_notes: Vec<FilledNote>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chapters: Vec<Chapter>,
}

/// One topic of a meeting, from its start to the next chapter's (written by the summary, or Hex's own on import).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    pub title: String,
    /// One line on what it covers.
    #[serde(default)]
    pub summary: String,
    #[serde(alias = "start_ms")]
    pub start_ms: i64,
}

/// One line of the user's notes and the summary's filled-in text for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilledNote {
    pub note: String,
    pub text: String,
}

impl FilledNote {
    /// Note lines paired in order with their filled-in texts; none when counts differ (a skipped line would shift them).
    pub fn pair(lines: &[String], filled: &[String]) -> Vec<Self> {
        if lines.len() != filled.len() {
            return Vec::new();
        }
        lines
            .iter()
            .zip(filled)
            .map(|(note, text)| Self {
                note: note.clone(),
                text: text.clone(),
            })
            .collect()
    }
}

/// A meeting's summary as the app shows it; its action items are the meeting's to-dos, not part of it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct Summary {
    pub overview: String,
    pub key_points: Vec<String>,
    pub decisions: Vec<String>,
    pub next_steps: Vec<String>,
    pub filled_notes: Vec<FilledNote>,
    pub chapters: Vec<Chapter>,
    pub updated_at: i64,
}

impl Summary {
    /// Every line it says, in reading order: what search finds a summary by.
    pub fn list_lines(&self) -> Vec<String> {
        let chapters = self.chapters.iter().map(|c| format!("{} — {}", c.title, c.summary));
        let filled = self.filled_notes.iter().map(|n| n.text.clone());
        std::iter::once(self.overview.clone())
            .chain(self.key_points.iter().cloned())
            .chain(self.decisions.iter().cloned())
            .chain(self.next_steps.iter().cloned())
            .chain(filled)
            .chain(chapters)
            .map(|line| line.trim().to_string())
            .filter(|line| !line.is_empty())
            .collect()
    }
}

impl crate::meetings::records::MeetingDetail {
    /// Its summary in typed sections, its notes' lines paired with their filled-in text.
    pub fn read_summary(&self) -> Option<Summary> {
        let lines = crate::meetings::notes::list_note_lines(&self.notes.text);
        self.summary.as_ref().map(|summary| summary.read(&lines))
    }
}

impl crate::meetings::records::SummaryRow {
    /// The stored summary read into its typed sections; older ones without paired notes pair by line order.
    pub fn read(&self, note_lines: &[String]) -> Summary {
        let chapters = self.read_chapters();
        let sections = SummarySections::read(&self.data);
        let (key_points, decisions, next_steps, filled_notes) = match sections {
            Some(sections) => {
                let filled = if sections.filled_notes.is_empty() {
                    FilledNote::pair(note_lines, sections.enhanced_notes.as_deref().unwrap_or_default())
                } else {
                    sections.filled_notes
                };
                (
                    sections.key_discussion_points,
                    sections.decisions_made,
                    sections.next_steps,
                    filled,
                )
            }
            None => Default::default(),
        };
        Summary {
            overview: self.overview.clone(),
            key_points,
            decisions,
            next_steps,
            filled_notes,
            chapters,
            updated_at: self.updated_at,
        }
    }

    /// Its chapters by their start, as every reader splits the transcript; none when it has none or can't be read.
    pub fn read_chapters(&self) -> Vec<Chapter> {
        let mut chapters = SummarySections::read(&self.data)
            .map(|sections| sections.chapters)
            .unwrap_or_default();
        chapters.sort_by_key(|chapter| chapter.start_ms);
        chapters
    }
}

impl SummarySections {
    /// The text `summaries.data` stores.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Stored text read back; None when it isn't the stored shape.
    pub fn read(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }
}

/// A finished transcript; saving it moves the meeting to `transcribed`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct TranscriptSaveInput {
    pub meeting_id: MeetingId,
    #[serde(flatten)]
    pub transcript: NewTranscript,
}

/// A finished summary with its title, categories and action items; saving it moves the meeting to `ready`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SummarySaveInput {
    pub meeting_id: MeetingId,
    pub title: String,
    pub overview: String,
    pub data: String,
    pub categories: Vec<String>,
    pub action_items: Vec<ActionItemInput>,
    /// What the meeting was about, for the knowledge graph; none keeps what it has (a summary that wasn't analysed here).
    pub knowledge: Option<MeetingKnowledge>,
}

/// What saving a summary did to the meeting's to-dos.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct SummarySaved {
    pub replaced_todo_ids: Vec<TodoId>,
    pub new_todo_ids: Vec<TodoId>,
    /// The meeting had no summary before.
    pub is_first: bool,
}

/// Writes a meeting's transcript and moves the meeting to `transcribed`; a redo keeps the version it replaces.
pub(crate) fn write_transcript(tx: &Connection, meeting_id: &MeetingId, transcript: &NewTranscript) -> Result<()> {
    if is_redoing(tx, meeting_id)? {
        keep_version(tx, meeting_id)?;
    }
    tx.execute(
        "INSERT INTO transcripts (meeting_id, text, language, model, segments, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(meeting_id) DO UPDATE SET
            text = excluded.text,
            language = excluded.language,
            model = excluded.model,
            segments = excluded.segments",
        rusqlite::params![
            meeting_id,
            transcript.text,
            transcript.language,
            transcript.model,
            transcript.segments,
            now_ms()
        ],
    )?;
    set_meeting_status(tx, meeting_id, &MeetingStatus::at("transcribed"))
}

/// Saves a finished transcript in one transaction.
pub fn save_transcript(conn: &Connection, input: &TranscriptSaveInput) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    write_transcript(&tx, &input.meeting_id, &input.transcript)?;
    tx.commit()?;
    Ok(())
}

/// Untouched AI to-dos a new summary replaces: not ticked, not edited, no scheduled reminder.
pub(crate) const REPLACED_AI_TODOS: &str = "meeting_id = ?1 AND source = 'ai' AND completed = 0
               AND id NOT IN (SELECT todo_id FROM reminders WHERE status = 'scheduled')";

/// Saves the summary and its action items in one transaction.
pub fn save_summary(conn: &Connection, input: &SummarySaveInput) -> Result<SummarySaved> {
    let tx = conn.unchecked_transaction()?;
    let saved = write_summary(&tx, input)?;
    tx.commit()?;
    Ok(saved)
}

/// Writes the summary and its action items; a redo of the summary alone keeps the version it replaces.
pub(crate) fn write_summary(tx: &Connection, input: &SummarySaveInput) -> Result<SummarySaved> {
    let now = now_ms();
    if is_redoing(tx, &input.meeting_id)? {
        keep_version(tx, &input.meeting_id)?;
    }
    let had_summary: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM summaries WHERE meeting_id = ?1)",
        [&input.meeting_id],
        |row| row.get(0),
    )?;
    tx.execute(
        "INSERT INTO summaries (meeting_id, overview, data, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?4)
         ON CONFLICT(meeting_id) DO UPDATE SET
            overview = excluded.overview,
            data = excluded.data,
            updated_at = ?4",
        rusqlite::params![input.meeting_id, input.overview, input.data, now],
    )?;
    // the summary names the meeting only when nobody else did: never over a calendar title or the user's own
    tx.execute(
        "UPDATE meetings SET title = ?2, title_source = 'ai'
         WHERE id = ?1 AND ?2 <> '' AND title_source IN ('default', 'ai')",
        rusqlite::params![input.meeting_id, input.title],
    )?;
    // a new summary's action items replace the last one's, except those the user ticked, edited or set a reminder on
    let removed = tx
        .prepare(&format!("SELECT id FROM todos WHERE {REPLACED_AI_TODOS}"))?
        .query_map([&input.meeting_id], |row| row.get::<_, TodoId>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    tx.execute(
        &format!("DELETE FROM todos WHERE {REPLACED_AI_TODOS}"),
        [&input.meeting_id],
    )?;
    if !input.categories.is_empty() {
        let cat_ids = save_categories(tx, &input.categories, now)?;
        sync_meeting_categories(tx, &input.meeting_id, &cat_ids)?;
    }
    let mut added = Vec::with_capacity(input.action_items.len());
    for item in &input.action_items {
        let id = TodoId::new_random();
        tx.execute(
            "INSERT INTO todos (id, meeting_id, text, owner, due_date, completed, source, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, 'ai', ?6)",
            rusqlite::params![
                id,
                input.meeting_id,
                item.text,
                item.owner,
                normalize_due(item.due_date.as_deref()),
                now
            ],
        )?;
        added.push(id);
    }
    set_meeting_status(tx, &input.meeting_id, &MeetingStatus::at("ready"))?;
    if let Some(knowledge) = &input.knowledge {
        record_meeting_knowledge(tx, &input.meeting_id, knowledge, now)?;
    }
    tracing::info!(
        "Saved summary for meeting {}: action_items={} replaced={}",
        input.meeting_id,
        input.action_items.len(),
        removed.len(),
    );
    Ok(SummarySaved {
        replaced_todo_ids: removed,
        new_todo_ids: added,
        is_first: !had_summary,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn transcript(meeting_id: &str) -> TranscriptSaveInput {
        TranscriptSaveInput {
            meeting_id: meeting_id.into(),
            transcript: NewTranscript {
                text: "hello world".into(),
                language: Some("en".into()),
                model: Some("whisper-1".into()),
                segments: None,
            },
        }
    }

    // A summary's filled-in notes pair with the note lines one for one; when the counts differ none pair (no shift).
    #[test]
    fn filled_notes_pair_line_for_line_or_not_at_all() {
        let lines = vec!["BAA timing?".to_string(), "meters thu".to_string()];
        let filled = vec!["Legal returns it Friday.".to_string(), "Ship Thursday.".to_string()];
        assert_eq!(
            FilledNote::pair(&lines, &filled),
            [
                FilledNote {
                    note: "BAA timing?".into(),
                    text: "Legal returns it Friday.".into()
                },
                FilledNote {
                    note: "meters thu".into(),
                    text: "Ship Thursday.".into()
                },
            ]
        );
        assert!(FilledNote::pair(&lines, &filled[..1]).is_empty());
    }

    // An older summary still holds its action items; they live in `todos`, so nothing reads them from it.
    #[test]
    fn a_summary_lists_its_lines_without_old_action_items() {
        let row = crate::meetings::records::SummaryRow {
            overview: "We met.".into(),
            data: r#"{"keyDiscussionPoints":["Budget"],"actionItems":[{"text":"Send the brief"}],"nextSteps":["Call Ana"]}"#
                .into(),
            created_at: 0,
            updated_at: 0,
        };
        assert_eq!(row.read(&[]).list_lines(), ["We met.", "Budget", "Call Ana"]);
    }

    pub(crate) fn summary(meeting_id: &str) -> SummarySaveInput {
        SummarySaveInput {
            meeting_id: meeting_id.into(),
            title: "Recorded call".into(),
            overview: "An overview".into(),
            data: "{}".into(),
            categories: vec!["sales".into()],
            action_items: vec![
                ActionItemInput {
                    text: "Follow up".into(),
                    owner: Some("bob".into()),
                    due_date: None,
                },
                ActionItemInput {
                    text: "Send notes".into(),
                    owner: None,
                    due_date: Some("2026-01-01".into()),
                },
            ],
            knowledge: None,
        }
    }

    /// A summary with two action items, for tests of what saving one does to the meeting.
    pub(crate) fn save_test_summary(conn: &Connection, meeting_id: &str, title: &str) -> Result<SummarySaved> {
        let item = |text: &str| ActionItemInput {
            text: text.into(),
            owner: None,
            due_date: None,
        };
        save_summary(
            conn,
            &SummarySaveInput {
                meeting_id: meeting_id.into(),
                title: title.into(),
                overview: "Overview".into(),
                data: "{}".into(),
                categories: Vec::new(),
                action_items: vec![item("Send the brief"), item("Book the room")],
                knowledge: None,
            },
        )
    }
}
