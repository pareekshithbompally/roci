//! Items: meetings and chats, read the same way. The sidebar, a screen's recent meetings, a picker's matches and the AI's
//! list tools all page through them newest first.

use rusqlite::Connection;
use rusqlite::types::Value;
use serde::{Deserialize, Serialize};

use crate::meetings::records::{MeetingRow, select_meeting_rows};
use crate::sessions::SessionId;
use crate::{Error, Result};

/// Where a page ends: its last item's time and id (newest first; equal times ordered by id).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ItemCursor {
    pub at: i64,
    pub id: String,
}

/// Between a cursor token's time and id.
const TOKEN_SEPARATOR: char = ':';
/// Why a cursor token is refused.
const BAD_TOKEN: &str = "The page cursor isn't one this list gave";

impl ItemCursor {
    /// The cursor as the opaque token a page's `next` carries.
    pub fn to_token(&self) -> String {
        format!("{}{TOKEN_SEPARATOR}{}", self.at, self.id)
    }

    /// The cursor a `to_token` token names; `InvalidInput` for anything else.
    pub fn from_token(token: &str) -> Result<Self> {
        let (at, id) = token
            .split_once(TOKEN_SEPARATOR)
            .ok_or_else(|| Error::InvalidInput(BAD_TOKEN.into()))?;
        let at = at.parse().map_err(|_| Error::InvalidInput(BAD_TOKEN.into()))?;
        Ok(Self { at, id: id.to_string() })
    }
}

/// One kind of item: a meeting (by when it was made) or a chat that has messages (by its last message); and, for the search
/// index only, a file you gave (kept in the Knowledge library, or a chat's attachment) and a dictation (no list here shows
/// either as an item).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Meeting,
    Chat,
    File,
    Dictation,
}

impl ItemKind {
    /// Every kind the search index holds.
    pub const ALL: [ItemKind; 4] = [ItemKind::Meeting, ItemKind::Chat, ItemKind::File, ItemKind::Dictation];

    /// The kind an `owner_kind` names; none for anything else.
    pub fn from_index_kind(kind: &str) -> Option<ItemKind> {
        Self::ALL.into_iter().find(|k| k.index_kind() == kind)
    }

    /// Its `owner_kind` in the search index.
    pub const fn index_kind(self) -> &'static str {
        match self {
            ItemKind::Meeting => "meeting",
            ItemKind::Chat => "chat",
            ItemKind::File => "file",
            ItemKind::Dictation => "dictation",
        }
    }

    /// Whether the item with this id is still there (an indexer that read it may write after it was deleted).
    pub fn exists(self, conn: &Connection, id: &str) -> Result<bool> {
        let sql = match self {
            ItemKind::Meeting => "SELECT EXISTS (SELECT 1 FROM meetings WHERE id = ?1)",
            ItemKind::Chat => "SELECT EXISTS (SELECT 1 FROM chats WHERE id = ?1)",
            ItemKind::File => "SELECT EXISTS (SELECT 1 FROM assets WHERE id = ?1 AND kind = 'file')",
            ItemKind::Dictation => "SELECT EXISTS (SELECT 1 FROM dictations WHERE id = ?1)",
        };
        Ok(conn.query_row(sql, [id], |row| row.get(0))?)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ChatIndexRow {
    pub id: SessionId,
    pub title: String,
    pub last_message_at: i64,
    pub message_count: i32,
}

/// One item as every list shows it: name, time and status only (no transcript, summary or messages).
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Item {
    Meeting(Box<MeetingRow>),
    Chat(ChatIndexRow),
}

impl Item {
    fn sort_key(&self) -> (i64, &str) {
        match self {
            Item::Meeting(m) => (m.created_at, m.id.as_str()),
            Item::Chat(c) => (c.last_message_at, c.id.as_str()),
        }
    }
}

/// Which items a read covers: both kinds, or one, inside an optional time window and with every word in the title.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ItemFilter {
    pub kind: Option<ItemKind>,
    /// Epoch ms, inclusive.
    pub since: Option<i64>,
    /// Epoch ms, exclusive.
    pub until: Option<i64>,
    /// Words the title must all contain (any case).
    pub words: Option<Vec<String>>,
    /// Meetings in one of these statuses (meetings only).
    pub statuses: Option<Vec<String>>,
    /// Meetings recorded from this calendar event (meetings only).
    pub calendar_event: Option<String>,
}

impl ItemFilter {
    fn wants(&self, kind: ItemKind) -> bool {
        let meetings_only = self.statuses.is_some() || self.calendar_event.is_some();
        self.kind.is_none_or(|k| k == kind) && !(meetings_only && kind == ItemKind::Chat)
    }

