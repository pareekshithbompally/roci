//! Hybrid search over the one search index: keyword matches and nearest vectors, fused by rank in one query.

use std::collections::HashMap;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::sessions::items::ItemKind;
use crate::store::schema::DEFAULT_DIM;
use crate::{Error, Result};

/// A meeting piece as search returns it (the webview's `MeetingHit`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SearchHit {
    pub meeting_id: String,
    pub meeting_title: String,
    pub chunk_text: String,
    pub chunk_type: String,
    pub score: f64,
    pub created_at: i64,
}

/// A chat piece as search returns it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ChatSearchHit {
    pub chat_id: String,
    pub chat_title: String,
    pub chunk_text: String,
    pub chunk_type: String,
    pub score: f64,
    pub last_message_at: i64,
}

/// What to search: one kind of owner, the words, the query's vector, how many pieces to return.
pub struct SearchQuery<'a> {
    pub kind: &'a str,
    pub text: &'a str,
    pub embedding: Option<&'a [f32]>,
    pub limit: usize,
    pub within: Option<&'a [String]>,
    pub library: bool,
    /// Most pieces kept of each owner, best first; none keeps every matching piece.
    pub per_owner: Option<usize>,
}

impl<'a> SearchQuery<'a> {
    /// The best piece of each owner of `kind`.
    pub fn owners(kind: &'a str, text: &'a str, embedding: Option<&'a [f32]>, limit: usize) -> Self {
        Self {
            kind,
            text,
            embedding,
            limit,
            within: None,
            library: false,
            per_owner: Some(1),
        }
    }
}

/// One matching piece, best first.
#[derive(Debug, Clone)]
pub struct ChunkHit {
    pub owner_id: String,
    pub chunk_text: String,
    pub chunk_type: String,
    pub score: f64,
    /// The page it is on (a document's), when it has one.
    pub page: Option<i32>,
    /// How close in meaning it is to the query (cosine, 0–1), when the query has a vector and the piece one.
    pub similarity: Option<f64>,
}

/// RRF's smoothing constant (60 is the standard).
pub const RRF_K: f64 = 60.0;
/// BM25 cutoff (FTS5 ranks are negative, lower is better): a match near 0 only shares common words.
const BM25_MAX_RANK: f64 = -0.5;
/// Most owners one search returns (sqlite-vec's KNN takes at most 4096, after overfetch).
const MAX_LIMIT: usize = 1000;
/// Each leg fetches this many times the owners asked for, and at least `MIN_POOL`, so fusion has room to agree.
const OVERFETCH: usize = 3;
const MIN_POOL: usize = 50;
/// Words with nothing to match on (a question's "what is the"), left out of the keyword leg.
const FILLER_WORDS: &[&str] = &[
    "a", "about", "an", "and", "are", "as", "at", "be", "by", "can", "did", "do", "does", "for", "from", "has", "have",
    "how", "i", "in", "is", "it", "its", "me", "my", "of", "on", "or", "our", "so", "that", "the", "their", "there",
    "this", "to", "was", "we", "were", "what", "when", "where", "which", "who", "why", "will", "with", "you", "your",
];

/// Keyword leg: BM25 order within the owner kind (and owners, or the library), weak matches dropped.
fn build_keyword_leg(q: &SearchQuery) -> String {
    let library = if q.library {
        "AND EXISTS (SELECT 1 FROM assets a WHERE a.id = c.owner_id AND a.kept = 1)"
    } else {
        ""
    };
    format!(
        "SELECT f.rowid AS chunk_id, row_number() OVER (ORDER BY f.rank) AS rank
         FROM chunks_fts f JOIN chunks c ON c.id = f.rowid
         WHERE chunks_fts MATCH :words AND c.owner_kind = :kind AND f.rank <= :bm25_max
           AND (:within IS NULL OR c.owner_id IN (SELECT value FROM json_each(:within))) {library}
         ORDER BY f.rank LIMIT :fetch"
    )
}

