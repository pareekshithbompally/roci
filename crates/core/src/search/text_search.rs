//! The in-app search by words over meetings, chats, dictations and Knowledge files (⌘K, the Dictations and Knowledge lists): one hit per source, newest
//! first, paged by an opaque cursor, each with its matched words as byte ranges; no embeddings. Not macOS Spotlight.

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::library::assets::FILE_NAME;
use crate::sessions::items::{ItemCursor, ItemKind};
use crate::{Error, Result};

/// What a hit is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchKind {
    Meeting,
    Chat,
    Dictation,
    /// A file kept in Knowledge.
    File,
}

impl SearchKind {
    /// Every kind search covers.
    pub const ALL: [SearchKind; 4] = [
        SearchKind::Meeting,
        SearchKind::Chat,
        SearchKind::Dictation,
        SearchKind::File,
    ];

    /// The search index's owner kind for it.
    const fn item_kind(self) -> ItemKind {
        match self {
            SearchKind::Meeting => ItemKind::Meeting,
            SearchKind::Chat => ItemKind::Chat,
            SearchKind::Dictation => ItemKind::Dictation,
            SearchKind::File => ItemKind::File,
        }
    }

    /// The kind an `owner_kind` names; none for anything else.
    fn from_index_kind(kind: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.item_kind().index_kind() == kind)
    }

    /// Its matches as `(kind, id, title, at)` rows: every title word in the title, or the words in its indexed text.
    fn build_select(self) -> String {
        let kind = self.item_kind().index_kind();
        let content = format!(
            "SELECT c.owner_id FROM chunks_fts JOIN chunks c ON c.id = chunks_fts.rowid
             WHERE chunks_fts MATCH ?1 AND c.owner_kind = '{kind}'"
        );
        let titled = |table: &str, at: &str| {
            format!(
                "SELECT '{kind}' AS kind, s.id AS id, s.title AS title, s.{at} AS at FROM {table} s
                 WHERE NOT EXISTS (SELECT 1 FROM json_each(?2) t WHERE s.title NOT LIKE '%' || t.value || '%')
                    OR s.id IN ({content})"
            )
        };
        match self {
            SearchKind::Meeting => titled("meetings", "created_at"),
            SearchKind::Chat => titled("chats", "last_message_at"),
            SearchKind::Dictation => format!(
                "SELECT '{kind}' AS kind, s.id AS id, '' AS title, s.created_at AS at FROM dictations s
                 WHERE s.id IN ({content})"
            ),
            SearchKind::File => titled(
                &format!("(SELECT id, {FILE_NAME} AS title, created_at FROM assets WHERE kind = 'file' AND kept = 1)"),
                "created_at",
            ),
        }
    }
}

/// Where matched words sit in a text: UTF-8 byte offsets, `start` inclusive, `end` exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct TextRange {
    pub start: usize,
    pub end: usize,
}

/// One source that matched.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct TextHit {
    pub kind: SearchKind,
    pub id: String,
    /// The meeting's or chat's title, or the file's name; empty for a dictation (it has none).
    pub title: String,
    /// The best matching passage of its text; empty when only its title matched.
    pub excerpt: String,
    /// The meeting's creation, the chat's last message, or the dictation's or file's creation, Unix ms.
    pub at: i64,
    /// The matched words in `excerpt`.
    pub ranges: Vec<TextRange>,
    /// The matched words in `title`.
    pub title_ranges: Vec<TextRange>,
}

/// One page of hits, and the opaque cursor of the next (none at the end).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct SearchPage {
    pub hits: Vec<TextHit>,
    pub next: Option<String>,
}

/// What to search: the words, the kinds (all when empty), where to start (a page's `next`) and how many.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SearchParams {
    pub query: String,
    pub kinds: Vec<SearchKind>,
    pub cursor: Option<String>,
    pub limit: u32,
}

/// Fewest hits a page asks for.
const MIN_LIMIT: u32 = 1;
/// snippet() window, in tokens: about three sentences.
const SNIPPET_TOKENS: i32 = 32;
/// What snippet() puts where it cuts the text.
const ELLIPSIS: &str = "…";
/// Private-use characters snippet() puts around each matched word; taken out (as ranges) before anything leaves.
const MARK_START: char = '\u{E000}';
const MARK_END: char = '\u{E001}';
/// Between a search cursor's kind and id, inside its `ItemCursor` id.
const KIND_SEPARATOR: char = ':';
/// Why a search cursor is refused.
const BAD_CURSOR: &str = "The search cursor isn't one this search gave";