    /// `AND`-joined conditions over one table's time and title columns, numbered after the cursor (?1, ?2) and limit (?3).
    fn build_conditions(&self, time: &str, title: &str) -> (String, Vec<Value>) {
        let mut sql = String::new();
        let mut values = Vec::new();
        let mut add = |clause: String, value: Value| {
            values.push(value);
            sql.push_str(&format!(
                " AND {}",
                clause.replace('#', &format!("?{}", values.len() + 3))
            ));
        };
        if let Some(since) = self.since {
            add(format!("{time} >= #"), Value::Integer(since));
        }
        if let Some(until) = self.until {
            add(format!("{time} < #"), Value::Integer(until));
        }
        for word in self.words.iter().flatten().map(|w| w.trim()).filter(|w| !w.is_empty()) {
            add(
                format!("{title} LIKE '%' || # || '%' ESCAPE '!'"),
                Value::Text(escape_like(word)),
            );
        }
        if let Some(statuses) = &self.statuses {
            add(
                "m.status IN (SELECT value FROM json_each(#))".into(),
                Value::Text(serde_json::to_string(statuses).unwrap_or_default()),
            );
        }
        if let Some(event) = &self.calendar_event {
            add("m.calendar_event_id = #".into(), Value::Text(event.clone()));
        }
        (sql, values)
    }
}

/// A word as a LIKE pattern matches it literally: its `%`, `_` and the escape mark `!` are escaped with `!`.
fn escape_like(word: &str) -> String {
    word.replace('!', "!!").replace('%', "!%").replace('_', "!_")
}

