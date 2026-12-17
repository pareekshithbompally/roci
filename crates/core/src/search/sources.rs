//! Knowledge sources (meetings, chats, files you gave the app): each one's index state (pending until every piece has a
//! vector, ready, or failed and why), so the indexer knows what is left to do without scanning the index; and the sources
//! about the same thing as one, by meaning (the mean of its pieces' vectors against everyone else's), worked out when
//! asked, never stored.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use super::hybrid::encode_vector;
use crate::Result;
use crate::library::assets::{DOCUMENT, FILE_NAME, is_plain_text};
use crate::sessions::items::ItemCursor;
use crate::sessions::items::ItemKind;
use crate::store::schema::PICTURE_PIECE;

/// Where indexing a source stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceState {
    Pending,
    Ready,
    Failed,
}

impl SourceState {
    /// Its stored name, as `index_state.state` and `Event::SourceIndexed` carry it.
    pub const fn as_str(self) -> &'static str {
        match self {
            SourceState::Pending => "pending",
            SourceState::Ready => "ready",
            SourceState::Failed => "failed",
        }
    }

    fn from_stored(stored: &str) -> Self {
        match stored {
            "ready" => SourceState::Ready,
            "failed" => SourceState::Failed,
            _ => SourceState::Pending,
        }
    }
}

/// How far a source got, and by which indexer version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexState {
    pub version: i64,
    pub state: SourceState,
}

impl IndexState {
    /// Read whole by this indexer: nothing is left to do.
    pub fn is_done(self, version: i64) -> bool {
        self.version == version && self.state == SourceState::Ready
    }
}

/// One source's state as the apps show it (Indexing… / Ready / Couldn't read).
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct SourceStatus {
    pub owner_id: String,
    pub state: SourceState,
    pub error: Option<String>,
}

/// A source about the same thing as another, best first.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct RelatedSource {
    /// `meeting`, `chat` or `file`.
    pub kind: String,
    pub id: String,
    pub title: String,
    /// Cosine similarity of its closest piece to the source, 0–1.
    pub score: f64,
    pub at: i64,
}

/// The kinds a related source can be, searched one partition at a time.
pub const RELATED_KINDS: [ItemKind; 3] = [ItemKind::Meeting, ItemKind::Chat, ItemKind::File];
/// Pieces each kind's nearest-vector search returns before they're grouped by owner.
const NEIGHBOURS: i64 = 64;

/// How far indexing the source got, by which indexer version; `None` before its first.
pub fn get_index_state(conn: &Connection, owner: ItemKind, id: &str) -> Result<Option<IndexState>> {
    Ok(conn
        .query_row(
            "SELECT version, state FROM index_state WHERE owner_kind = ?1 AND owner_id = ?2",
            [owner.index_kind(), id],
            |row| {
                Ok(IndexState {
                    version: row.get(0)?,
                    state: SourceState::from_stored(&row.get::<_, String>(1)?),
                })
            },
        )
        .optional()?)
}

/// Records how indexing a source went; nothing for a source deleted meanwhile (its delete took its state).
pub fn set_index_state(
    conn: &Connection,
    owner: ItemKind,
    id: &str,
    version: i64,
    state: SourceState,
    error: Option<&str>,
    now_ms: i64,
) -> Result<()> {
    if !owner.exists(conn, id)? {
        return Ok(());
    }
    conn.execute(
        "INSERT INTO index_state (owner_kind, owner_id, version, state, error, attempted_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (owner_kind, owner_id) DO UPDATE SET
             version = excluded.version, state = excluded.state, error = excluded.error, attempted_at = excluded.attempted_at",
        rusqlite::params![owner.index_kind(), id, version, state.as_str(), error, now_ms],
    )?;
    Ok(())
}