/// The next page of sources matching every word of `params.query` (the last as a prefix, for search-as-you-type), newest
/// first; equal times ordered by kind, then id. Nothing for a query with no words.
pub fn search_text(conn: &Connection, params: &SearchParams) -> Result<SearchPage> {
    let terms = extract_search_terms(&params.query);
    let words = build_fts_words(&terms);
    if words.is_empty() {
        return Ok(SearchPage {
            hits: Vec::new(),
            next: None,
        });
    }
    let mut kinds = if params.kinds.is_empty() {
        SearchKind::ALL.to_vec()
    } else {
        params.kinds.clone()
    };
    kinds.sort();
    kinds.dedup();
    let after = params.cursor.as_deref().map(parse_cursor).transpose()?;
    let limit = params.limit.max(MIN_LIMIT);
    let union = kinds
        .iter()
        .map(|kind| kind.build_select())
        .collect::<Vec<_>>()
        .join(" UNION ALL ");
    let sql = format!(
        "SELECT kind, id, title, at FROM ({union})
         WHERE ?3 IS NULL OR (at, kind, id) < (?3, ?4, ?5)
         ORDER BY at DESC, kind DESC, id DESC LIMIT ?6"
    );
    let (at, kind, id) = match &after {
        Some((at, kind, id)) => (Some(*at), kind.item_kind().index_kind(), id.as_str()),
        None => (None, "", ""),
    };
    let rows: Vec<(String, String, String, i64)> = conn
        .prepare(&sql)?
        .query_map(
            rusqlite::params![
                words,
                serde_json::to_string(&terms)?,
                at,
                kind,
                id,
                i64::from(limit) + 1
            ],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )?
        .collect::<rusqlite::Result<_>>()?;
    let more = rows.len() > limit as usize;
    let mut hits = Vec::with_capacity(rows.len());
    for (kind, id, title, at) in rows.into_iter().take(limit as usize) {
        let Some(kind) = SearchKind::from_index_kind(&kind) else {
            continue;
        };
        let (excerpt, ranges) = read_excerpt(conn, kind, &id, &words)?.unwrap_or_default();
        let title_ranges = find_term_ranges(&title, &terms);
        hits.push(TextHit {
            kind,
            id,
            title,
            excerpt,
            at,
            ranges,
            title_ranges,
        });
    }
    let next = hits.last().filter(|_| more).map(make_cursor);
    Ok(SearchPage { hits, next })
}

/// The source's best matching passage with its matched words' ranges; none when no passage matches (a title match).
fn read_excerpt(
    conn: &Connection,
    kind: SearchKind,
    id: &str,
    words: &str,
) -> Result<Option<(String, Vec<TextRange>)>> {
    let marked: Option<String> = conn
        .query_row(
            "SELECT snippet(chunks_fts, 0, ?1, ?2, ?3, ?4) FROM chunks_fts JOIN chunks c ON c.id = chunks_fts.rowid
             WHERE chunks_fts MATCH ?5 AND c.owner_kind = ?6 AND c.owner_id = ?7
             ORDER BY rank LIMIT 1",
            rusqlite::params![
                MARK_START.to_string(),
                MARK_END.to_string(),
                ELLIPSIS,
                SNIPPET_TOKENS,
                words,
                kind.item_kind().index_kind(),
                id
            ],
            |row| row.get(0),
        )
        .optional()?;
    Ok(marked.map(|marked| take_marks(&marked)))
}

/// The text without snippet()'s marks, and the byte ranges they enclosed.
fn take_marks(marked: &str) -> (String, Vec<TextRange>) {
    let mut text = String::with_capacity(marked.len());
    let mut ranges = Vec::new();
    let mut open = None;
    for c in marked.chars() {
        match c {
            MARK_START => open = Some(text.len()),
            MARK_END => {
                if let Some(start) = open.take() {
                    ranges.push(TextRange { start, end: text.len() });
                }
            }
            _ => text.push(c),
        }
    }
    (text, ranges)
}

