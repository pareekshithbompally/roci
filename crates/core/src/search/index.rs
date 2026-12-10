//! The search index's store side: the text a meeting, chat or document is indexed from, its saved pieces and which have
//! vectors, appending a recording's stretches, clearing a kind for a rebuild, Settings' counts, and searching meetings,
//! chats and documents. The apps never handle pieces or vectors.

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::hybrid::{ChatSearchHit, ChunkHit, SearchHit, SearchQuery, encode_vector, hybrid_search};
use crate::Result;
use crate::library::assets::{DOCUMENT, FILE_NAME};
use crate::meetings::notes::list_note_lines;
use crate::sessions::items::ItemKind;
use crate::store::schema::PICTURE_PIECE;

/// One piece to save, with its vector when it has one.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ChunkData {
    pub chunk_index: i32,
    pub chunk_text: String,
    pub chunk_type: String,
    pub embedding: Option<Vec<f32>>,
    pub start_pos: Option<i32>,
    pub end_pos: Option<i32>,
    /// The page it is on (a PDF's, from 1); none for a source without pages.
    #[serde(default)]
    pub page: Option<i32>,
}

/// The search index as Settings shows it: meetings and chats that have pieces, and how many pieces of each kind.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct IndexStats {
    pub indexed_meetings: i64,
    pub indexed_chats: i64,
    pub transcript_pieces: i64,
    pub chat_pieces: i64,
}

/// A meeting's searchable text.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct MeetingText {
    pub title: String,
    /// The summary's words: its overview and every line it lists.
    pub summary: String,
    pub transcript: String,
    /// Notes, then to-dos, one entry each.
    pub notes: Vec<String>,
    /// Still recording or waiting for its transcript: indexed once the transcript is in.
    pub waiting: bool,
}

/// One chat message as indexing reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatLine {
    pub from_user: bool,
    pub text: String,
}

/// A document you gave the app as indexing reads it: where it is (its app-data path) and what it is.
#[derive(Debug, Clone, PartialEq)]
pub struct FileSource {
    pub path: String,
    pub name: String,
    pub media_type: String,
    /// Its pages (or the image) are also searched as pictures: chosen when it was added.
    pub pictures: bool,
}

/// A picture piece still without a vector, and where its picture comes from.
#[derive(Debug, Clone, PartialEq)]
pub struct PictureTask {
    pub chunk_id: i64,
    pub file_id: String,
    pub path: String,
    pub page: Option<i32>,
}

/// A passage of a document as search returns it: the document (by its path), the words, its page.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct FileHit {
    pub path: String,
    pub name: String,
    pub chunk_text: String,
    pub page: Option<i32>,
    pub score: f64,
    /// How close in meaning it is to the query (cosine, 0–1); none for a search by words only.
    pub similarity: Option<f64>,
}

/// Statuses whose transcript isn't in yet.
const WAITING: [&str; 3] = ["recording", "captured", "transcribing"];

// ── Pieces and vectors ──

/// A piece's vector with its owner, whether it is kept in the library and whether it is a picture; replaces any it had.
fn put_vector(tx: &Connection, kind: ItemKind, chunk_id: i64, embedding: &[f32]) -> Result<()> {
    tx.execute("DELETE FROM vec_chunks WHERE chunk_id = ?1", [chunk_id])?;
    tx.execute(
        "INSERT INTO vec_chunks (chunk_id, owner_kind, owner_id, kept, picture, embedding)
         SELECT c.id, ?2, c.owner_id, COALESCE((SELECT a.kept FROM assets a WHERE ?2 = 'file' AND a.id = c.owner_id), 0),
                c.chunk_type = ?4, ?3
         FROM chunks c WHERE c.id = ?1",
        rusqlite::params![chunk_id, kind.index_kind(), encode_vector(embedding), PICTURE_PIECE],
    )?;
    Ok(())
}

/// One meeting piece (its keyword entry follows by trigger) and its vector, when it has one.
fn insert_chunk(tx: &Connection, meeting_id: &str, chunk_index: i32, chunk: &ChunkData) -> Result<()> {
    let kind = ItemKind::Meeting;
    tx.execute(
        "INSERT INTO chunks (owner_kind, owner_id, chunk_index, chunk_text, chunk_type, start_pos, end_pos, page)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        rusqlite::params![
            kind.index_kind(),
            meeting_id,
            chunk_index,
            chunk.chunk_text,
            chunk.chunk_type,
            chunk.start_pos,
            chunk.end_pos,
            chunk.page
        ],
    )?;
    match &chunk.embedding {
        Some(embedding) => put_vector(tx, kind, tx.last_insert_rowid(), embedding),
        None => Ok(()),
    }
}

