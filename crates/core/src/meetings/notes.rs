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
    let mut line = NoteLine::default();
    let mut in_block = false;
    for event in Parser::new_ext(text, options) {
        match event {
            Event::Start(Tag::CodeBlock(_) | Tag::HtmlBlock) => in_block = true,
            Event::End(TagEnd::CodeBlock | TagEnd::HtmlBlock) => in_block = false,
            // A code or HTML block's own lines are note lines too (an old note's indented line reads as code).
            Event::Text(block) | Event::Html(block) if in_block => {
                for row in block.lines().filter(|row| !is_bare_tag(row)) {
                    line.code(row);
                    line.finish(&mut lines);
                }
            }
            Event::Text(words) => line.text(&words),
            Event::Code(code) => line.code(&code),
            Event::Start(Tag::TableCell) => line.cell(),
            Event::SoftBreak
            | Event::HardBreak
            | Event::Start(Tag::List(_) | Tag::Item)
            | Event::End(
                TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::Item | TagEnd::TableHead | TagEnd::TableRow,
            ) => line.finish(&mut lines),
            _ => {}
        }
    }
    line.finish(&mut lines);
    lines
}

/// Whether an HTML block's line is only a tag (`<div>`), with no words of its own.
fn is_bare_tag(row: &str) -> bool {
    let row = row.trim();
    row.starts_with('<') && row.ends_with('>') && !row[1..].contains('<')
}

/// A note line being read: its finished table cells, the cell being read, and text not yet cleared of the editor's marks.
#[derive(Default)]
struct NoteLine {
    cells: Vec<String>,
    cell: String,
    text: String,
}

impl NoteLine {
    /// Words from Markdown text: they may hold the editor's marks, taken out once the run of text ends.
    fn text(&mut self, words: &str) {
        self.text.push_str(words);
    }

    /// Code (inline or a block's line): kept as written, marks and all.
    fn code(&mut self, code: &str) {
        self.end_text();
        self.cell.push_str(code);
    }

    /// A table cell starts.
    fn cell(&mut self) {
        self.end_text();
        self.cells.push(std::mem::take(&mut self.cell));
    }

    /// Ends the line: its cells joined, kept only if it has words.
    fn finish(&mut self, lines: &mut Vec<String>) {
        self.cell();
        let line = self
            .cells
            .drain(..)
            .map(|cell| cell.trim().to_string())
            .filter(|cell| !cell.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        if !line.is_empty() {
            lines.push(line);
        }
    }

    fn end_text(&mut self) {
        self.cell.push_str(&without_extension_marks(&self.text));
        self.text.clear();
    }
}

/// Text without the marks of the editor's extensions, which Markdown doesn't know: `==text==` and `@color(red){text}`.
fn without_extension_marks(text: &str) -> String {
    without_highlights(&without_colors(text))
}

/// Each `@color(name){text}` as its text, nested ones too; a malformed or unclosed one stays as written.
fn without_colors(text: &str) -> String {
    const OPEN: &str = "@color(";
    let mut text = text.to_string();
    let mut from = 0;
    while let Some(found) = text[from..].find(OPEN) {
        let start = from + found;
        let after = &text[start + OPEN.len()..];
        let name = after.chars().take_while(char::is_ascii_alphabetic).count();
        let body = start + OPEN.len() + name + 2;
        if name == 0 || !after[name..].starts_with("){") {
            from = start + OPEN.len();
            continue;
        }
        let mut depth = 1;
        let close = text[body..].char_indices().find_map(|(at, c)| {
            depth += match c {
                '{' => 1,
                '}' => -1,
                _ => 0,
            };
            (depth == 0).then_some(body + at)
        });
        match close {
            Some(close) => text = format!("{}{}{}", &text[..start], &text[body..close], &text[close + 1..]),
            None => from = body,
        }
    }
    text
}

/// Each `==text==` as its text: a pair hugs its words (`a == b` is no highlight).
fn without_highlights(text: &str) -> String {
    let mut plain = String::new();
    let mut rest = text;
    while let Some(open) = rest.find("==") {
        let inner = &rest[open + 2..];
        let hugs = |s: &str| s.chars().next().is_some_and(|c| !c.is_whitespace() && c != '=');
        let close = inner
            .find("==")
            .filter(|&close| close > 0 && hugs(inner) && !inner[..close].ends_with(char::is_whitespace));
        match close {
            Some(close) => {
                plain.push_str(&rest[..open]);
                plain.push_str(&inner[..close]);
                rest = &inner[close + 2..];
            }
            None => {
                plain.push_str(&rest[..open + 2]);
                rest = inner;
            }
        }
    }
    plain.push_str(rest);
    plain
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
        let rich =
            "| A | B |\n|---|---|\n| x | `y` |\n|  |  |\n\n```\nsend deck\n```\n---\n> ==hi== @color(red){**red**} too";
        assert_eq!(list_note_lines(rich), ["A · B", "x · y", "send deck", "hi red too"]);
        // Words are never lost: an old indented line, HTML, a tab, a lone `==`, colour marks malformed or nested.
        let odd = "intro\n\n    indented line\n\n<div>\nhtml words\n</div>\n\nName:\tvalue\n\nif x == y `a == b`\n\n@color( oops @color(red){a @color(blue){b} c} @color(red){open";
        assert_eq!(
            list_note_lines(odd),
            [
                "intro",
                "indented line",
                "html words",
                "Name:\tvalue",
                "if x == y a == b",
                "@color( oops a b c @color(red){open"
            ]
        );
    }
}