/// Where any of `terms` (lowercase) occurs in `text`, any case, as byte ranges in order, overlaps joined.
pub(crate) fn find_term_ranges(text: &str, terms: &[String]) -> Vec<TextRange> {
    let lowered: Vec<(char, TextRange)> = text
        .char_indices()
        .flat_map(|(start, c)| {
            let range = TextRange {
                start,
                end: start + c.len_utf8(),
            };
            c.to_lowercase().map(move |l| (l, range))
        })
        .collect();
    let mut found: Vec<TextRange> = Vec::new();
    for term in terms {
        let needle: Vec<char> = term.chars().collect();
        if needle.is_empty() || needle.len() > lowered.len() {
            continue;
        }
        for start in 0..=lowered.len() - needle.len() {
            let window = &lowered[start..start + needle.len()];
            if window.iter().map(|(c, _)| *c).eq(needle.iter().copied()) {
                found.push(TextRange {
                    start: window[0].1.start,
                    end: window[needle.len() - 1].1.end,
                });
            }
        }
    }
    found.sort();
    let mut joined: Vec<TextRange> = Vec::with_capacity(found.len());
    for range in found {
        match joined.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => joined.push(range),
        }
    }
    joined
}

/// The query's words, lowercase: letters, digits, `'` and `-` kept, each with at least one letter or digit.
fn extract_search_terms(query: &str) -> Vec<String> {
    query
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace() || *c == '\'' || *c == '-')
        .collect::<String>()
        .split_whitespace()
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .map(str::to_lowercase)
        .collect()
}

/// The FTS5 query for `terms`, the last as a prefix: ["billing", "int"] → `"billing" "int"*`; none → empty.
fn build_fts_words(terms: &[String]) -> String {
    let Some((last, rest)) = terms.split_last() else {
        return String::new();
    };
    rest.iter()
        .map(|w| format!("\"{w}\""))
        .chain([format!("\"{last}\"*")])
        .collect::<Vec<_>>()
        .join(" ")
}

/// The opaque cursor after `hit`.
fn make_cursor(hit: &TextHit) -> String {
    ItemCursor {
        at: hit.at,
        id: format!("{}{KIND_SEPARATOR}{}", hit.kind.item_kind().index_kind(), hit.id),
    }
    .to_token()
}

