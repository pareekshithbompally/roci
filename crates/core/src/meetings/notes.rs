//! Notes the user writes on a meeting.

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::meetings::{MeetingId, NoteId, collect_readable_rows};
use crate::{Error, Result, now_ms};

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct NoteRow {
    pub id: NoteId,
    pub text: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct NoteUpsertInput {
    pub id: NoteId,
    pub meeting_id: MeetingId,
    pub text: String,
    pub created_at: Option<i64>,
}

/// A meeting's notes, oldest first.
pub fn list_notes(conn: &Connection, meeting_id: &MeetingId) -> Result<Vec<NoteRow>> {
    let mut stmt =
        conn.prepare("SELECT id, text, created_at, updated_at FROM notes WHERE meeting_id = ?1 ORDER BY created_at")?;
    let notes = collect_readable_rows(
        stmt.query_map([meeting_id], |row| {
            Ok(NoteRow {
                id: row.get(0)?,
                text: row.get(1)?,
                created_at: row.get(2)?,
                updated_at: row.get(3)?,
            })
        })?,
        "note",
    );
    Ok(notes)
}

/// Saves a new note or a note's new text.
pub fn save_note(conn: &Connection, input: &NoteUpsertInput) -> Result<()> {
    let now = now_ms();
    let created_at = input.created_at.unwrap_or(now);

    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO notes (id, meeting_id, text, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(id) DO UPDATE SET text = excluded.text, updated_at = ?5",
        rusqlite::params![input.id, input.meeting_id, input.text, created_at, now],
    )?;
    tx.commit()?;
    Ok(())
}

/// The meeting a note is on; none when there is no such note.
pub fn find_note_meeting(conn: &Connection, id: &NoteId) -> Result<Option<MeetingId>> {
    Ok(conn
        .query_row("SELECT meeting_id FROM notes WHERE id = ?1", [id], |row| row.get(0))
        .optional()?)
}

/// Deletes a note; returns the meeting it was on.
pub fn delete_note(conn: &Connection, id: &NoteId) -> Result<Option<MeetingId>> {
    let meeting_id = find_note_meeting(conn, id)?;
    let tx = conn.unchecked_transaction()?;
    let affected = tx.execute("DELETE FROM notes WHERE id = ?1", [id])?;
    if affected == 0 {
        return Err(Error::NotFound("Note not found".into()));
    }
    tx.commit()?;
    Ok(meeting_id)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::meetings::open_test_db;
    use crate::meetings::records::tests::seed_meeting;

    pub(crate) fn seed_note(conn: &Connection, id: &str, meeting_id: &str) {
        let now = now_ms();
        conn.execute(
            "INSERT INTO notes (id, meeting_id, text, created_at, updated_at) VALUES (?1, ?2, 'note', ?3, ?3)",
            rusqlite::params![id, meeting_id, now],
        )
        .unwrap();
    }

    #[test]
    fn note_meeting_id_resolves_before_delete() {
        let conn = open_test_db();
        seed_meeting(&conn, "m1");
        seed_note(&conn, "n1", "m1");
        assert_eq!(find_note_meeting(&conn, &"n1".into()).unwrap(), Some("m1".into()));
        assert_eq!(find_note_meeting(&conn, &"missing".into()).unwrap(), None);
    }
}