/// Chat list rows (no messages) for a query tail over `chats c`; a row that can't be read fails the read.
fn select_chat_rows(conn: &Connection, tail: &str, params: impl rusqlite::Params) -> Result<Vec<ChatIndexRow>> {
    Ok(conn
        .prepare(&format!(
            "SELECT c.id, c.title, c.last_message_at,
                    (SELECT COUNT(*) FROM chat_messages WHERE chat_id = c.id) AS message_count
             FROM chats c {tail}"
        ))?
        .query_map(params, |row| {
            Ok(ChatIndexRow {
                id: row.get(0)?,
                title: row.get(1)?,
                last_message_at: row.get(2)?,
                message_count: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

/// The next `limit` items after `before` (from the newest when none) that `filter` covers, meetings and chats merged by time.
pub fn list_items(
    conn: &Connection,
    before: Option<&ItemCursor>,
    limit: u32,
    filter: &ItemFilter,
) -> Result<Vec<Item>> {
    let (at, id) = before.map_or((Value::Null, Value::Text(String::new())), |c| {
        (Value::Integer(c.at), Value::Text(c.id.clone()))
    });
    let base = [at, id, Value::Integer(i64::from(limit))];
    let mut items = Vec::new();
    if filter.wants(ItemKind::Meeting) {
        let (extra, values) = filter.build_conditions("m.created_at", "m.title");
        let tail = format!(
            "WHERE (?1 IS NULL OR m.created_at < ?1 OR (m.created_at = ?1 AND m.id < ?2)){extra}
             ORDER BY m.created_at DESC, m.id DESC LIMIT ?3"
        );
        let params: Vec<Value> = base.iter().cloned().chain(values).collect();
        items.extend(
            select_meeting_rows(conn, &tail, rusqlite::params_from_iter(params))?
                .into_iter()
                .map(|row| Item::Meeting(Box::new(row))),
        );
    }
    if filter.wants(ItemKind::Chat) {
        let (extra, values) = filter.build_conditions("c.last_message_at", "c.title");
        let tail = format!(
            "WHERE EXISTS (SELECT 1 FROM chat_messages WHERE chat_id = c.id)
               AND (?1 IS NULL OR c.last_message_at < ?1 OR (c.last_message_at = ?1 AND c.id < ?2)){extra}
             ORDER BY c.last_message_at DESC, c.id DESC LIMIT ?3"
        );
        let params: Vec<Value> = base.iter().cloned().chain(values).collect();
        items.extend(
            select_chat_rows(conn, &tail, rusqlite::params_from_iter(params))?
                .into_iter()
                .map(Item::Chat),
        );
    }
    items.sort_by(|a, b| b.sort_key().cmp(&a.sort_key()));
    items.truncate(limit as usize);
    Ok(items)
}

/// These items by id (one kind), in no particular order; an id that no longer exists is left out.
pub fn get_items(conn: &Connection, kind: ItemKind, ids: &[String]) -> Result<Vec<Item>> {
    let ids_json = serde_json::to_string(ids)?;
    Ok(match kind {
        ItemKind::Meeting => select_meeting_rows(conn, "WHERE m.id IN (SELECT value FROM json_each(?1))", [ids_json])?
            .into_iter()
            .map(|row| Item::Meeting(Box::new(row)))
            .collect(),
        ItemKind::Chat => select_chat_rows(conn, "WHERE c.id IN (SELECT value FROM json_each(?1))", [ids_json])?
            .into_iter()
            .map(Item::Chat)
            .collect(),
        ItemKind::File | ItemKind::Dictation => Vec::new(),
    })
}

/// How many meetings and chats (with messages) there are.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ItemCounts {
    pub meetings: i64,
    pub chats: i64,
}

pub fn count_items(conn: &Connection) -> Result<ItemCounts> {
    Ok(conn.query_row(
        "SELECT (SELECT COUNT(*) FROM meetings),
                (SELECT COUNT(*) FROM chats c WHERE EXISTS (SELECT 1 FROM chat_messages WHERE chat_id = c.id))",
        [],
        |row| {
            Ok(ItemCounts {
                meetings: row.get(0)?,
                chats: row.get(1)?,
            })
        },
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meetings::open_test_db;
    use crate::meetings::records::tests::seed_meeting;
    use crate::sessions::chats::save_chat;
    use crate::sessions::chats::tests::{chat, msg};

    #[test]
    fn items_page_through_meetings_and_chats_by_time_with_nothing_missing() {
        let conn = open_test_db();
        for (i, id) in ["m1", "m2", "m3"].iter().enumerate() {
            seed_meeting(&conn, id);
            conn.execute(
                "UPDATE meetings SET created_at = ?2 WHERE id = ?1",
                rusqlite::params![id, (i as i64 + 1) * 10],
            )
            .unwrap();
        }
        for (id, at) in [("c1", 15), ("c2", 25), ("empty", 99)] {
            let mut input = chat(if id == "empty" {
                vec![]
            } else {
                vec![msg(&format!("{id}-q"), "hi")]
            });
            input.id = id.into();
            input.last_message_at = at;
            save_chat(&conn, &input).unwrap();
        }
        let mut seen = Vec::new();
        let mut before: Option<ItemCursor> = None;
        loop {
            let page = list_items(&conn, before.as_ref(), 2, &ItemFilter::default()).unwrap();
            if page.is_empty() {
                break;
            }
            let (at, id) = page.last().unwrap().sort_key();
            before = Some(ItemCursor { at, id: id.to_string() });
            seen.extend(page.iter().map(|item| item.sort_key().1.to_string()));
        }
        assert_eq!(
            seen,
            vec!["m3", "c2", "m2", "c1", "m1"],
            "newest first, every item once; a chat with no messages isn't listed"
        );
    }

    #[test]
    fn items_are_found_by_kind_time_title_and_id_and_counted() {
        let conn = open_test_db();
        for (id, title, at) in [("m1", "Budget review", 10), ("m2", "Launch plan 100%", 20)] {
            seed_meeting(&conn, id);
            conn.execute(
                "UPDATE meetings SET title = ?2, created_at = ?3 WHERE id = ?1",
                rusqlite::params![id, title, at],
            )
            .unwrap();
        }
        let mut input = chat(vec![msg("q", "hi")]);
        input.title = "budget questions".into();
        input.last_message_at = 15;
        save_chat(&conn, &input).unwrap();
        let ids = |filter: ItemFilter| -> Vec<String> {
            list_items(&conn, None, 10, &filter)
                .unwrap()
                .iter()
                .map(|i| i.sort_key().1.to_string())
                .collect()
        };
        assert_eq!(
            ids(ItemFilter {
                kind: Some(ItemKind::Meeting),
                ..Default::default()
            }),
            vec!["m2", "m1"]
        );
        assert_eq!(
            ids(ItemFilter {
                words: Some(vec!["BUDGET".into()]),
                ..Default::default()
            }),
            vec!["c1", "m1"],
            "any case, both kinds"
        );
        assert_eq!(
            ids(ItemFilter {
                words: Some(vec!["100%".into()]),
                ..Default::default()
            }),
            vec!["m2"],
            "% is matched as itself"
        );
        assert_eq!(
            ids(ItemFilter {
                words: Some(vec!["1%0".into()]),
                ..Default::default()
            }),
            Vec::<String>::new()
        );
        assert_eq!(
            ids(ItemFilter {
                since: Some(12),
                until: Some(20),
                ..Default::default()
            }),
            vec!["c1"],
            "since is in, until is out"
        );
        let found = get_items(&conn, ItemKind::Meeting, &["m2".into(), "gone".into()]).unwrap();
        assert_eq!(found.iter().map(|i| i.sort_key().1).collect::<Vec<_>>(), vec!["m2"]);
        conn.execute(
            "UPDATE meetings SET status = 'transcribing', calendar_event_id = 'ev' WHERE id = 'm1'",
            [],
        )
        .unwrap();
        assert_eq!(
            ids(ItemFilter {
                statuses: Some(vec!["transcribing".into()]),
                ..Default::default()
            }),
            vec!["m1"],
            "meetings only"
        );
        assert_eq!(
            ids(ItemFilter {
                calendar_event: Some("ev".into()),
                ..Default::default()
            }),
            vec!["m1"]
        );
        let counts = count_items(&conn).unwrap();
        assert_eq!((counts.meetings, counts.chats), (2, 1));
    }
}
