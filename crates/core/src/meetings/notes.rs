//! A meeting's notes: one free-form document the user writes before, during or after it (docs/plans/meetings.md).

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use crate::meetings::{MeetingId, NoteId};
use crate::{Result, now_ms};

/// A meeting's notes: one Markdown document.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct MeetingNotes {
    /// Markdown.
    pub text: String,
    /// None until the first save.
    pub created_at: Option<i64>,
    pub updated_at: Option<i64>,
}

/// A meeting's notes; empty when none were written.
pub fn get_meeting_notes(conn: &Connection, meeting_id: &MeetingId) -> Result<MeetingNotes> {
    Ok(conn
        .query_row(
            "SELECT text, created_at, updated_at FROM notes WHERE meeting_id = ?1",
            [meeting_id],
            |row| {
                Ok(MeetingNotes {
                    text: row.get(0)?,
                    created_at: row.get(1)?,
                    updated_at: row.get(2)?,
                })
            },
        )
        .optional()?
        .unwrap_or_default())
}

/// Saves a meeting's notes, replacing what they were.
pub fn save_meeting_notes(conn: &Connection, meeting_id: &MeetingId, text: &str) -> Result<()> {
    let now = now_ms();
    conn.execute(
        "INSERT INTO notes (id, meeting_id, text, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)
         ON CONFLICT(meeting_id) DO UPDATE SET text = excluded.text, updated_at = ?4",
        rusqlite::params![NoteId::new_random(), meeting_id, text, now],
    )?;
    Ok(())
}

/// The lines the summary fills in: each line of the notes' Markdown that has words, as plain text.
pub fn list_note_lines(text: &str) -> Vec<String> {
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut in_code = false;
    for event in Parser::new_ext(text, options) {
        match event {
            Event::Start(Tag::CodeBlock(_)) => in_code = true,
            Event::End(TagEnd::CodeBlock) => in_code = false,
            Event::Text(words) | Event::Code(words) if !in_code => line.push_str(&words),
            Event::End(TagEnd::TableCell) => line.push(CELL),
            Event::SoftBreak
            | Event::HardBreak
            | Event::Start(Tag::List(_) | Tag::Item)
            | Event::End(
                TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::Item | TagEnd::TableHead | TagEnd::TableRow,
            ) => finish_line(&mut line, &mut lines),
            _ => {}
        }
    }
    finish_line(&mut line, &mut lines);
    lines
}

/// Where a table cell ends in a line being read.
const CELL: char = '\t';

/// Ends a line: its table cells joined, the editor's own marks taken out, kept only if it has words.
fn finish_line(line: &mut String, lines: &mut Vec<String>) {
    let cells: Vec<&str> = line
        .split(CELL)
        .map(str::trim)
        .filter(|cell| !cell.is_empty())
        .collect();
    let plain = without_extension_marks(&cells.join(" · "));
    if !plain.is_empty() {
        lines.push(plain);
    }
    line.clear();
}

/// Text without the marks of the editor's extensions, which Markdown doesn't know: `==text==` and `@color(red){text}`.
fn without_extension_marks(text: &str) -> String {
    let mut plain = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("@color(") {
        let directive = &rest[start..];
        let Some(open) = directive.find("){") else { break };
        let Some(close) = directive[open..].find('}') else {
            break;
        };
        plain.push_str(&rest[..start]);
        plain.push_str(&directive[open + 2..open + close]);
        rest = &directive[open + close + 1..];
    }
    plain.push_str(rest);
    plain.replace("==", "").trim().to_string()
}

/// Notes the old rich-text editor wrote, with its list markers ("•\t", "1.\t") as Markdown's ("- ", "1. ").
pub(crate) fn markdown_list_markers(text: &str) -> String {
    text.split('\n')
        .map(|line| {
            let body = line.trim_start_matches('\t');
            match body.split_once('\t') {
                Some(("•", rest)) => format!("- {rest}"),
                Some((marker, rest)) if marker.strip_suffix('.').is_some_and(|n| n.parse::<u32>().is_ok()) => {
                    format!("{marker} {rest}")
                }
                _ => line.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::meetings::open_test_db;
    use crate::meetings::records::tests::seed_meeting;

    pub(crate) fn seed_note(conn: &Connection, meeting_id: &str) {
        save_meeting_notes(conn, &meeting_id.into(), "note").unwrap();
    }

    // T1: a meeting keeps one Markdown notes document, replaced on save; its lines skip blank ones and line starts.
    #[test]
    fn a_meeting_keeps_one_notes_document() {
        let conn = open_test_db();
        seed_meeting(&conn, "m1");
        let m1 = MeetingId::from("m1");
        assert_eq!(get_meeting_notes(&conn, &m1).unwrap(), MeetingNotes::default());
        save_meeting_notes(&conn, &m1, "BAA timing?").unwrap();
        save_meeting_notes(&conn, &m1, "BAA timing?\n\n  meters → harbor thu ").unwrap();
        let notes = get_meeting_notes(&conn, &m1).unwrap();
        assert_eq!(notes.text, "BAA timing?\n\n  meters → harbor thu ");
        assert_eq!(list_note_lines(&notes.text), ["BAA timing?", "meters → harbor thu"]);
        // The summary fills in words, never Markdown: no line starts, marks, rules, code or empty items.
        let listed = "# Pricing\n1. meters thu\n- ask **Aisha**\n- [ ] send deck\n  - nested\n-\n\n2024 budget";
        assert_eq!(
            list_note_lines(listed),
            [
                "Pricing",
                "meters thu",
                "ask Aisha",
                "send deck",
                "nested",
                "2024 budget"
            ]
        );
        let rich = "| A | B |\n|---|---|\n| x | `y` |\n|  |  |\n\n```\ncode\n```\n---\n> ==hi== @color(red){red} too";
        assert_eq!(list_note_lines(rich), ["A · B", "x · y", "hi red too"]);
    }
}