/// Sources to read at launch: documents never read by this indexer version (new, or read by an older one; one that failed
/// at this version is settled: a file never changes), dictations never indexed (kept before they were searched), and any
/// source with pieces but no state (indexed before states).
pub fn list_unindexed_sources(conn: &Connection, version: i64) -> Result<Vec<(ItemKind, String)>> {
    let sql = format!(
        "SELECT 'file', a.id FROM assets a
             LEFT JOIN index_state s ON s.owner_kind = 'file' AND s.owner_id = a.id
             WHERE a.kind = 'file' AND {DOCUMENT} AND (s.owner_id IS NULL OR s.version != ?1)
         UNION
         SELECT 'dictation', d.id FROM dictations d
             WHERE NOT EXISTS (SELECT 1 FROM index_state s WHERE s.owner_kind = 'dictation' AND s.owner_id = d.id)
         UNION
         SELECT DISTINCT c.owner_kind, c.owner_id FROM chunks c
             WHERE NOT EXISTS (SELECT 1 FROM index_state s WHERE s.owner_kind = c.owner_kind AND s.owner_id = c.owner_id)"
    );
    read_sources(conn, &sql, [version])
}

/// Sources the indexer may have missed (its event receiver lagged): every meeting, chat, document and dictation whose index
/// state isn't ready, or that changed after it was last indexed (`updated_at` / `last_message_at` / `created_at` newer than
/// the state's `attempted_at`). A document that failed stays failed until a newer indexer (`list_unindexed_sources`).
pub fn list_stale_sources(conn: &Connection) -> Result<Vec<(ItemKind, String)>> {
    let sql = format!(
        "SELECT 'meeting', m.id FROM meetings m
             LEFT JOIN index_state s ON s.owner_kind = 'meeting' AND s.owner_id = m.id
             WHERE s.owner_id IS NULL OR s.state != 'ready' OR m.updated_at > s.attempted_at
         UNION
         SELECT 'chat', c.id FROM chats c
             LEFT JOIN index_state s ON s.owner_kind = 'chat' AND s.owner_id = c.id
             WHERE s.owner_id IS NULL OR s.state != 'ready' OR c.last_message_at > s.attempted_at
         UNION
         SELECT 'file', a.id FROM assets a
             LEFT JOIN index_state s ON s.owner_kind = 'file' AND s.owner_id = a.id
             WHERE a.kind = 'file' AND {DOCUMENT} AND (s.owner_id IS NULL OR s.state = 'pending' OR a.created_at > s.attempted_at)
         UNION
         SELECT 'dictation', d.id FROM dictations d
             LEFT JOIN index_state s ON s.owner_kind = 'dictation' AND s.owner_id = d.id
             WHERE s.owner_id IS NULL OR s.state != 'ready' OR d.created_at > s.attempted_at"
    );
    read_sources(conn, &sql, [])
}

/// Sources whose pieces are searchable by words but some still lack a vector (the model was missing or busy).
pub fn list_pending_sources(conn: &Connection) -> Result<Vec<(ItemKind, String)>> {
    read_sources(
        conn,
        "SELECT owner_kind, owner_id FROM index_state WHERE state = 'pending'",
        [],
    )
}

/// `(owner_kind, owner_id)` rows as sources, a kind no source has left out.
fn read_sources(conn: &Connection, sql: &str, params: impl rusqlite::Params) -> Result<Vec<(ItemKind, String)>> {
    let rows = conn
        .prepare(sql)?
        .query_map(params, |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(kind, id)| ItemKind::from_index_kind(&kind).map(|k| (k, id)))
        .collect())
}

