//! Correct Name: a wrong name written right everywhere a meeting's text is kept.

use rusqlite::Connection;
use serde_json::Value;

use crate::knowledge::respell_heard;
use crate::meetings::MeetingId;
use crate::meetings::records::{NewTranscript, get_names, get_transcript, save_names};
use crate::meetings::steps::refuse_while_running;
use crate::transcription::format::make_stored_transcript;
use crate::transcription::meeting::read_row_segments;
use crate::transcription::respell_name;
use crate::transcription::types::TranscriptResult;
use crate::{Error, Result, collapse_spaces};

/// A column a meeting's text is kept in, besides its transcript.
struct NamePlace {
    table: &'static str,
    /// The row's own key, and the column that says whose meeting it is.
    key: &'static str,
    owner: &'static str,
    column: &'static str,
    /// It holds JSON: only the text in it changes.
    is_json: bool,
}

const fn place(table: &'static str, key: &'static str, owner: &'static str, column: &'static str) -> NamePlace {
    NamePlace {
        table,
        key,
        owner,
        column,
        is_json: false,
    }
}

const PLACES: [NamePlace; 5] = [
    place("meetings", "id", "id", "title"),
    place("summaries", "meeting_id", "meeting_id", "overview"),
    NamePlace {
        is_json: true,
        ..place("summaries", "meeting_id", "meeting_id", "data")
    },
    place("todos", "id", "meeting_id", "text"),
    place("todos", "id", "meeting_id", "owner"),
];

/// `heard` written as `name` in every text of `value`; how many times.
fn respell_json(value: &mut Value, heard: &str, name: &str) -> usize {
    match value {
        Value::String(text) => {
            let (respelled, count) = respell_name(text, heard, name);
            *text = respelled;
            count
        }
        Value::Array(items) => items.iter_mut().map(|item| respell_json(item, heard, name)).sum(),
        Value::Object(fields) => fields.values_mut().map(|item| respell_json(item, heard, name)).sum(),
        _ => 0,
    }
}

/// `text` as `place` keeps it with `heard` written as `name`, and how many times; JSON that can't be read is left alone.
fn respell_stored(place: &NamePlace, text: &str, heard: &str, name: &str) -> (String, usize) {
    if !place.is_json {
        return respell_name(text, heard, name);
    }
    match serde_json::from_str::<Value>(text) {
        Ok(mut value) => {
            let count = respell_json(&mut value, heard, name);
            (value.to_string(), count)
        }
        Err(_) => (text.to_string(), 0),
    }
}

/// The transcript with `heard` written as `name`, and how many times: in its segments' words, else in its plain text.
fn respell_transcript(
    conn: &Connection,
    id: &MeetingId,
    heard: &str,
    name: &str,
) -> Result<Option<(NewTranscript, usize)>> {
    let Some(row) = get_transcript(conn, id)? else {
        return Ok(None);
    };
    let mut segments = read_row_segments(&row);
    if segments.is_empty() {
        let (text, count) = respell_name(&row.text, heard, name);
        let transcript = NewTranscript {
            text,
            language: row.language,
            model: row.model,
            segments: row.segments,
        };
        return Ok(Some((transcript, count)));
    }
    let mut count = 0;
    for segment in &mut segments {
        let (text, changed) = respell_name(&segment.text, heard, name);
        segment.text = text;
        count += changed;
    }
    let result = TranscriptResult {
        text: String::new(),
        segments,
        words: Vec::new(),
    };
    Ok(Some((make_stored_transcript(&result, row.model)?, count)))
}

/// Each row of `place` that says `heard`: its key, its text corrected, and how many times it said it.
fn list_respelled(
    conn: &Connection,
    id: &MeetingId,
    place: &NamePlace,
    heard: &str,
    name: &str,
) -> Result<Vec<(String, String, usize)>> {
    let NamePlace {
        table,
        key,
        owner,
        column,
        ..
    } = place;
    let rows = conn
        .prepare(&format!(
            "SELECT {key}, {column} FROM {table} WHERE {owner} = ?1 AND {column} IS NOT NULL"
        ))?
        .query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<Vec<(String, String)>>>()?;
    Ok(rows
        .into_iter()
        .map(|(key, text)| {
            let (respelled, count) = respell_stored(place, &text, heard, name);
            (key, respelled, count)
        })
        .filter(|(_, _, count)| *count > 0)
        .collect())
}