/// Adds chunks after the meeting's last one, keeping what is there (a meeting indexed while it records, stretch by stretch);
/// their own `chunk_index` is ignored. A later `save_chunks` (the final transcript) keeps the ones whose text it shares.
pub fn append_chunks(conn: &Connection, meeting_id: &str, chunks: &[ChunkData]) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    if !ItemKind::Meeting.exists(&tx, meeting_id)? {
        return Ok(());
    }
    let next: i32 = tx.query_row(
        "SELECT COALESCE(MAX(chunk_index) + 1, 0) FROM chunks WHERE owner_kind = ?1 AND owner_id = ?2",
        rusqlite::params![ItemKind::Meeting.index_kind(), meeting_id],
        |row| row.get(0),
    )?;
    for (offset, chunk) in (0..).zip(chunks) {
        insert_chunk(&tx, meeting_id, next + offset, chunk)?;
    }
    tx.commit()?;
    Ok(())
}

/// An owner's search pieces after a save: a piece whose text is unchanged keeps its row and vector (replaced only when a new
/// vector is sent), a changed or new piece is written, and pieces past the end are removed — so an edit writes and embeds
/// only what changed. Keyword entries and vectors of removed pieces follow by trigger. An owner deleted since it was read
/// gets nothing written (its delete trigger already ran). Runs inside the caller's transaction.
pub fn save_chunks(tx: &Connection, owner: ItemKind, owner_id: &str, chunks: &[ChunkData]) -> Result<()> {
    if !owner.exists(tx, owner_id)? {
        return Ok(());
    }
    let kind = owner.index_kind();
    for chunk in chunks {
        let stored: Option<(i64, String)> = tx
            .query_row(
                "SELECT id, chunk_text FROM chunks WHERE owner_kind = ?1 AND owner_id = ?2 AND chunk_index = ?3",
                rusqlite::params![kind, owner_id, chunk.chunk_index],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let chunk_id = match stored {
            Some((id, text)) if text == chunk.chunk_text => id,
            Some((id, _)) => {
                tx.execute(
                    "UPDATE chunks SET chunk_text = ?2, chunk_type = ?3 WHERE id = ?1",
                    rusqlite::params![id, chunk.chunk_text, chunk.chunk_type],
                )?;
                tx.execute("DELETE FROM vec_chunks WHERE chunk_id = ?1", [id])?;
                id
            }
            None => {
                tx.execute(
                    "INSERT INTO chunks (owner_kind, owner_id, chunk_index, chunk_text, chunk_type) VALUES (?1, ?2, ?3, ?4, ?5)",
                    rusqlite::params![kind, owner_id, chunk.chunk_index, chunk.chunk_text, chunk.chunk_type],
                )?;
                tx.last_insert_rowid()
            }
        };
        tx.execute(
            "UPDATE chunks SET start_pos = ?2, end_pos = ?3, page = ?4 WHERE id = ?1 AND (start_pos IS NOT ?2 OR end_pos IS NOT ?3 OR page IS NOT ?4)",
            rusqlite::params![chunk_id, chunk.start_pos, chunk.end_pos, chunk.page],
        )?;
        if let Some(embedding) = &chunk.embedding {
            put_vector(tx, owner, chunk_id, embedding)?;
        }
    }
    tx.execute(
        "DELETE FROM chunks WHERE owner_kind = ?1 AND owner_id = ?2 AND chunk_index >= ?3",
        rusqlite::params![kind, owner_id, chunks.len() as i64],
    )?;
    Ok(())
}

/// Saves the owner's pieces in one transaction, keeping unchanged ones (and their vectors) as they are.
pub fn save_pieces(conn: &Connection, owner: ItemKind, id: &str, pieces: &[ChunkData]) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    save_chunks(&tx, owner, id, pieces)?;
    tx.commit()?;
    Ok(())
}

