//! A meeting's previous version: its transcript, summary and untouched AI to-dos, kept once as a redo replaces them.

use rusqlite::{Connection, OptionalExtension};

use crate::knowledge::read_meeting_knowledge;
use crate::meetings::MeetingId;
use crate::meetings::records::NewTranscript;
use crate::meetings::steps::refuse_while_running;
use crate::meetings::transcripts::{
    ActionItemInput, REPLACED_AI_TODOS, SummarySaveInput, SummarySaved, write_summary, write_transcript,
};
use crate::{Error, Result, now_ms};

/// Keeps the meeting as it is now, in place of the version kept before; nothing without a summary.
pub(crate) fn keep_version(tx: &Connection, id: &MeetingId) -> Result<()> {
    tx.execute(
        &format!(
            "INSERT OR REPLACE INTO meeting_versions
                 (meeting_id, text, language, model, segments, overview, data, todos, created_at)
             SELECT t.meeting_id, t.text, t.language, t.model, t.segments, s.overview, s.data,
                    (SELECT json_group_array(json_object('text', text, 'owner', owner, 'due_date', due_date))
                     FROM todos WHERE {REPLACED_AI_TODOS}),
                    ?2
             FROM transcripts t JOIN summaries s ON s.meeting_id = t.meeting_id
             WHERE t.meeting_id = ?1"
        ),
        rusqlite::params![id, now_ms()],
    )?;
    let knowledge = serde_json::to_string(&read_meeting_knowledge(tx, id)?)?;
    tx.execute(
        "UPDATE meeting_versions SET knowledge = ?2 WHERE meeting_id = ?1",
        rusqlite::params![id, knowledge],
    )?;
    Ok(())
}

/// Whether a previous version is kept.
pub(crate) fn has_version(conn: &Connection, id: &MeetingId) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM meeting_versions WHERE meeting_id = ?1)",
        [id],
        |row| row.get(0),
    )?)
}

/// The version kept, as the saves that write it again take it.
fn find_version(conn: &Connection, id: &MeetingId) -> Result<Option<(NewTranscript, SummarySaveInput)>> {
    let row = conn
        .query_row(
            "SELECT text, language, model, segments, overview, data, todos, knowledge
             FROM meeting_versions WHERE meeting_id = ?1",
            [id],
            |row| {
                let transcript = NewTranscript {
                    text: row.get(0)?,
                    language: row.get(1)?,
                    model: row.get(2)?,
                    segments: row.get(3)?,
                };
                let summary: (String, String, String, Option<String>) =
                    (row.get(4)?, row.get(5)?, row.get(6)?, row.get(7)?);
                Ok((transcript, summary))
            },
        )
        .optional()?;
    let Some((transcript, (overview, data, todos, knowledge))) = row else {
        return Ok(None);
    };
    let action_items: Vec<ActionItemInput> = serde_json::from_str(&todos)?;
    // No title or categories: the meeting keeps those it has, and its names when the version is from before they were kept.
    let summary = SummarySaveInput {
        meeting_id: id.clone(),
        title: String::new(),
        overview,
        data,
        categories: Vec::new(),
        action_items,
        knowledge: knowledge.map(|text| serde_json::from_str(&text)).transpose()?,
    };
    Ok(Some((transcript, summary)))
}

/// Swaps the meeting with its previous version, so restoring again brings this one back.
pub fn restore_version(conn: &Connection, id: &MeetingId) -> Result<SummarySaved> {
    refuse_while_running(id)?;
    let tx = conn.unchecked_transaction()?;
    let (transcript, summary) =
        find_version(&tx, id)?.ok_or_else(|| Error::NotFound("This meeting has no previous version.".into()))?;
    keep_version(&tx, id)?;
    write_transcript(&tx, id, &transcript)?;
    let saved = write_summary(&tx, &summary)?;
    tx.commit()?;
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meetings::records::{MeetingDetail, get_meeting};
    use crate::meetings::steps::{Step, StepEnd, begin_step, end_step};
    use crate::meetings::transcripts::tests::{summary, transcript};
    use crate::meetings::transcripts::{save_summary, save_transcript};
    use crate::meetings::{open_test_db, steps};

    const ID: &str = "m-version";

    fn save(conn: &Connection, text: &str, overview: &str, todo: &str) {
        let mut new = transcript(ID);
        new.transcript.text = text.into();
        save_transcript(conn, &new).unwrap();
        end_step(conn, &ID.into(), Step::Transcribe, &StepEnd::Done).unwrap();
        assert!(begin_step(conn, &ID.into(), Step::Summarize).unwrap());
        let mut written = summary(ID);
        written.overview = overview.into();
        written.action_items.truncate(1);
        written.action_items[0].text = todo.into();
        save_summary(conn, &written).unwrap();
        end_step(conn, &ID.into(), Step::Summarize, &StepEnd::Done).unwrap();
    }

    fn read(conn: &Connection) -> (MeetingDetail, Vec<String>) {
        let todos = conn
            .prepare("SELECT text FROM todos WHERE meeting_id = 'm-version'")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        (get_meeting(conn, &ID.into()).unwrap(), todos)
    }

    // A redo loses the better version, keeps a half-redone one, or a restore can't be undone.
    #[test]
    fn a_redo_keeps_the_version_it_replaced_and_restoring_swaps_them() {
        let conn = open_test_db();
        let id = MeetingId::from(ID);
        conn.execute_batch(
            "INSERT INTO meetings (id, title, status, created_at, updated_at) VALUES ('m-version', 'M', 'captured', 1, 1);",
        )
        .unwrap();
        for (text, overview, todo) in [("first", "First.", "One"), ("second", "Second.", "Two")] {
            assert!(steps::begin_step(&conn, &id, Step::Transcribe).unwrap());
            assert!(!read(&conn).0.has_version, "the first run replaces nothing");
            save(&conn, text, overview, todo);
        }
        for (text, overview, todo) in [("first", "First.", "One"), ("second", "Second.", "Two")] {
            restore_version(&conn, &id).unwrap();
            let (meeting, todos) = read(&conn);
            assert_eq!(meeting.transcript.unwrap().text, text);
            assert_eq!(meeting.summary.unwrap().overview, overview);
            assert_eq!(todos, [todo]);
            assert_eq!(meeting.status.status, "ready");
        }
    }
}
