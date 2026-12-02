//! Categories: names a summary or the user gives meetings, shared by every meeting that has them.

use std::collections::HashMap;

use rusqlite::Connection;
use serde::Serialize;

use crate::meetings::{MeetingId, collect_readable_rows};
use crate::{Result, new_id};

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct CategoryRow {
    pub id: String,
    pub name: String,
    pub created_at: i64,
}

/// Every category, by name.
pub fn list_categories(conn: &Connection) -> Result<Vec<CategoryRow>> {
    let mut stmt = conn.prepare("SELECT id, name, created_at FROM categories ORDER BY name")?;
    let rows = collect_readable_rows(
        stmt.query_map([], |row| {
            Ok(CategoryRow {
                id: row.get(0)?,
                name: row.get(1)?,
                created_at: row.get(2)?,
            })
        })?,
        "category",
    );
    Ok(rows)
}

/// The ids of the categories with these names, each made when new.
pub(crate) fn save_categories(conn: &Connection, category_names: &[String], now: i64) -> Result<Vec<String>> {
    let mut category_ids = Vec::new();
    let mut stmt = conn.prepare(
        "INSERT INTO categories (id, name, created_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(name) DO UPDATE SET name = excluded.name
         RETURNING id",
    )?;
    for name in category_names {
        let id: String = stmt.query_row(rusqlite::params![new_id(), name, now], |row| row.get(0))?;
        category_ids.push(id);
    }
    Ok(category_ids)
}

/// The meeting's categories become exactly these.
pub(crate) fn sync_meeting_categories(
    conn: &Connection,
    meeting_id: &MeetingId,
    category_ids: &[String],
) -> Result<()> {
    conn.execute("DELETE FROM meeting_categories WHERE meeting_id = ?1", [meeting_id])?;
    let mut stmt =
        conn.prepare("INSERT OR IGNORE INTO meeting_categories (meeting_id, category_id) VALUES (?1, ?2)")?;
    for cat_id in category_ids {
        stmt.execute(rusqlite::params![meeting_id, cat_id])?;
    }
    Ok(())
}

/// One meeting's category names, by name.
pub(crate) fn list_meeting_categories(conn: &Connection, meeting_id: &MeetingId) -> Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT c.name FROM categories c
         JOIN meeting_categories mc ON mc.category_id = c.id
         WHERE mc.meeting_id = ?1
         ORDER BY c.name",
    )?;
    let names = collect_readable_rows(stmt.query_map([meeting_id], |row| row.get(0))?, "category");
    Ok(names)
}

/// Each of these meetings' category names, by name.
pub(crate) fn list_categories_for_meetings(
    conn: &Connection,
    meeting_ids: &[MeetingId],
) -> Result<HashMap<MeetingId, Vec<String>>> {
    let mut map: HashMap<MeetingId, Vec<String>> = HashMap::new();
    if meeting_ids.is_empty() {
        return Ok(map);
    }
    let placeholders: Vec<String> = meeting_ids.iter().map(|_| "?".to_string()).collect();
    let sql = format!(
        "SELECT mc.meeting_id, c.name FROM categories c
         JOIN meeting_categories mc ON mc.category_id = c.id
         WHERE mc.meeting_id IN ({})
         ORDER BY c.name",
        placeholders.join(",")
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(meeting_ids), |row| {
        Ok((row.get::<_, MeetingId>(0)?, row.get::<_, String>(1)?))
    })?;
    for (mid, name) in collect_readable_rows(rows, "meeting category") {
        map.entry(mid).or_default().push(name);
    }
    Ok(map)
}
