//! Dictations made in the app: their text, kept newest first.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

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

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct DictationsListResult {
    pub items: Vec<DictationRow>,
    pub total: i64,
}

/// A page of dictations, newest first (200 from the start when not given), and how many there are.
pub fn list_dictations(conn: &Connection, limit: Option<u32>, offset: Option<u32>) -> Result<DictationsListResult> {
    let limit = limit.unwrap_or(200);
    let offset = offset.unwrap_or(0);
    let total: i64 = conn.query_row("SELECT COUNT(*) FROM dictations", [], |row| row.get(0))?;
    let mut stmt = conn.prepare(
        "SELECT id, text, created_at, duration_ms, model FROM dictations
         ORDER BY created_at DESC LIMIT ?1 OFFSET ?2",
    )?;
    let items = stmt
        .query_map(rusqlite::params![limit, offset], |row| {
            Ok(DictationRow {
                id: row.get(0)?,
                text: row.get(1)?,
                created_at: row.get(2)?,
                duration_ms: row.get(3)?,
                model: row.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(DictationsListResult { items, total })
}

pub fn create_dictation(conn: &Connection, input: &DictationRow) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO dictations (id, text, created_at, duration_ms, model) VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![input.id, input.text, input.created_at, input.duration_ms, input.model],
    )?;
    tx.commit()?;
    Ok(())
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
        create_dictation(&conn, &dictation("a", 1)).expect("create a");
        create_dictation(&conn, &dictation("b", 2)).expect("create b");

        let listed = list_dictations(&conn, Some(10), Some(0)).expect("list");
        assert_eq!(listed.total, 2);
        assert_eq!(
            listed.items.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(),
            ["b", "a"]
        );
        assert_eq!(listed.items[0].model.as_deref(), Some("parakeet"));

        delete_dictation(&conn, &"b".into()).expect("delete b");
        assert_eq!(list_dictations(&conn, Some(10), Some(0)).expect("list").total, 1);
        assert!(
            delete_dictation(&conn, &"b".into()).is_err(),
            "deleting a missing dictation is an error"
        );
    }
}