/// The time, kind and id a `make_cursor` cursor names; `InvalidInput` for anything else.
fn parse_cursor(token: &str) -> Result<(i64, SearchKind, String)> {
    let bad = || Error::InvalidInput(BAD_CURSOR.into());
    let cursor = ItemCursor::from_token(token).map_err(|_| bad())?;
    let (kind, id) = cursor.id.split_once(KIND_SEPARATOR).ok_or_else(bad)?;
    let kind = SearchKind::from_index_kind(kind).ok_or_else(bad)?;
    Ok((cursor.at, kind, id.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::index::MeetingText;
    use crate::search::index::save_pieces;
    use crate::search::pieces::{split_dictation, split_document, split_meeting};
    use crate::search::testing::open_test_store;

    /// A meeting, a chat and dictations, all indexed by their words; `at` is each one's time.
    fn seed(conn: &Connection) {
        conn.execute_batch(
            "INSERT INTO meetings (id, title, created_at, updated_at) VALUES ('m1', 'Revue für Zoë', 20, 20);
             INSERT INTO chats (id, title, created_at, last_message_at) VALUES ('c1', 'Launch budget', 20, 20);
             INSERT INTO dictations (id, text, created_at) VALUES
                 ('d1', 'Grüße an Zoë: wir shippen am Freitag.', 20),
                 ('d2', 'The launch budget moves to March.', 10),
                 ('d3', 'Call Zoë about the launch.', 30);",
        )
        .unwrap();
        let meeting = MeetingText {
            title: "Revue für Zoë".into(),
            transcript: "Zoë zeigt die Zahlen.".into(),
            ..Default::default()
        };
        save_pieces(conn, ItemKind::Meeting, "m1", &split_meeting(&meeting)).unwrap();
        for (id, text) in [
            ("d1", "Grüße an Zoë: wir shippen am Freitag."),
            ("d2", "The launch budget moves to March."),
            ("d3", "Call Zoë about the launch."),
        ] {
            save_pieces(conn, ItemKind::Dictation, id, &split_dictation(text)).unwrap();
        }
    }

    fn search(conn: &Connection, query: &str, cursor: Option<String>, limit: u32) -> SearchPage {
        let params = SearchParams {
            query: query.into(),
            cursor,
            limit,
            ..Default::default()
        };
        search_text(conn, &params).unwrap()
    }

    fn cut(text: &str, ranges: &[TextRange]) -> Vec<String> {
        ranges.iter().map(|r| text[r.start..r.end].to_string()).collect()
    }

    // S1 ranges land on the matched words, in non-ASCII text too, in the excerpt and the title.
    #[test]
    fn ranges_land_on_the_matched_words_in_non_ascii_text() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                seed(conn);
                let page = search(conn, "ZOË frei", None, 10);
                let d1 = page.hits.iter().find(|h| h.id == "d1").expect("d1 found");
                assert_eq!(d1.kind, SearchKind::Dictation);
                assert_eq!(cut(&d1.excerpt, &d1.ranges), ["Zoë", "Freitag"]);
                assert!(!d1.excerpt.contains(MARK_START) && !d1.excerpt.contains(MARK_END));
                let page = search(conn, "zoë", None, 10);
                let m1 = page.hits.iter().find(|h| h.id == "m1").expect("m1 found");
                assert_eq!(cut(&m1.title, &m1.title_ranges), ["Zoë"]);
                assert_eq!(cut(&m1.excerpt, &m1.ranges), ["Zoë"]);
                Ok(())
            })
            .unwrap();
    }

    // S2 pages join newest first with no gaps or repeats, equal times across kinds included.
    #[test]
    fn search_pages_join_with_no_gaps_or_repeats() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                seed(conn);
                let whole: Vec<String> = search(conn, "launch", None, 100)
                    .hits
                    .into_iter()
                    .map(|h| h.id)
                    .collect();
                assert_eq!(whole, ["d3", "c1", "d2"], "newest first; the chat by its title");
                let mut paged = Vec::new();
                let mut cursor = None;
                loop {
                    let page = search(conn, "launch", cursor, 1);
                    paged.extend(page.hits.into_iter().map(|h| h.id));
                    match page.next {
                        Some(next) => cursor = Some(next),
                        None => break,
                    }
                }
                assert_eq!(paged, whole);
                let all: Vec<String> = search(conn, "zo", None, 100).hits.into_iter().map(|h| h.id).collect();
                assert_eq!(all, ["d3", "m1", "d1"], "equal times ordered by kind then id");
                Ok(())
            })
            .unwrap();
    }

    // S4 an empty query returns nothing.
    #[test]
    fn an_empty_query_returns_nothing() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                seed(conn);
                for query in ["", "   ", "?! -"] {
                    let page = search(conn, query, None, 10);
                    assert!(page.hits.is_empty() && page.next.is_none(), "{query:?}");
                }
                Ok(())
            })
            .unwrap();
    }

    // S5 a Knowledge file is found by its name and by its words, with ranges on the match.
    #[test]
    fn a_file_is_found_by_its_name_and_by_its_words() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                conn.execute_batch(
                    "INSERT INTO assets (id, kind, path, meta, created_at, kept) VALUES
                         ('f1', 'file', 'assets/f1.md', '{\"name\":\"Meter pricing.md\"}', 10, 1);",
                )
                .unwrap();
                let pages = ["The tariff for Zoë rises in April.".to_string()];
                save_pieces(
                    conn,
                    ItemKind::File,
                    "f1",
                    &split_document("Meter pricing.md", &pages, "page"),
                )
                .unwrap();
                let files = |query: &str| {
                    let params = SearchParams {
                        query: query.into(),
                        kinds: vec![SearchKind::File],
                        limit: 10,
                        ..Default::default()
                    };
                    search_text(conn, &params).unwrap().hits
                };
                let by_name = files("pricing");
                assert_eq!(by_name.len(), 1);
                assert_eq!(by_name[0].kind, SearchKind::File);
                assert_eq!(by_name[0].title, "Meter pricing.md");
                assert_eq!(cut(&by_name[0].title, &by_name[0].title_ranges), ["pricing"]);
                let by_words = files("tarif");
                assert_eq!(by_words.len(), 1, "the last word as a prefix");
                assert_eq!(cut(&by_words[0].excerpt, &by_words[0].ranges), ["tariff"]);
                assert!(by_words[0].title_ranges.is_empty());
                Ok(())
            })
            .unwrap();
    }
}