/// Vector leg over text pieces or picture pieces: KNN in the kind's partition, or exact distance within some owners; no floor.
fn build_vector_leg(q: &SearchQuery, pictures: bool) -> String {
    let picture = i32::from(pictures);
    if q.within.is_some() {
        return format!(
            "SELECT v.chunk_id, row_number() OVER (ORDER BY vec_distance_l2(v.embedding, :vector)) AS rank
             FROM chunks c JOIN vec_chunks v ON v.chunk_id = c.id
             WHERE c.owner_kind = :kind AND c.owner_id IN (SELECT value FROM json_each(:within)) AND v.picture = {picture}
             ORDER BY vec_distance_l2(v.embedding, :vector) LIMIT :fetch"
        );
    }
    let library = if q.library { "AND kept = 1" } else { "" };
    format!(
        "SELECT chunk_id, row_number() OVER (ORDER BY distance) AS rank
         FROM vec_chunks
         WHERE embedding MATCH :vector AND k = :fetch AND owner_kind = :kind AND picture = {picture} {library}"
    )
}

/// The fused query: the legs given, each piece scored by Reciprocal Rank Fusion, best first.
fn build_fused_query(legs: &[String], with_vector: bool) -> String {
    let ctes: Vec<String> = legs
        .iter()
        .enumerate()
        .map(|(i, leg)| format!("leg{i} AS ({leg})"))
        .collect();
    let union: Vec<String> = (0..legs.len())
        .map(|i| format!("SELECT chunk_id, rank FROM leg{i}"))
        .collect();
    format!(
        "WITH {}
         SELECT c.owner_id, c.chunk_text, c.chunk_type, s.score, c.page, {similarity}
         FROM (SELECT chunk_id, SUM(1.0 / (:rrf_k + rank)) AS score FROM ({}) GROUP BY chunk_id) s
         JOIN chunks c ON c.id = s.chunk_id
         ORDER BY s.score DESC",
        ctes.join(",\n"),
        union.join(" UNION ALL "),
        similarity = if with_vector {
            "(SELECT 1.0 - vec_distance_cosine(v.embedding, :vector) FROM vec_chunks v WHERE v.chunk_id = c.id)"
        } else {
            "NULL"
        },
    )
}

