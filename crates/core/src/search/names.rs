//! Finding things by their names: meetings, chats, Knowledge files and entities, the closest name first.

use std::cmp::Reverse;

use rusqlite::{Connection, OptionalExtension};

use super::TextRange;
use super::sources::get_knowledge_file;
use super::text_search::find_term_ranges;
use crate::Result;
use crate::knowledge::{EntityId, find_hit, list_known_names, normalize_name};
use crate::library::assets::FILE_NAME;
use crate::sessions::items::listed_chat;

/// What a name belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NameKind {
    Meeting,
    Chat,
    /// A file kept in Knowledge.
    File,
    /// A person, organization or project.
    Entity,
}

/// How close a name is to the words typed, closest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Closeness {
    Whole,
    Start,
    WordStart,
    Inside,
}

/// Where a name comes among others: the closest, then the shortest, then the newest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct NameRank {
    closeness: Closeness,
    chars: usize,
    at: Reverse<i64>,
}

/// A name that holds the words typed, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameMatch {
    pub rank: NameRank,
    pub ranges: Vec<TextRange>,
}

/// Something found by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameHit {
    pub kind: NameKind,
    /// Its id; a file's app path.
    pub id: String,
    pub name: String,
    /// What sort it is: an entity's type, a file's media type; empty for the rest.
    pub sort: String,
    /// The meeting's or file's creation, the chat's last message, the entity's last change, Unix ms.
    pub at: i64,
    pub matched: NameMatch,
}

/// `name` against `words` (any case); None when it doesn't hold them. With no words every name matches, the newest first.
pub fn match_name(name: &str, words: &str, at: i64) -> Option<NameMatch> {
    let words = normalize_name(words);
    let at = Reverse(at);
    if words.is_empty() {
        let rank = NameRank {
            closeness: Closeness::Inside,
            chars: 0,
            at,
        };
        return Some(NameMatch {
            rank,
            ranges: Vec::new(),
        });
    }
    let ranges = find_term_ranges(name, &[words]);
    let closeness = ranges.iter().map(|range| measure_closeness(name, *range)).min()?;
    let chars = name.chars().count();
    Some(NameMatch {
        rank: NameRank { closeness, chars, at },
        ranges,
    })
}

fn measure_closeness(name: &str, range: TextRange) -> Closeness {
    let before = name[..range.start].chars().next_back();
    match before {
        None if range.end == name.len() => Closeness::Whole,
        None => Closeness::Start,
        Some(c) if !c.is_alphanumeric() => Closeness::WordStart,
        Some(_) => Closeness::Inside,
    }
}

/// Everything of `kinds` whose name holds `words`, best first; an entity is found by its other names too.
pub fn find_names(conn: &Connection, words: &str, kinds: &[NameKind]) -> Result<Vec<NameHit>> {
    let mut hits = Vec::new();
    for kind in kinds {
        hits.extend(match kind {
            NameKind::Entity => find_entity_names(conn, words)?,
            _ => find_titles(conn, words, *kind)?,
        });
    }
    hits.sort_by(|a, b| (a.matched.rank, a.kind, &a.id).cmp(&(b.matched.rank, b.kind, &b.id)));
    Ok(hits)
}

/// What an id names now: its name, and its sort as a `NameHit` has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownName {
    pub name: String,
    pub sort: String,
}

/// The name of the `kind` with this id (a merged entity's id finds the one it became); None when it is gone.
pub fn read_name(conn: &Connection, kind: NameKind, id: &str) -> Result<Option<KnownName>> {
    let name_only = |name| KnownName {
        name,
        sort: String::new(),
    };
    Ok(match kind {
        NameKind::Meeting => read_title(conn, "SELECT title FROM meetings WHERE id = ?1", id)?.map(name_only),
        NameKind::Chat => read_title(conn, "SELECT title FROM chats WHERE id = ?1", id)?.map(name_only),
        NameKind::File => get_knowledge_file(conn, id)?.map(|file| KnownName {
            name: file.name,
            sort: file.media_type,
        }),
        NameKind::Entity => find_hit(conn, &EntityId(id.to_owned()))?.map(|entity| KnownName {
            name: entity.name,
            sort: entity.entity_type,
        }),
    })
}

