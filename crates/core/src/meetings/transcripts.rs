//! A meeting's transcript and summary: saving each moves the meeting on (`transcribed`, `ready`); a summary also brings
//! its title, categories, action items and knowledge.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::knowledge::{MeetingKnowledge, record_meeting_knowledge};
use crate::meetings::categories::{save_categories, sync_meeting_categories};
use crate::meetings::due::normalize_due;
use crate::meetings::records::{MeetingStatus, NewTranscript, set_meeting_status};
use crate::meetings::{MeetingId, TodoId};
use crate::{Result, now_ms};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ActionItemInput {
    pub text: String,
    pub owner: Option<String>,
    pub due_date: Option<String>,
}

/// A summary's sections as `summaries.data` keeps them (the old app's camelCase, docs/adr/0015); the overview has its
/// own column. `A` is an action item as its writer or reader has it.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SummarySections<A> {
    #[serde(default)]
    pub key_discussion_points: Vec<String>,
    #[serde(default)]
    pub decisions_made: Vec<String>,
    #[serde(default = "Vec::new")]
    pub action_items: Vec<A>,
    #[serde(default)]
    pub next_steps: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enhanced_notes: Option<Vec<String>>,
}

impl<A: Serialize> SummarySections<A> {
    /// The text `summaries.data` stores.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

impl<A: serde::de::DeserializeOwned> SummarySections<A> {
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

/// What saving a summary did to the meeting's to-dos, so the apps mirror exactly that (Reminders): the old AI to-dos it
/// replaced, and the new ones it added.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct SummarySaved {
    pub replaced_todo_ids: Vec<TodoId>,
    pub new_todo_ids: Vec<TodoId>,
}

/// Writes a meeting's transcript (replacing any earlier one) and moves the meeting to `transcribed`.
pub(crate) fn write_transcript(tx: &Connection, meeting_id: &MeetingId, transcript: &NewTranscript) -> Result<()> {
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
const REPLACED_AI_TODOS: &str = "meeting_id = ?1 AND source = 'ai' AND completed = 0
               AND id NOT IN (SELECT todo_id FROM reminders WHERE status = 'scheduled')";

/// Saves the summary and its action items.
pub fn save_summary(conn: &Connection, input: &SummarySaveInput) -> Result<SummarySaved> {
    let now = now_ms();
    let tx = conn.unchecked_transaction()?;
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
        let cat_ids = save_categories(&tx, &input.categories, now)?;
        sync_meeting_categories(&tx, &input.meeting_id, &cat_ids)?;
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
    set_meeting_status(&tx, &input.meeting_id, &MeetingStatus::at("ready"))?;
    if let Some(knowledge) = &input.knowledge {
        record_meeting_knowledge(&tx, &input.meeting_id, knowledge, now)?;
    }
    tx.commit()?;
    tracing::info!(
        "Saved summary for meeting {}: action_items={} replaced={}",
        input.meeting_id,
        input.action_items.len(),
        removed.len(),
    );
    Ok(SummarySaved {
        replaced_todo_ids: removed,
        new_todo_ids: added,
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
