//! Dictations made in the app: their text, kept newest first.

use rusqlite::Connection;
use rusqlite::types::Value;
use serde::{Deserialize, Serialize};

use crate::sessions::items::ItemCursor;
use crate::{Error, Result, define_id};

define_id!(
    /// One dictation.
    DictationId
);

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct DictationRow {
    pub id: DictationId,
    pub text: String,
    pub created_at: i64,
    pub duration_ms: Option<i64>,
    pub model: Option<String>,
}

/// One page of dictations, newest first, and where the next starts (none at the end).
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct DictationsPage {
    pub items: Vec<DictationRow>,
    /// The opaque cursor of the next page.
    pub next: Option<String>,
}

/// The next `limit` dictations after `cursor`, newest first; equal times ordered by id.
pub fn list_dictations(conn: &Connection, cursor: Option<&str>, limit: u32) -> Result<DictationsPage> {
    let before = cursor.map(ItemCursor::from_token).transpose()?;
    let (at, id) = before.map_or((Value::Null, Value::Text(String::new())), |c| {
        (Value::Integer(c.at), Value::Text(c.id))
    });
    let mut items = conn
        .prepare(
            "SELECT id, text, created_at, duration_ms, model FROM dictations
             WHERE ?1 IS NULL OR created_at < ?1 OR (created_at = ?1 AND id < ?2)
             ORDER BY created_at DESC, id DESC LIMIT ?3",
        )?
        .query_map(rusqlite::params![at, id, i64::from(limit) + 1], |row| {
            Ok(DictationRow {
                id: row.get(0)?,
                text: row.get(1)?,
                created_at: row.get(2)?,
                duration_ms: row.get(3)?,
                model: row.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let more = items.len() > limit as usize;
    items.truncate(limit as usize);
    let next = items.last().filter(|_| more).map(|last| {
        ItemCursor {
            at: last.created_at,
            id: last.id.to_string(),
        }
        .to_token()
    });
    Ok(DictationsPage { items, next })
}

/// Keeps a dictation; false when its id is kept already (a phone that missed the answer sends it again).
pub fn create_dictation(conn: &Connection, input: &DictationRow) -> Result<bool> {
    let tx = conn.unchecked_transaction()?;
    let added = tx.execute(
        "INSERT INTO dictations (id, text, created_at, duration_ms, model) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(id) DO NOTHING",
        rusqlite::params![input.id, input.text, input.created_at, input.duration_ms, input.model],
    )?;
    tx.commit()?;
    Ok(added > 0)
}

pub fn delete_dictation(conn: &Connection, id: &DictationId) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    if tx.execute("DELETE FROM dictations WHERE id = ?1", [id])? == 0 {
        return Err(Error::NotFound("Dictation not found".into()));
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meetings::open_test_db;

    fn dictation(id: &str, created_at: i64) -> DictationRow {
        DictationRow {
            id: id.into(),
            text: format!("said {id}"),
            created_at,
            duration_ms: Some(1_500),
            model: Some("parakeet".into()),
        }
    }

    #[test]
    fn dictations_list_newest_first_and_delete_one() {
        let conn = open_test_db();
        assert!(create_dictation(&conn, &dictation("a", 1)).expect("create a"));
        assert!(
            !create_dictation(&conn, &dictation("a", 1)).expect("sent again"),
            "one sent twice is kept once"
        );
        create_dictation(&conn, &dictation("b", 2)).expect("create b");

        let listed = list_dictations(&conn, None, 10).expect("list");
        assert_eq!(
            listed.items.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(),
            ["b", "a"]
        );
        assert!(listed.next.is_none(), "one page holds them all");
        assert_eq!(listed.items[0].model.as_deref(), Some("parakeet"));

        delete_dictation(&conn, &"b".into()).expect("delete b");
        assert_eq!(list_dictations(&conn, None, 10).expect("list").items.len(), 1);
        assert!(
            delete_dictation(&conn, &"b".into()).is_err(),
            "deleting a missing dictation is an error"
        );
    }

    // S2 dictation pages join newest first with no gaps or repeats, equal times included.
    #[test]
    fn dictation_pages_join_with_no_gaps_or_repeats() {
        let conn = open_test_db();
        for (id, at) in [("a", 1), ("b", 2), ("c", 2), ("d", 3), ("e", 4)] {
            create_dictation(&conn, &dictation(id, at)).expect("create");
        }
        let mut seen = Vec::new();
        let mut before: Option<String> = None;
        loop {
            let page = list_dictations(&conn, before.as_deref(), 2).expect("page");
            seen.extend(page.items.iter().map(|d| d.id.to_string()));
            match page.next {
                Some(next) => before = Some(next),
                None => break,
            }
        }
        assert_eq!(seen, ["e", "d", "c", "b", "a"]);
    }
}