fn read_title(conn: &Connection, sql: &str, id: &str) -> Result<Option<String>> {
    Ok(conn.query_row(sql, [id], |row| row.get(0)).optional()?)
}

/// Read whole and matched here: SQLite compares only plain letters without case.
fn find_titles(conn: &Connection, words: &str, kind: NameKind) -> Result<Vec<NameHit>> {
    let sql = match kind {
        NameKind::Meeting => "SELECT id, title, '', created_at FROM meetings".to_owned(),
        NameKind::Chat => format!(
            "SELECT c.id, c.title, '', c.last_message_at FROM chats c WHERE {}",
            listed_chat()
        ),
        NameKind::File => format!(
            "SELECT path, {FILE_NAME}, COALESCE(json_extract(meta, '$.mediaType'), ''), created_at
             FROM assets WHERE kind = 'file' AND kept = 1"
        ),
        NameKind::Entity => return Ok(Vec::new()),
    };
    let mut stmt = conn.prepare_cached(&sql)?;
    let mut rows = stmt.query([])?;
    let mut hits = Vec::new();
    while let Some(row) = rows.next()? {
        let (name, at): (String, i64) = (row.get(1)?, row.get(3)?);
        let Some(matched) = match_name(&name, words, at) else {
            continue;
        };
        hits.push(NameHit {
            kind,
            id: row.get(0)?,
            name,
            sort: row.get(2)?,
            at,
            matched,
        });
    }
    Ok(hits)
}

fn find_entity_names(conn: &Connection, words: &str) -> Result<Vec<NameHit>> {
    let known = list_known_names(conn)?.into_iter();
    Ok(known
        .filter_map(|entity| {
            let own = match_name(&entity.name, words, entity.updated_at);
            // Found by another name, its own has nothing to mark.
            let by_other = || {
                let others = entity.other_names.iter();
                let rank = others
                    .filter_map(|name| match_name(name, words, entity.updated_at))
                    .map(|m| m.rank)
                    .min()?;
                Some(NameMatch {
                    rank,
                    ranges: Vec::new(),
                })
            };
            Some(NameHit {
                kind: NameKind::Entity,
                matched: own.or_else(by_other)?,
                id: entity.id.0,
                name: entity.name,
                sort: entity.kind,
                at: entity.updated_at,
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::testing::open_test_store;

    fn find(conn: &Connection, words: &str) -> Vec<String> {
        let kinds = [NameKind::Meeting, NameKind::Chat, NameKind::File];
        find_names(conn, words, &kinds)
            .unwrap()
            .into_iter()
            .map(|hit| hit.name)
            .collect()
    }

    #[test]
    fn the_closest_name_comes_first_then_the_shortest_then_the_newest() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                conn.execute_batch(
                    "INSERT INTO meetings (id, title, created_at, updated_at) VALUES
                 ('m1', 'Atlas', 1, 1), ('m2', 'Atlas kickoff', 90, 90), ('m3', 'The Atlas plan', 80, 80),
                 ('m4', 'Preatlas', 99, 99), ('m5', 'Atlas kickofg', 95, 95), ('m6', 'Über ÄTLAS', 50, 50);",
                )
                .unwrap();
                assert_eq!(
                    find(conn, "atlas"),
                    ["Atlas", "Atlas kickofg", "Atlas kickoff", "The Atlas plan", "Preatlas"]
                );
                assert_eq!(find(conn, " ätlas "), ["Über ÄTLAS"]);
                assert_eq!(find(conn, "")[..2], ["Preatlas", "Atlas kickofg"]);
                assert!(find(conn, "zebra").is_empty());
                Ok(())
            })
            .unwrap();
    }
}