/// The query's words, lower case: letters, digits, `'` and `-` kept, other marks split words ("Q3/Q4" is two). The one splitter.
pub fn split_query_words(query: &str) -> Vec<String> {
    query
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '\'' || c == '-' {
                c
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .map(str::to_lowercase)
        .collect()
}

/// A query's terms worth matching: its words, filler words left out.
pub(crate) fn read_query_terms(query: &str) -> Vec<String> {
    split_query_words(query)
        .into_iter()
        .filter(|w| !FILLER_WORDS.contains(&w.as_str()))
        .collect()
}

/// Each term quoted for FTS5, any of them matching: BM25 ranks a piece by how many of them it holds and how rare.
fn build_fts_words(query: &str) -> String {
    read_query_terms(query)
        .iter()
        .map(|w| format!("\"{w}\""))
        .collect::<Vec<_>>()
        .join(" OR ")
}

/// A vector as sqlite-vec stores it: little-endian f32s.
pub(crate) fn encode_vector(vector: &[f32]) -> Vec<u8> {
    vector.iter().flat_map(|f| f.to_le_bytes()).collect()
}

/// The matching pieces, best first, at most `per_owner` of each owner.
pub fn hybrid_search(conn: &Connection, q: &SearchQuery) -> Result<Vec<ChunkHit>> {
    if let Some(vector) = q.embedding
        && vector.len() != DEFAULT_DIM as usize
    {
        return Err(Error::InvalidInput(format!(
            "Embedding dimension mismatch: expected {}, got {}",
            DEFAULT_DIM,
            vector.len()
        )));
    }
    let words = build_fts_words(q.text);
    let mut legs = Vec::new();
    if !words.is_empty() {
        legs.push(build_keyword_leg(q));
    }
    if q.embedding.is_some() {
        legs.push(build_vector_leg(q, false));
        if q.kind == ItemKind::File.index_kind() {
            legs.push(build_vector_leg(q, true));
        }
    }
    if legs.is_empty() {
        return Ok(vec![]);
    }
    let sql = build_fused_query(&legs, q.embedding.is_some());
    let within = q.within.map(serde_json::to_string).transpose()?;
    let vector = q.embedding.map(encode_vector);
    let fetch = (q.limit.clamp(1, MAX_LIMIT) * OVERFETCH).max(MIN_POOL) as i64;
    let bm25_max = if q.embedding.is_some() { BM25_MAX_RANK } else { f64::MAX };
    let named: Vec<(&str, &dyn rusqlite::ToSql)> = vec![
        (":words", &words),
        (":kind", &q.kind),
        (":bm25_max", &bm25_max),
        (":within", &within),
        (":fetch", &fetch),
        (":vector", &vector),
        (":rrf_k", &RRF_K),
    ];
    let mut stmt = conn.prepare(&sql)?;
    // Only the parameters this query's legs use.
    let params: Vec<(&str, &dyn rusqlite::ToSql)> = named.into_iter().filter(|(name, _)| sql.contains(name)).collect();
    let rows = stmt.query_map(params.as_slice(), |row| {
        Ok(ChunkHit {
            owner_id: row.get(0)?,
            chunk_text: row.get(1)?,
            chunk_type: row.get(2)?,
            score: row.get(3)?,
            page: row.get(4)?,
            similarity: row.get(5)?,
        })
    })?;
    let ranked = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(keep_per_owner(ranked, q.per_owner, q.limit))
}

/// The first (best) `per_owner` pieces of each owner (all with none), up to `limit` pieces.
fn keep_per_owner(ranked: Vec<ChunkHit>, per_owner: Option<usize>, limit: usize) -> Vec<ChunkHit> {
    let mut kept: HashMap<String, usize> = HashMap::new();
    ranked
        .into_iter()
        .filter(|hit| {
            let count = kept.entry(hit.owner_id.clone()).or_default();
            *count += 1;
            per_owner.is_none_or(|most| *count <= most)
        })
        .take(limit)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::index::{ChunkData, save_chunks};
    use crate::search::testing::{axis_vector, open_test_store};
    use crate::sessions::items::ItemKind;

    fn piece(text: &str, embedding: Option<Vec<f32>>) -> ChunkData {
        ChunkData {
            chunk_index: 0,
            chunk_text: text.into(),
            chunk_type: "transcript".into(),
            embedding,
            start_pos: None,
            end_pos: None,
            page: None,
        }
    }

    fn save(conn: &Connection, kind: ItemKind, id: &str, text: &str, embedding: Option<Vec<f32>>) {
        let tx = conn.unchecked_transaction().unwrap();
        save_chunks(&tx, kind, id, &[piece(text, embedding)]).unwrap();
        tx.commit().unwrap();
    }

    fn rrf(ranks: &[i64]) -> f64 {
        ranks.iter().map(|rank| 1.0 / (RRF_K + *rank as f64)).sum()
    }

    /// Meetings with keyword-only, vector-only, matching and filler pieces, and a chat and files with the same words.
    fn seed(conn: &Connection) {
        let mut sql = String::new();
        let ids = ["both", "words", "meaning"]
            .into_iter()
            .map(String::from)
            .chain((0..20).map(|n| format!("f{n}")));
        for id in ids {
            sql.push_str(&format!(
                "INSERT INTO meetings (id, title, created_at, updated_at) VALUES ('{id}', 'Meeting {id}', 1, 1);"
            ));
        }
        sql.push_str(
            "INSERT INTO chats (id, title, created_at, last_message_at) VALUES ('chat', 'Budget chat', 2, 2);
             INSERT INTO assets (id, kind, path, meta, created_at, kept) VALUES
                 ('kept', 'file', 'assets/kept.pdf', '{\"name\":\"Kept.pdf\",\"mediaType\":\"application/pdf\"}', 3, 1),
                 ('loose', 'file', 'assets/loose.pdf', '{\"name\":\"Loose.pdf\",\"mediaType\":\"application/pdf\"}', 3, 0);",
        );
        conn.execute_batch(&sql).unwrap();
        let query = axis_vector(0, 1, 0.0);
        // Two keyword matches: "words" says it twice in two words, so BM25 ranks it first; "both" says it once in seven.
        save(conn, ItemKind::Meeting, "words", "budget budget", None);
        save(
            conn,
            ItemKind::Meeting,
            "both",
            "budget plan for the launch next week",
            Some(query.clone()),
        );
        save(
            conn,
            ItemKind::Meeting,
            "meaning",
            "quarterly forecast numbers",
            Some(axis_vector(0, 1, 0.5)),
        );
        for n in 0..20 {
            save(conn, ItemKind::Meeting, &format!("f{n}"), "hiring plans roadmap", None);
        }
        save(
            conn,
            ItemKind::Chat,
            "chat",
            "budget plan for the launch next week",
            Some(query.clone()),
        );
        save(
            conn,
            ItemKind::File,
            "kept",
            "budget plan for the launch next week",
            Some(query.clone()),
        );
        save(
            conn,
            ItemKind::File,
            "loose",
            "budget plan for the launch next week",
            Some(query),
        );
    }

    #[test]
    fn hybrid_search_fuses_keyword_and_vector_ranks_by_rrf() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                seed(conn);
                let query = axis_vector(0, 1, 0.0);
                let q = SearchQuery::owners("meeting", "budget", Some(&query), 10);
                let hits = hybrid_search(conn, &q).unwrap();
                let order: Vec<&str> = hits.iter().map(|h| h.owner_id.as_str()).collect();
                // both: keyword rank 2 + vector rank 1; words: keyword rank 1; meaning: vector rank 2.
                assert_eq!(order, vec!["both", "words", "meaning"]);
                let expected = [rrf(&[2, 1]), rrf(&[1]), rrf(&[2])];
                for (hit, want) in hits.iter().zip(expected) {
                    assert!(
                        (hit.score - want).abs() < 1e-9,
                        "{}: {} != {want}",
                        hit.owner_id,
                        hit.score
                    );
                }

                // Words only: BM25 order, no cutoff.
                let words = hybrid_search(conn, &SearchQuery::owners("meeting", "budget", None, 10)).unwrap();
                assert_eq!(
                    words.iter().map(|h| h.owner_id.as_str()).collect::<Vec<_>>(),
                    vec!["words", "both"]
                );
                assert!((words[0].score - rrf(&[1])).abs() < 1e-9);
                Ok(())
            })
            .unwrap();
    }

    // A meeting search shows the same share of each meeting, with or without dates.
    #[test]
    fn each_owner_keeps_at_most_its_share_of_pieces() {
        let hit = |owner: &str| ChunkHit {
            owner_id: owner.into(),
            chunk_text: String::new(),
            chunk_type: String::new(),
            score: 0.0,
            page: None,
            similarity: None,
        };
        let ranked = vec![hit("a"), hit("a"), hit("a"), hit("b")];
        let owners = |kept: Vec<ChunkHit>| kept.into_iter().map(|h| h.owner_id).collect::<Vec<_>>();
        assert_eq!(owners(keep_per_owner(ranked.clone(), Some(2), 10)), ["a", "a", "b"]);
        assert_eq!(owners(keep_per_owner(ranked, None, 3)), ["a", "a", "a"]);
    }

    #[test]
    fn hybrid_search_keeps_to_its_owners_kind_and_the_library() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                seed(conn);
                let query = axis_vector(0, 1, 0.0);
                let within = vec!["both".to_string(), "words".to_string()];
                let q = SearchQuery {
                    within: Some(&within),
                    ..SearchQuery::owners("meeting", "budget", Some(&query), 10)
                };
                let owners: Vec<String> = hybrid_search(conn, &q)
                    .unwrap()
                    .into_iter()
                    .map(|h| h.owner_id)
                    .collect();
                assert_eq!(
                    owners,
                    vec!["both", "words"],
                    "the meeting matched by meaning alone is outside"
                );

                let chats = hybrid_search(conn, &SearchQuery::owners("chat", "budget", Some(&query), 10)).unwrap();
                assert_eq!(
                    chats.iter().map(|h| h.owner_id.as_str()).collect::<Vec<_>>(),
                    vec!["chat"]
                );

                let files = hybrid_search(conn, &SearchQuery::owners("file", "budget", Some(&query), 10)).unwrap();
                assert_eq!(files.len(), 2, "both files, without the library filter");
                let library = SearchQuery {
                    library: true,
                    ..SearchQuery::owners("file", "budget", Some(&query), 10)
                };
                let kept: Vec<String> = hybrid_search(conn, &library)
                    .unwrap()
                    .into_iter()
                    .map(|h| h.owner_id)
                    .collect();
                assert_eq!(kept, vec!["kept"], "only the file kept in the library");
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn a_vector_of_the_wrong_size_is_refused() {
        let store = open_test_store();
        let error = store
            .write_now(|conn| hybrid_search(conn, &SearchQuery::owners("meeting", "x", Some(&[1.0, 0.0]), 5)))
            .unwrap_err();
        assert_eq!(error.code(), "invalid_input");
    }
}