/// How many times the meeting says `heard` where it should say `name`.
pub fn count_name(conn: &Connection, id: &MeetingId, heard: &str, name: &str) -> Result<usize> {
    let mut total = respell_transcript(conn, id, heard, name)?.map_or(0, |(_, count)| count);
    for place in &PLACES {
        let rows = list_respelled(conn, id, place, heard, name)?;
        total += rows.iter().map(|(_, _, count)| count).sum::<usize>();
    }
    Ok(total)
}

/// Writes `heard` as `name` in the title, transcript, summary, to-dos and the names heard, and keeps `name` for the meeting's next run.
pub fn correct_name(conn: &Connection, id: &MeetingId, heard: &str, name: &str) -> Result<()> {
    let name = collapse_spaces(name);
    if heard.trim().is_empty() || name.is_empty() {
        return Err(Error::InvalidInput("A correction needs both spellings.".into()));
    }
    refuse_while_running(id)?;
    let tx = conn.unchecked_transaction()?;
    if let Some((transcript, 1..)) = respell_transcript(&tx, id, heard, &name)? {
        tx.execute(
            "UPDATE transcripts SET text = ?2, segments = ?3 WHERE meeting_id = ?1",
            rusqlite::params![id, transcript.text, transcript.segments],
        )?;
    }
    for place in &PLACES {
        let NamePlace { table, key, column, .. } = place;
        for (row, text, _) in list_respelled(&tx, id, place, heard, &name)? {
            tx.execute(
                &format!("UPDATE {table} SET {column} = ?2 WHERE {key} = ?1"),
                [row, text],
            )?;
        }
    }
    let mut names = get_names(&tx, id)?;
    let replaced = [heard.trim().to_lowercase(), name.to_lowercase()];
    names.retain(|known| !replaced.contains(&known.to_lowercase()));
    names.insert(0, name.clone());
    save_names(&tx, id, &names)?;
    respell_heard(&tx, id, heard, &name)?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meetings::open_test_db;

    // A correction misses a place the name shows, touches part of a longer word, or changes who spoke.
    #[test]
    fn a_name_is_corrected_everywhere_it_shows() {
        let conn = open_test_db();
        let id = MeetingId::from("m-name");
        conn.execute_batch(
            r#"INSERT INTO meetings (id, title, names, created_at, updated_at) VALUES
                 ('m-name', 'Others plan', '["others","Priya"]', 1, 1);
               INSERT INTO transcripts (meeting_id, text, segments, created_at) VALUES
                 ('m-name', '[00:00] Others: others ship. Otherside too.',
                  '[{"text":"others ship. Otherside too.","startSecond":0.5,"endSecond":2.0,"speaker":"Others"}]', 1);
               INSERT INTO summaries (meeting_id, overview, data, created_at, updated_at) VALUES
                 ('m-name', 'On Others.', '{"nextSteps":["Call others"],"chapters":[{"title":"Others","start_ms":5}]}', 1, 1);
               INSERT INTO todos (id, meeting_id, text, owner, source, created_at) VALUES
                 ('t', 'm-name', 'Email others', 'Others', 'ai', 1);"#,
        )
        .unwrap();
        assert_eq!(count_name(&conn, &id, "others", "BrightCart").unwrap(), 7);
        correct_name(&conn, &id, "others", "BrightCart").unwrap();
        assert_eq!(count_name(&conn, &id, "others", "BrightCart").unwrap(), 0);
        let read = |sql: &str| conn.query_row(sql, [], |row| row.get::<_, String>(0)).unwrap();
        assert_eq!(
            read("SELECT text FROM transcripts"),
            "[00:00] Others: BrightCart ship. Otherside too."
        );
        let segments: Value = serde_json::from_str(&read("SELECT segments FROM transcripts")).unwrap();
        assert_eq!(segments[0]["text"], "BrightCart ship. Otherside too.");
        assert_eq!(segments[0]["speaker"], "Others");
        assert_eq!(read("SELECT owner FROM todos"), "BrightCart");
        assert_eq!(get_names(&conn, &id).unwrap(), ["BrightCart", "Priya"]);
    }
}