/// The texts of an owner's search pieces that already have a vector, so a save embeds only the pieces that don't.
pub fn list_embedded_texts(conn: &Connection, owner: ItemKind, owner_id: &str) -> Result<Vec<String>> {
    Ok(conn
        .prepare(
            "SELECT c.chunk_text FROM chunks c
             WHERE c.owner_kind = ?1 AND c.owner_id = ?2 AND EXISTS (SELECT 1 FROM vec_chunks v WHERE v.chunk_id = c.id)",
        )?
        .query_map([owner.index_kind(), owner_id], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

/// Meetings and chats that have pieces, and how many pieces of each kind.
pub fn get_index_stats(conn: &Connection) -> Result<IndexStats> {
    Ok(conn.query_row(
        "SELECT COUNT(DISTINCT CASE WHEN owner_kind = 'meeting' THEN owner_id END),
                COUNT(DISTINCT CASE WHEN owner_kind = 'chat' THEN owner_id END),
                COUNT(CASE WHEN owner_kind = 'meeting' AND chunk_type = 'transcript' THEN 1 END),
                COUNT(CASE WHEN owner_kind = 'chat' THEN 1 END)
         FROM chunks",
        [],
        |row| {
            Ok(IndexStats {
                indexed_meetings: row.get(0)?,
                indexed_chats: row.get(1)?,
                transcript_pieces: row.get(2)?,
                chat_pieces: row.get(3)?,
            })
        },
    )?)
}

/// Clears one owner kind's pieces, vectors and index states (a rebuild then indexes everything again).
pub fn clear_index(conn: &Connection, owner: ItemKind) -> Result<()> {
    // Their keyword entries and vectors follow by trigger.
    conn.execute("DELETE FROM chunks WHERE owner_kind = ?1", [owner.index_kind()])?;
    conn.execute("DELETE FROM index_state WHERE owner_kind = ?1", [owner.index_kind()])?;
    Ok(())
}

// ── What a source is indexed from ──

/// Every string a summary's data holds, in order (its lists, and the text of each item in them).
fn collect_summary_words(data: &str, out: &mut Vec<String>) {
    fn walk(value: &Value, out: &mut Vec<String>) {
        match value {
            Value::String(s) if !s.trim().is_empty() => out.push(s.trim().to_string()),
            Value::Array(items) => items.iter().for_each(|v| walk(v, out)),
            Value::Object(fields) => fields.values().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    if let Ok(value) = serde_json::from_str::<Value>(data) {
        walk(&value, out);
    }
}

/// A summary as searched: its overview, then every line its data lists (one per line).
fn build_summary_text(overview: &str, data: &str) -> String {
    let mut words = vec![overview.trim().to_string()];
    collect_summary_words(data, &mut words);
    words.retain(|w| !w.is_empty());
    words.dedup();
    words.join("\n")
}

/// The texts one query returns, a row that can't be read logged and left out (as the meeting read skipped such rows).
fn read_texts(conn: &Connection, sql: &str, id: &str) -> Result<Vec<String>> {
    let mut stmt = conn.prepare(sql)?;
    let texts = stmt
        .query_map([id], |row| row.get::<_, String>(0))?
        .filter_map(|row| {
            row.map_err(|error| tracing::warn!("meeting {id}: a note or to-do was left out of its index: {error}"))
                .ok()
        })
        .collect();
    Ok(texts)
}

/// The meeting's searchable text; `None` when it doesn't exist.
pub fn read_meeting_text(conn: &Connection, id: &str) -> Result<Option<MeetingText>> {
    let Some((title, status)) = conn
        .query_row("SELECT title, status FROM meetings WHERE id = ?1", [id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .optional()?
    else {
        return Ok(None);
    };
    let transcript: Option<String> = conn
        .query_row("SELECT text FROM transcripts WHERE meeting_id = ?1", [id], |row| {
            row.get(0)
        })
        .optional()?;
    let summary: Option<(String, String)> = conn
        .query_row(
            "SELECT overview, data FROM summaries WHERE meeting_id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let notes = read_texts(
        conn,
        "SELECT text FROM notes WHERE meeting_id = ?1 ORDER BY created_at",
        id,
    )?;
    let todos = read_texts(
        conn,
        "SELECT text FROM todos WHERE meeting_id = ?1 ORDER BY created_at",
        id,
    )?;
    Ok(Some(MeetingText {
        title,
        summary: summary
            .map(|(overview, data)| build_summary_text(&overview, &data))
            .unwrap_or_default(),
        transcript: transcript.unwrap_or_default(),
        // Notes are Markdown: indexed as their words, without the marks.
        notes: notes
            .iter()
            .map(|text| list_note_lines(text).join("\n"))
            .chain(todos)
            .collect(),
        waiting: WAITING.contains(&status.as_str()),
    }))
}

/// The chat's messages in order; `None` when it doesn't exist.
pub fn read_chat_lines(conn: &Connection, id: &str) -> Result<Option<Vec<ChatLine>>> {
    if !ItemKind::Chat.exists(conn, id)? {
        return Ok(None);
    }
    let lines = conn
        .prepare("SELECT role, text FROM chat_messages WHERE chat_id = ?1 ORDER BY seq")?
        .query_map([id], |row| {
            Ok(ChatLine {
                from_user: row.get::<_, String>(0)? == "user",
                text: row.get(1)?,
            })
        })?
        // A message that can't be read fails the read, as loading the chat did.
        .collect::<rusqlite::Result<_>>()?;
    Ok(Some(lines))
}

/// The dictation's text; `None` when it doesn't exist.
pub fn read_dictation_text(conn: &Connection, id: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row("SELECT text FROM dictations WHERE id = ?1", [id], |row| row.get(0))
        .optional()?)
}

/// Every meeting, chat (with messages), document or dictation id, newest first: what a rebuild indexes.
pub fn list_source_ids(conn: &Connection, owner: ItemKind) -> Result<Vec<String>> {
    let sql = match owner {
        ItemKind::Meeting => "SELECT id FROM meetings ORDER BY created_at DESC".to_string(),
        ItemKind::Chat => "SELECT c.id FROM chats c WHERE EXISTS (SELECT 1 FROM chat_messages WHERE chat_id = c.id) ORDER BY last_message_at DESC".to_string(),
        ItemKind::File => format!("SELECT id FROM assets WHERE kind = 'file' AND {DOCUMENT} ORDER BY created_at DESC"),
        ItemKind::Dictation => "SELECT id FROM dictations ORDER BY created_at DESC".to_string(),
    };
    Ok(conn
        .prepare(&sql)?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

/// A document the index reads (a kept or attached file of a readable type), or none when it is gone.
pub fn get_file_source(conn: &Connection, id: &str) -> Result<Option<FileSource>> {
    let sql = format!(
        "SELECT path, {FILE_NAME}, COALESCE(json_extract(meta, '$.mediaType'), ''), COALESCE(json_extract(meta, '$.pictures'), 0)
         FROM assets WHERE id = ?1 AND kind = 'file' AND {DOCUMENT}"
    );
    Ok(conn
        .query_row(&sql, [id], |row| {
            Ok(FileSource {
                path: row.get(0)?,
                name: row.get(1)?,
                media_type: row.get(2)?,
                pictures: row.get(3)?,
            })
        })
        .optional()?)
}

/// The next picture piece to embed, of a file still pending, in the order pieces were saved.
pub fn find_next_picture(conn: &Connection) -> Result<Option<PictureTask>> {
    Ok(conn
        .query_row(
            "SELECT c.id, c.owner_id, a.path, c.page FROM chunks c
             JOIN assets a ON a.id = c.owner_id
             JOIN index_state s ON s.owner_kind = 'file' AND s.owner_id = c.owner_id AND s.state = 'pending'
             WHERE c.owner_kind = 'file' AND c.chunk_type = ?1
               AND NOT EXISTS (SELECT 1 FROM vec_chunks v WHERE v.chunk_id = c.id)
             ORDER BY c.id LIMIT 1",
            [PICTURE_PIECE],
            |row| {
                Ok(PictureTask {
                    chunk_id: row.get(0)?,
                    file_id: row.get(1)?,
                    path: row.get(2)?,
                    page: row.get(3)?,
                })
            },
        )
        .optional()?)
}

/// Saves a file piece's vector (a picture's, embedded on its own).
pub fn save_file_vector(conn: &Connection, chunk_id: i64, embedding: &[f32]) -> Result<()> {
    put_vector(conn, ItemKind::File, chunk_id, embedding)
}

/// Removes one piece (its keyword entry and vector follow by trigger).
pub fn drop_piece(conn: &Connection, chunk_id: i64) -> Result<()> {
    conn.execute("DELETE FROM chunks WHERE id = ?1", [chunk_id])?;
    Ok(())
}

/// How many of an owner's pieces have no vector yet.
pub fn count_missing_vectors(conn: &Connection, owner: ItemKind, owner_id: &str) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM chunks c WHERE c.owner_kind = ?1 AND c.owner_id = ?2
           AND NOT EXISTS (SELECT 1 FROM vec_chunks v WHERE v.chunk_id = c.id)",
        [owner.index_kind(), owner_id],
        |row| row.get(0),
    )?)
}

/// The id of the file at this app-data path (what the model and the apps know a document by); `None` when it is gone.
pub fn find_file_id(conn: &Connection, path: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT id FROM assets WHERE path = ?1 AND kind = 'file'",
            [path],
            |row| row.get(0),
        )
        .optional()?)
}

// ── Search ──

/// The ids of the files at `paths` (a chat's attachments).
fn list_files_at(conn: &Connection, paths: &[String]) -> Result<Vec<String>> {
    let json = serde_json::to_string(paths)?;
    Ok(conn
        .prepare("SELECT id FROM assets WHERE kind = 'file' AND path IN (SELECT value FROM json_each(?1))")?
        .query_map([json], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

/// Documents' passages matching `query`, by meaning and words, best first with their pages, in `paths` or the library.
pub fn search_files(
    conn: &Connection,
    query: &str,
    embedding: Option<&[f32]>,
    limit: usize,
    paths: Option<&[String]>,
) -> Result<Vec<FileHit>> {
    let ids = paths.map(|paths| list_files_at(conn, paths)).transpose()?;
    if ids.as_ref().is_some_and(Vec::is_empty) {
        return Ok(Vec::new());
    }
    let q = SearchQuery {
        within: ids.as_deref(),
        library: ids.is_none(),
        // A page found by its text and its picture counts once: fetch twice the passages, keep `limit` after.
        ..SearchQuery::owners(ItemKind::File.index_kind(), query, embedding, limit * 2)
    };
    let hits = hybrid_search(conn, &q)?;
    let mut file = conn.prepare(&format!("SELECT path, {FILE_NAME} FROM assets WHERE id = ?1"))?;
    let mut page_text = conn.prepare(
        "SELECT chunk_text FROM chunks WHERE owner_kind = 'file' AND owner_id = ?1 AND page IS ?2 AND chunk_type <> ?3
         ORDER BY chunk_index LIMIT 1",
    )?;
    let mut out = Vec::with_capacity(hits.len());
    // A page found both by its text and by its picture is one passage, kept where it ranks best.
    let mut seen = std::collections::HashSet::new();
    for hit in hits {
        let found: Option<(String, String)> = file
            .query_row([&hit.owner_id], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?;
        if let Some((path, name)) = found {
            // A page found by its picture reads as the page's text (its label when the page has none).
            let chunk_text = if hit.chunk_type == PICTURE_PIECE {
                page_text
                    .query_row(rusqlite::params![hit.owner_id, hit.page, PICTURE_PIECE], |row| {
                        row.get(0)
                    })
                    .optional()?
                    .unwrap_or(hit.chunk_text)
            } else {
                hit.chunk_text
            };
            if !seen.insert((hit.owner_id.clone(), chunk_text.clone())) {
                continue;
            }
            out.push(FileHit {
                path,
                name,
                chunk_text,
                page: hit.page,
                score: hit.score,
                similarity: hit.similarity,
            });
        }
    }
    out.truncate(limit);
    Ok(out)
}

/// Meeting pieces matching `query` (by meaning when `embedding` is given, by words always), best first: the best piece of
/// each meeting, or every matching piece within `meeting_ids` when given. One connection: the ranking and the titles agree.
pub fn search_meetings(
    conn: &Connection,
    query: &str,
    embedding: Option<&[f32]>,
    limit: usize,
    meeting_ids: Option<&[String]>,
) -> Result<Vec<SearchHit>> {
    let q = SearchQuery {
        within: meeting_ids,
        ..SearchQuery::owners(ItemKind::Meeting.index_kind(), query, embedding, limit)
    };
    let hits = hybrid_search(conn, &q)?;
    add_titles(
        conn,
        hits,
        "SELECT title, created_at FROM meetings WHERE id = ?1",
        |hit, (title, at)| SearchHit {
            meeting_id: hit.owner_id,
            meeting_title: title,
            chunk_text: hit.chunk_text,
            chunk_type: hit.chunk_type,
            score: hit.score,
            created_at: at,
        },
    )
}

/// Chat pieces matching `query`, the best piece of each chat, best first.
pub fn search_chats(
    conn: &Connection,
    query: &str,
    embedding: Option<&[f32]>,
    limit: usize,
) -> Result<Vec<ChatSearchHit>> {
    let q = SearchQuery::owners(ItemKind::Chat.index_kind(), query, embedding, limit);
    let hits = hybrid_search(conn, &q)?;
    add_titles(
        conn,
        hits,
        "SELECT title, last_message_at FROM chats WHERE id = ?1",
        |hit, (title, at)| ChatSearchHit {
            chat_id: hit.owner_id,
            chat_title: title,
            chunk_text: hit.chunk_text,
            chunk_type: hit.chunk_type,
            score: hit.score,
            last_message_at: at,
        },
    )
}

/// Each hit with its owner's title and time (`sql` reads them by id), in order; an owner gone meanwhile is left out.
fn add_titles<T>(
    conn: &Connection,
    hits: Vec<ChunkHit>,
    sql: &str,
    hit: impl Fn(ChunkHit, (String, i64)) -> T,
) -> Result<Vec<T>> {
    let mut stmt = conn.prepare(sql)?;
    let mut out = Vec::with_capacity(hits.len());
    for h in hits {
        let owner: Option<(String, i64)> = stmt
            .query_row([&h.owner_id], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?;
        if let Some(owner) = owner {
            out.push(hit(h, owner));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::testing::{axis_vector, insert_meeting, open_test_store};
    use crate::store::schema::DEFAULT_DIM;

    #[test]
    fn a_summary_is_searched_as_its_overview_then_every_line_it_lists() {
        let data = r#"{"keyDiscussionPoints":["Budget"],"actionItems":[{"text":"Send the brief","owner":"Ana"}],"nextSteps":[]}"#;
        let text = build_summary_text("We met.", data);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "We met.");
        for line in ["Budget", "Send the brief", "Ana"] {
            assert!(lines.contains(&line), "{line} is searchable");
        }
        assert_eq!(build_summary_text("Only this.", "not json"), "Only this.");
    }

    #[test]
    fn a_document_search_finds_passages_by_meaning_with_their_pages_in_the_library_or_one_attachment() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                conn.execute_batch(
                    "INSERT INTO assets (id, kind, path, meta, created_at, kept) VALUES
                         ('lib', 'file', 'assets/lib.pdf', '{\"name\":\"Q3 pricing.pdf\",\"mediaType\":\"application/pdf\"}', 0, 1),
                         ('att', 'file', 'assets/att.pdf', '{\"name\":\"Draft.pdf\",\"mediaType\":\"application/pdf\"}', 0, 0);",
                )
                .unwrap();
                let page = |index: i32, page: i32, text: &str, axis: usize| ChunkData {
                    chunk_index: index,
                    chunk_text: text.into(),
                    chunk_type: "page".into(),
                    embedding: Some(axis_vector(axis, axis + 1, 0.1)),
                    start_pos: None,
                    end_pos: None,
                    page: Some(page),
                };
                let tx = conn.unchecked_transaction().unwrap();
                save_chunks(
                    &tx,
                    ItemKind::File,
                    "lib",
                    &[page(0, 1, "Contents", 9), page(1, 3, "Priya leads the rollout", 0)],
                )
                .unwrap();
                save_chunks(&tx, ItemKind::File, "att", &[page(0, 1, "Who runs the launch in the draft", 0)]).unwrap();
                tx.commit().unwrap();
                let question = axis_vector(0, 1, 0.2);

                let library = search_files(conn, "who runs it", Some(&question), 5, None).unwrap();
                assert_eq!(
                    library.iter().map(|h| (h.name.as_str(), h.page)).collect::<Vec<_>>(),
                    vec![("Q3 pricing.pdf", Some(3)), ("Q3 pricing.pdf", Some(1))],
                    "the close page first, the far one after; the attachment isn't in the library"
                );
                let attached =
                    search_files(conn, "who runs it", Some(&question), 5, Some(&["assets/att.pdf".into()])).unwrap();
                assert_eq!(attached.iter().map(|h| h.name.as_str()).collect::<Vec<_>>(), vec!["Draft.pdf"]);
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn a_page_found_by_its_picture_reads_as_its_text_and_its_label_is_never_a_keyword_match() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                conn.execute(
                    "INSERT INTO assets (id, kind, path, meta, created_at, kept) VALUES
                         ('deck', 'file', 'assets/deck.pdf', '{\"name\":\"Deck.pdf\",\"mediaType\":\"application/pdf\"}', 0, 1)",
                    [],
                )
                .unwrap();
                let piece = |index: i32, kind: &str, text: &str, axis: usize| ChunkData {
                    chunk_index: index,
                    chunk_text: text.into(),
                    chunk_type: kind.into(),
                    embedding: Some(axis_vector(axis, axis + 1, 0.1)),
                    start_pos: None,
                    end_pos: None,
                    page: Some(2),
                };
                save_pieces(
                    conn,
                    ItemKind::File,
                    "deck",
                    &[piece(0, "page", "Revenue by quarter", 9), piece(1, PICTURE_PIECE, "Deck.pdf · page 2", 0)],
                )
                .unwrap();

                let by_picture = search_files(conn, "rising bars", Some(&axis_vector(0, 1, 0.2)), 5, None).unwrap();
                assert_eq!(
                    by_picture.iter().map(|h| (h.chunk_text.as_str(), h.page)).next(),
                    Some(("Revenue by quarter", Some(2)))
                );
                assert!(search_files(conn, "page", None, 5, None).unwrap().is_empty());
                Ok(())
            })
            .unwrap();
    }

    fn piece(text: &str) -> ChunkData {
        ChunkData {
            chunk_index: 0,
            chunk_text: text.into(),
            chunk_type: "transcript".into(),
            embedding: None,
            start_pos: None,
            end_pos: None,
            page: None,
        }
    }

    #[test]
    fn a_search_within_meetings_finds_their_words_only() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                let others: Vec<String> = (0..8).map(|n| format!("other{n}")).collect();
                for id in ["m1", "m2", "m3"].into_iter().chain(others.iter().map(String::as_str)) {
                    insert_meeting(conn, id, "ready");
                }
                let tx = conn.unchecked_transaction().unwrap();
                save_chunks(&tx, ItemKind::Meeting, "m1", &[piece("the quarterly budget review")]).unwrap();
                save_chunks(&tx, ItemKind::Meeting, "m2", &[piece("budget for the offsite")]).unwrap();
                save_chunks(&tx, ItemKind::Meeting, "m3", &[piece("budget numbers again")]).unwrap();
                // talk without the word, so it is a word worth matching
                for id in &others {
                    save_chunks(&tx, ItemKind::Meeting, id, &[piece("hiring plans and the roadmap")]).unwrap();
                }
                tx.commit().unwrap();
                let within = |ids: &[&str]| {
                    let ids: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
                    let q = SearchQuery {
                        within: Some(&ids),
                        ..SearchQuery::owners("meeting", "budget", None, 5)
                    };
                    let mut found: Vec<String> = hybrid_search(conn, &q)
                        .unwrap()
                        .into_iter()
                        .map(|hit| hit.owner_id)
                        .collect();
                    found.sort();
                    found
                };
                assert_eq!(within(&["m1"]), vec!["m1"]);
                assert_eq!(within(&["m1", "m2"]), vec!["m1", "m2"]);
                Ok(())
            })
            .unwrap();
    }

    fn stretch(text: &str) -> ChunkData {
        ChunkData {
            chunk_index: 99,
            ..piece(text)
        }
    }

    fn chunk_texts(conn: &Connection, meeting_id: &str) -> Vec<(i32, String)> {
        let mut stmt = conn
            .prepare("SELECT chunk_index, chunk_text FROM chunks WHERE owner_kind = 'meeting' AND owner_id = ?1 ORDER BY chunk_index")
            .unwrap();
        stmt.query_map([meeting_id], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    #[test]
    fn appending_keeps_earlier_chunks_numbers_after_them_and_is_searchable_at_once() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                insert_meeting(conn, "m1", "recording");
                append_chunks(conn, "m1", &[stretch("budget for the launch")]).unwrap();
                append_chunks(conn, "m1", &[stretch("ship on friday"), stretch("hire two engineers")]).unwrap();
                assert_eq!(
                    chunk_texts(conn, "m1"),
                    vec![
                        (0, "budget for the launch".into()),
                        (1, "ship on friday".into()),
                        (2, "hire two engineers".into())
                    ]
                );
                let found: i64 = conn
                    .query_row(
                        "SELECT count(*) FROM chunks_fts WHERE chunks_fts MATCH 'budget'",
                        [],
                        |row| row.get(0),
                    )
                    .unwrap();
                assert_eq!(found, 1);
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn a_search_limited_to_one_meeting_finds_its_chunks_however_close_other_meetings_are() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                insert_meeting(conn, "this", "recording");
                insert_meeting(conn, "other", "recording");
                let dim = DEFAULT_DIM as usize;
                let query: Vec<f32> = (0..dim).map(|i| if i == 0 { 1.0 } else { 0.0 }).collect();
                let near = |text: &str| ChunkData {
                    embedding: Some(query.clone()),
                    ..stretch(text)
                };
                let mine = ChunkData {
                    embedding: Some((0..dim).map(|i| if i == 1 { 1.0 } else { 0.0 }).collect()),
                    ..stretch("budget talk")
                };
                append_chunks(conn, "this", &[mine]).unwrap();
                append_chunks(
                    conn,
                    "other",
                    &(0..40).map(|_| near("other meeting")).collect::<Vec<_>>(),
                )
                .unwrap();
                let within = vec!["this".to_string()];
                let q = SearchQuery {
                    within: Some(&within),
                    ..SearchQuery::owners("meeting", "", Some(&query), 3)
                };
                let hits = hybrid_search(conn, &q).unwrap();
                assert_eq!(hits.first().map(|h| h.chunk_text.as_str()), Some("budget talk"));
                assert!(hits.iter().all(|h| h.owner_id == "this"));
                Ok(())
            })
            .unwrap();
    }

    fn turn(index: i32, text: &str, embedded: bool) -> ChunkData {
        ChunkData {
            chunk_index: index,
            chunk_text: text.into(),
            chunk_type: "turn".into(),
            embedding: embedded.then(|| vec![0.5; DEFAULT_DIM as usize]),
            start_pos: None,
            end_pos: None,
            page: None,
        }
    }

    #[test]
    fn a_meetings_pieces_keep_their_vectors_and_follow_their_positions() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                insert_meeting(conn, "m1", "ready");
                let piece = |index: i32, text: &str, embedded: bool, start: i32| ChunkData {
                    start_pos: Some(start),
                    end_pos: Some(start + 10),
                    ..turn(index, text, embedded)
                };
                let save = |pieces: &[ChunkData]| save_pieces(conn, ItemKind::Meeting, "m1", pieces).unwrap();
                save(&[piece(0, "title", true, 0), piece(1, "transcript", true, 0)]);
                save(&[
                    piece(0, "title", false, 0),
                    piece(1, "transcript", false, 5),
                    piece(2, "notes", true, 0),
                ]);
                let mut embedded = list_embedded_texts(conn, ItemKind::Meeting, "m1").unwrap();
                embedded.sort();
                assert_eq!(
                    embedded,
                    vec!["notes", "title", "transcript"],
                    "a note edit embeds the notes piece only"
                );
                let start: i32 = conn
                    .query_row(
                        "SELECT start_pos FROM chunks WHERE owner_kind = 'meeting' AND owner_id = 'm1' AND chunk_index = 1",
                        [],
                        |r| r.get(0),
                    )
                    .unwrap();
                assert_eq!(start, 5, "an unchanged piece still takes its new position");
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn a_chats_search_turns_keep_their_vectors_unless_they_change() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                conn.execute_batch(
                    "INSERT INTO chats (id, title, created_at, last_message_at) VALUES ('c1', 'Chat', 1, 1);
                     INSERT INTO chat_messages (id, chat_id, seq, role, text, created_at) VALUES ('a', 'c1', 0, 'user', 'hi', 1);",
                )
                .unwrap();
                let save = |turns: &[ChunkData]| save_pieces(conn, ItemKind::Chat, "c1", turns).unwrap();
                let embedded = || {
                    let mut t = list_embedded_texts(conn, ItemKind::Chat, "c1").unwrap();
                    t.sort();
                    t
                };

                save(&[turn(0, "one", true), turn(1, "two", true)]);
                save(&[turn(0, "one", false), turn(1, "two", false), turn(2, "three", true)]);
                assert_eq!(
                    embedded(),
                    vec!["one", "three", "two"],
                    "unchanged turns keep their vectors; only the new one was sent"
                );

                save(&[turn(0, "one", false), turn(1, "two, edited", false)]);
                assert_eq!(
                    embedded(),
                    vec!["one"],
                    "a changed turn loses its old vector and the turn past the end is gone"
                );
                let count: i64 = conn
                    .query_row(
                        "SELECT COUNT(*) FROM chunks WHERE owner_kind = 'chat' AND owner_id = 'c1'",
                        [],
                        |r| r.get(0),
                    )
                    .unwrap();
                assert_eq!(count, 2);
                Ok(())
            })
            .unwrap();
    }
}