/// Every source of `kind` with an index state (Indexing… / Ready / Couldn't read).
pub fn list_index_states(conn: &Connection, kind: ItemKind) -> Result<Vec<SourceStatus>> {
    Ok(conn
        .prepare("SELECT owner_id, state, error FROM index_state WHERE owner_kind = ?1")?
        .query_map([kind.index_kind()], |row| {
            Ok(SourceStatus {
                owner_id: row.get(0)?,
                state: SourceState::from_stored(&row.get::<_, String>(1)?),
                error: row.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

/// A file kept in Knowledge as its screen lists it: what it is, and how far its indexing got (none: the index doesn't read
/// its kind).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct KnowledgeFile {
    pub id: String,
    pub path: String,
    pub name: String,
    pub media_type: String,
    /// An answer saved as a note.
    pub is_note: bool,
    /// Read as it is written (text, JSON), not converted.
    pub is_text: bool,
    /// A PDF's pages, once it is read.
    pub pages: Option<i64>,
    pub added_at: i64,
    pub state: Option<SourceState>,
    pub error: Option<String>,
    /// Its pages (or the image) are also searched as pictures.
    pub pictures: bool,
    /// Its picture pieces, and how many have a vector (Indexing pictures… done of total).
    pub pictures_total: i64,
    pub pictures_done: i64,
}

/// Which kept files Knowledge shows: all of them, the documents you added, or the answers saved as notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KnowledgeShow {
    #[default]
    All,
    Documents,
    Notes,
}

impl KnowledgeShow {
    /// The note flag its files have; None: any.
    fn note(self) -> Option<bool> {
        match self {
            KnowledgeShow::All => None,
            KnowledgeShow::Documents => Some(false),
            KnowledgeShow::Notes => Some(true),
        }
    }
}

/// A kept file's row as Knowledge reads it (`a`: the asset, `s`: its index state).
const KNOWLEDGE_ROW: &str = "SELECT a.id, a.path, a.name, a.media_type, a.note, a.created_at, s.state, s.error,
        (SELECT MAX(c.page) FROM chunks c WHERE c.owner_kind = 'file' AND c.owner_id = a.id), a.pictures,
        a.pictures_total,
        (SELECT COUNT(*) FROM chunks c JOIN vec_chunks v ON v.chunk_id = c.id
           WHERE c.owner_kind = 'file' AND c.owner_id = a.id AND v.picture = 1)
     FROM knowledge a LEFT JOIN index_state s ON s.owner_kind = 'file' AND s.owner_id = a.id";
/// `query` over the files (`knowledge`): the kept ones, or with `any` a chat's own too; name, type and note flag read
/// out of `meta`.
fn knowledge_sql(query: &str, any: bool) -> String {
    let kept = if any { "" } else { "AND kept = 1" };
    format!(
        "WITH knowledge AS (
            SELECT id, path, created_at, {FILE_NAME} AS name, COALESCE(json_extract(meta, '$.mediaType'), '') AS media_type,
                   COALESCE(json_extract(meta, '$.note'), 0) AS note, COALESCE(json_extract(meta, '$.pictures'), 0) AS pictures,
                   (SELECT COUNT(*) FROM chunks c
                    WHERE c.owner_kind = 'file' AND c.owner_id = assets.id AND c.chunk_type = '{PICTURE_PIECE}') AS pictures_total
            FROM assets WHERE kind = 'file' {kept})
         {query}"
    )
}

fn read_knowledge_file(row: &rusqlite::Row) -> rusqlite::Result<KnowledgeFile> {
    let media_type: String = row.get(3)?;
    Ok(KnowledgeFile {
        id: row.get(0)?,
        path: row.get(1)?,
        name: row.get(2)?,
        is_text: is_plain_text(&media_type),
        media_type,
        is_note: row.get(4)?,
        added_at: row.get(5)?,
        state: row.get::<_, Option<String>>(6)?.map(|s| SourceState::from_stored(&s)),
        error: row.get(7)?,
        pages: row.get(8)?,
        pictures: row.get(9)?,
        pictures_total: row.get(10)?,
        pictures_done: row.get(11)?,
    })
}

/// One page of the files kept in Knowledge that `show` picks, newest first, after `before` (the last of the page before).
pub fn list_knowledge(
    conn: &Connection,
    show: KnowledgeShow,
    before: Option<&ItemCursor>,
    limit: u32,
) -> Result<Vec<KnowledgeFile>> {
    let (at, id) = before.map_or((i64::MAX, String::new()), |c| (c.at, c.id.clone()));
    let sql = knowledge_sql(
        &format!(
        "{KNOWLEDGE_ROW} WHERE (?1 IS NULL OR a.note = ?1) AND (a.created_at < ?2 OR (a.created_at = ?2 AND a.id < ?3))
         ORDER BY a.created_at DESC, a.id DESC LIMIT ?4"
    ),
        false,
    );
    Ok(conn
        .prepare(&sql)?
        .query_map(rusqlite::params![show.note(), at, id, limit], read_knowledge_file)?
        .collect::<rusqlite::Result<_>>()?)
}

/// How many files `show` picks (Knowledge's "24 files").
pub fn count_knowledge(conn: &Connection, show: KnowledgeShow) -> Result<i64> {
    Ok(conn.query_row(
        &knowledge_sql("SELECT COUNT(*) FROM knowledge WHERE ?1 IS NULL OR note = ?1", false),
        [show.note()],
        |row| row.get(0),
    )?)
}

/// The file at `path`, kept in Knowledge or a chat's own (its page, its index state), however old; None when it's gone.
pub fn get_knowledge_file(conn: &Connection, path: &str) -> Result<Option<KnowledgeFile>> {
    Ok(conn
        .query_row(
            &knowledge_sql(&format!("{KNOWLEDGE_ROW} WHERE a.path = ?1"), true),
            [path],
            read_knowledge_file,
        )
        .optional()?)
}

/// The kept files with these ids that `show` picks, in `ids`' order (a search's hits as rows).
pub fn list_knowledge_files(conn: &Connection, show: KnowledgeShow, ids: &[String]) -> Result<Vec<KnowledgeFile>> {
    let sql = knowledge_sql(
        &format!("{KNOWLEDGE_ROW} WHERE a.id IN (SELECT value FROM json_each(?1)) AND (?2 IS NULL OR a.note = ?2)"),
        false,
    );
    let mut found: HashMap<String, KnowledgeFile> = conn
        .prepare(&sql)?
        .query_map(
            rusqlite::params![serde_json::to_string(ids)?, show.note()],
            read_knowledge_file,
        )?
        .map(|file| file.map(|file| (file.id.clone(), file)))
        .collect::<rusqlite::Result<_>>()?;
    Ok(ids.iter().filter_map(|id| found.remove(id)).collect())
}

/// The mean of the source's piece vectors, made unit length; none when it has no vectors yet.
fn compute_source_vector(conn: &Connection, owner: ItemKind, id: &str) -> Result<Option<Vec<f32>>> {
    let blobs: Vec<Vec<u8>> = conn
        .prepare(
            "SELECT v.embedding FROM chunks c JOIN vec_chunks v ON v.chunk_id = c.id
             WHERE c.owner_kind = ?1 AND c.owner_id = ?2 AND v.picture = 0",
        )?
        .query_map([owner.index_kind(), id], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let vectors: Vec<Vec<f32>> = blobs
        .iter()
        .map(|blob| blob.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect())
        .collect();
    let Some(first) = vectors.first() else {
        return Ok(None);
    };
    let mut mean = vec![0.0f32; first.len()];
    for vector in &vectors {
        mean.iter_mut().zip(vector).for_each(|(m, v)| *m += v);
    }
    let norm = mean.iter().map(|m| m * m).sum::<f32>().sqrt();
    Ok((norm > 0.0).then(|| mean.into_iter().map(|m| m / norm).collect()))
}

/// Each owner of `kind` nearest to `vector` with its best cosine similarity (vectors are unit length, so cos = 1 − d²/2):
/// `source` itself left out, and only library documents among files, both inside the nearest-neighbour search.
fn find_nearest_owners(
    conn: &Connection,
    kind: ItemKind,
    vector: &[f32],
    source: &str,
) -> Result<HashMap<String, f64>> {
    let library = if kind == ItemKind::File { "AND kept = 1" } else { "" };
    let sql = format!(
        "SELECT owner_id, distance FROM vec_chunks
         WHERE embedding MATCH ?1 AND k = ?2 AND owner_kind = ?3 AND owner_id != ?4 AND picture = 0 {library}"
    );
    let rows: Vec<(String, f64)> = conn
        .prepare(&sql)?
        .query_map(
            rusqlite::params![encode_vector(vector), NEIGHBOURS, kind.index_kind(), source],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?
        .collect::<rusqlite::Result<_>>()?;
    let mut best: HashMap<String, f64> = HashMap::new();
    for (owner_id, distance) in rows {
        let score = 1.0 - distance * distance / 2.0;
        let kept = best.entry(owner_id).or_insert(score);
        *kept = kept.max(score);
    }
    Ok(best)
}

/// A related source's title and time, by kind; none when it is gone.
pub fn get_source_title(conn: &Connection, kind: ItemKind, id: &str) -> Result<Option<(String, i64)>> {
    let file_sql;
    let sql = match kind {
        ItemKind::Meeting => "SELECT title, created_at FROM meetings WHERE id = ?1",
        ItemKind::Chat => "SELECT title, last_message_at FROM chats WHERE id = ?1",
        ItemKind::File => {
            file_sql = format!("SELECT {FILE_NAME}, created_at FROM assets WHERE id = ?1 AND kept = 1");
            &file_sql
        }
        ItemKind::Dictation => "SELECT '', created_at FROM dictations WHERE id = ?1",
    };
    Ok(conn
        .query_row(sql, [id], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?)
}

/// The sources of `kinds` about the same thing as this one (itself left out), at least `min_score` alike, best first, at most `limit`.
pub fn list_related_sources(
    conn: &Connection,
    owner: ItemKind,
    id: &str,
    kinds: &[ItemKind],
    min_score: f64,
    limit: usize,
) -> Result<Vec<RelatedSource>> {
    let Some(vector) = compute_source_vector(conn, owner, id)? else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    for &kind in kinds {
        for (other, score) in find_nearest_owners(conn, kind, &vector, id)? {
            if score < min_score {
                continue;
            }
            if let Some((title, at)) = get_source_title(conn, kind, &other)? {
                found.push(RelatedSource {
                    kind: kind.index_kind().into(),
                    id: other,
                    title,
                    score,
                    at,
                });
            }
        }
    }
    found.sort_by(|a, b| b.score.total_cmp(&a.score));
    found.truncate(limit);
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::index::{ChunkData, save_pieces};
    use crate::search::testing::{axis_vector as vector, open_test_store};

    fn piece(text: &str, embedding: Vec<f32>) -> ChunkData {
        ChunkData {
            chunk_index: 0,
            chunk_text: text.into(),
            chunk_type: "page".into(),
            embedding: Some(embedding),
            start_pos: None,
            end_pos: None,
            page: Some(1),
        }
    }

    fn seed(conn: &Connection) {
        conn.execute_batch(
            "INSERT INTO meetings (id, title, created_at, updated_at) VALUES ('m1', 'Acme renewal prep', 5, 5);
             INSERT INTO chats (id, title, created_at, last_message_at) VALUES ('c1', 'Lunch plans', 6, 6);
             INSERT INTO assets (id, kind, path, meta, created_at, kept)
                 VALUES ('f1', 'file', 'assets/f1.pdf', '{\"name\":\"Q3 pricing.pdf\",\"mediaType\":\"application/pdf\"}', 7, 1);",
        )
        .unwrap();
        save_pieces(
            conn,
            ItemKind::File,
            "f1",
            &[piece("Pricing tiers for Q3", vector(0, 1, 0.1))],
        )
        .unwrap();
        save_pieces(
            conn,
            ItemKind::Meeting,
            "m1",
            &[piece("Acme wants SSO in Team pricing", vector(0, 2, 0.3))],
        )
        .unwrap();
        save_pieces(
            conn,
            ItemKind::Chat,
            "c1",
            &[piece("Where shall we eat", vector(5, 6, 0.1))],
        )
        .unwrap();
    }

    #[test]
    fn a_document_finds_what_is_about_the_same_thing_and_not_itself_or_what_is_not() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                seed(conn);
                let related = list_related_sources(conn, ItemKind::File, "f1", &RELATED_KINDS, 0.5, 5).unwrap();
                assert_eq!(
                    related
                        .iter()
                        .map(|r| (r.kind.as_str(), r.title.as_str()))
                        .collect::<Vec<_>>(),
                    vec![("meeting", "Acme renewal prep")]
                );
                assert!(related[0].score > 0.9);
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn launch_reads_documents_new_to_this_indexer_and_sources_indexed_before_states() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                seed(conn);
                let mut first = list_unindexed_sources(conn, 1).unwrap();
                first.sort();
                assert_eq!(
                    first,
                    vec![
                        (ItemKind::Meeting, "m1".to_string()),
                        (ItemKind::Chat, "c1".to_string()),
                        (ItemKind::File, "f1".to_string())
                    ]
                );
                for (kind, id) in [(ItemKind::Meeting, "m1"), (ItemKind::Chat, "c1")] {
                    set_index_state(conn, kind, id, 1, SourceState::Ready, None, 0).unwrap();
                }
                set_index_state(conn, ItemKind::File, "f1", 1, SourceState::Failed, Some("No text in it"), 0).unwrap();
                assert!(
                    list_unindexed_sources(conn, 1).unwrap().is_empty(),
                    "a failed file is settled at its version"
                );
                assert_eq!(
                    list_unindexed_sources(conn, 2).unwrap(),
                    vec![(ItemKind::File, "f1".to_string())],
                    "a newer indexer reads it again"
                );
                conn.execute(
                    "INSERT INTO assets (id, kind, path, meta, created_at) VALUES ('snd', 'file', 'assets/a.m4a', '{\"mediaType\":\"audio/mp4\"}', 0)",
                    [],
                )
                .unwrap();
                assert!(
                    list_unindexed_sources(conn, 2).unwrap().iter().all(|(_, id)| id != "snd"),
                    "a sound is no document"
                );
                Ok(())
            })
            .unwrap();
    }

    /// Knowledge pages through Rust: Show picks documents or notes, a page resumes after its cursor, the count follows
    /// Show, a file is found by path, and a search's hits come back as rows in the search's order.
    #[test]
    fn knowledge_pages_by_show_and_cursor() {
        let conn = crate::meetings::open_test_db();
        conn.execute_batch(
            r#"INSERT INTO assets (id, kind, path, meta, created_at, kept) VALUES
                 ('d1', 'file', 'assets/a.pdf', '{"name":"a.pdf","mediaType":"application/pdf"}', 3, 1),
                 ('n1', 'file', 'assets/n.md', '{"name":"n.md","mediaType":"text/markdown","note":true}', 2, 1),
                 ('d2', 'file', 'assets/b.pdf', '{"name":"b.pdf","mediaType":"application/pdf"}', 1, 1),
                 ('x', 'file', 'assets/x.png', '{}', 4, 0);"#,
        )
        .unwrap();
        let ids = |files: Vec<KnowledgeFile>| files.into_iter().map(|f| f.id).collect::<Vec<_>>();

        assert_eq!(
            ids(list_knowledge(&conn, KnowledgeShow::All, None, 10).unwrap()),
            ["d1", "n1", "d2"]
        );
        assert_eq!(
            ids(list_knowledge(&conn, KnowledgeShow::Notes, None, 10).unwrap()),
            ["n1"]
        );
        let first = list_knowledge(&conn, KnowledgeShow::Documents, None, 1).unwrap();
        let cursor = ItemCursor {
            at: first[0].added_at,
            id: first[0].id.clone(),
        };
        assert_eq!(
            ids(list_knowledge(&conn, KnowledgeShow::Documents, Some(&cursor), 10).unwrap()),
            ["d2"]
        );
        assert_eq!(count_knowledge(&conn, KnowledgeShow::Documents).unwrap(), 2);
        assert_eq!(
            get_knowledge_file(&conn, "assets/n.md").unwrap().map(|f| f.name),
            Some("n.md".into())
        );
        assert!(
            get_knowledge_file(&conn, "assets/x.png").unwrap().is_some(),
            "a chat's own file is found by path too"
        );
        let hits = ["d2".to_string(), "x".into(), "d1".into()];
        assert_eq!(
            ids(list_knowledge_files(&conn, KnowledgeShow::All, &hits).unwrap()),
            ["d2", "d1"],
            "kept only, in order"
        );
    }

    #[test]
    fn pending_sources_are_found_without_reading_the_index() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                seed(conn);
                set_index_state(conn, ItemKind::Chat, "c1", 1, SourceState::Pending, None, 0).unwrap();
                assert_eq!(
                    list_pending_sources(conn).unwrap(),
                    vec![(ItemKind::Chat, "c1".to_string())]
                );
                set_index_state(conn, ItemKind::Chat, "gone", 1, SourceState::Ready, None, 0).unwrap();
                assert!(
                    get_index_state(conn, ItemKind::Chat, "gone").unwrap().is_none(),
                    "a source deleted meanwhile gets no state"
                );
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn a_long_document_still_finds_others_and_never_itself() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                seed(conn);
                let own: Vec<ChunkData> = (0..80)
                    .map(|i| ChunkData {
                        chunk_index: i,
                        ..piece(&format!("Pricing page {i}"), vector(0, 1, 0.1))
                    })
                    .collect();
                save_pieces(conn, ItemKind::File, "f1", &own).unwrap();
                let related = list_related_sources(conn, ItemKind::File, "f1", &RELATED_KINDS, 0.5, 5).unwrap();
                assert_eq!(related.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), vec!["m1"]);
                Ok(())
            })
            .unwrap();
    }
}
