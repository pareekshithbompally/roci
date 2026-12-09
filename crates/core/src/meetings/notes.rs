//! A meeting's notes: one free-form document the user writes before, during or after it (docs/plans/meetings.md).

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use crate::meetings::{MeetingId, NoteId};
use crate::{Result, now_ms};

/// A meeting's notes: the plain text Rust reads, and its formatting as only the app reads it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct MeetingNotes {
    pub text: String,
    /// The app's rich-text formatting for `text`, opaque here.
    #[serde(skip)]
    pub formatting: Option<Vec<u8>>,
    /// None until the first save.
    pub created_at: Option<i64>,
    pub updated_at: Option<i64>,
}

/// A meeting's notes; empty when none were written.
pub fn get_meeting_notes(conn: &Connection, meeting_id: &MeetingId) -> Result<MeetingNotes> {
    Ok(conn
        .query_row(
            "SELECT text, formatting, created_at, updated_at FROM notes WHERE meeting_id = ?1",
            [meeting_id],
            |row| {
                Ok(MeetingNotes {
                    text: row.get(0)?,
                    formatting: row.get(1)?,
                    created_at: row.get(2)?,
                    updated_at: row.get(3)?,
                })
            },
        )
        .optional()?
        .unwrap_or_default())
}

/// Saves a meeting's notes, replacing what they were.
pub fn save_meeting_notes(
    conn: &Connection,
    meeting_id: &MeetingId,
    text: &str,
    formatting: Option<&[u8]>,
) -> Result<()> {
    let now = now_ms();
    conn.execute(
        "INSERT INTO notes (id, meeting_id, text, formatting, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?5)
         ON CONFLICT(meeting_id) DO UPDATE SET text = excluded.text, formatting = excluded.formatting, updated_at = ?5",
        rusqlite::params![NoteId::new_random(), meeting_id, text, formatting, now],
    )?;
    Ok(())
}

/// The lines the summary fills in: each line with words on it, without its list marker ("•", "-", "*", "1."), trimmed.
pub fn list_note_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(strip_list_marker)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

/// A line without the list marker it starts with, if any, trimmed.
fn strip_list_marker(line: &str) -> &str {
    let line = line.trim();
    let rest = match line.split_once(char::is_whitespace) {
        Some((marker, rest)) if ["•", "-", "*"].contains(&marker) => rest,
        Some((marker, rest)) if marker.strip_suffix('.').is_some_and(|n| n.parse::<u32>().is_ok()) => rest,
        _ => line,
    };
    rest.trim()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::meetings::open_test_db;
    use crate::meetings::records::tests::seed_meeting;

    pub(crate) fn seed_note(conn: &Connection, meeting_id: &str) {
        save_meeting_notes(conn, &meeting_id.into(), "note", None).unwrap();
    }

    // T1: a meeting keeps one notes document, replaced on save with its formatting; its lines skip blank ones.
    #[test]
    fn a_meeting_keeps_one_notes_document() {
        let conn = open_test_db();
        seed_meeting(&conn, "m1");
        let m1 = MeetingId::from("m1");
        assert_eq!(get_meeting_notes(&conn, &m1).unwrap(), MeetingNotes::default());
        save_meeting_notes(&conn, &m1, "BAA timing?", None).unwrap();
        save_meeting_notes(&conn, &m1, "BAA timing?\n\n  meters → harbor thu ", Some(&[1, 2])).unwrap();
        let notes = get_meeting_notes(&conn, &m1).unwrap();
        assert_eq!(
            (notes.text.as_str(), notes.formatting.as_deref()),
            ("BAA timing?\n\n  meters → harbor thu ", Some(&[1u8, 2][..]))
        );
        assert_eq!(list_note_lines(&notes.text), ["BAA timing?", "meters → harbor thu"]);
        // List markers the editor writes (or typed) aren't part of what the summary fills in.
        let listed = "•\tBAA timing?\n1.\tmeters thu\n- ask Aisha\n2024 budget";
        assert_eq!(
            list_note_lines(listed),
            ["BAA timing?", "meters thu", "ask Aisha", "2024 budget"]
        );
    }
}
