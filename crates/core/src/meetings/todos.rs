//! To-dos: a meeting's action items (from its summary or the user) and to-dos of their own, each with its reminder.

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::meetings::reminders::ReminderRow;
use crate::meetings::{MeetingId, TodoId};
use crate::{Error, Result, now_ms};

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct TodoRow {
    pub id: TodoId,
    pub text: String,
    pub owner: Option<String>,
    pub due_date: Option<String>,
    pub completed: bool,
    pub source: String,
    pub created_at: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct TodoUpsertInput {
    pub id: TodoId,
    /// The meeting it came from; none for a to-do of its own.
    pub meeting_id: Option<MeetingId>,
    pub text: String,
    pub owner: Option<String>,
    pub due_date: Option<String>,
    pub completed: Option<bool>,
    pub source: Option<String>,
    pub created_at: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct TodoWithReminder {
    pub id: TodoId,
    pub meeting_id: Option<MeetingId>,
    pub meeting_title: Option<String>,
    /// When its meeting was made (epoch ms), so to-do lists group by meeting without reading the meetings.
    pub meeting_created_at: Option<i64>,
    pub text: String,
    pub owner: Option<String>,
    pub due_date: Option<String>,
    pub completed: bool,
    pub source: String,
    pub created_at: i64,
    pub reminder: Option<ReminderRow>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct TodosListResult {
    pub items: Vec<TodoWithReminder>,
    pub total: i64,
}

/// A to-do row with its meeting's title (none for a to-do of its own) and its scheduled reminder.
const TODO_SELECT: &str =
    "SELECT t.id, t.meeting_id, m.title, t.text, t.owner, t.due_date, t.completed, t.source, t.created_at,
        r.notification_id, r.fire_at, r.status, r.created_at, m.created_at
 FROM todos t
 LEFT JOIN meetings m ON m.id = t.meeting_id
 LEFT JOIN reminders r ON r.todo_id = t.id AND r.status = 'scheduled'";

fn read_todo_row(row: &rusqlite::Row) -> rusqlite::Result<TodoWithReminder> {
    let reminder = row
        .get::<_, Option<i32>>(9)?
        .map(|notification_id| -> rusqlite::Result<ReminderRow> {
            Ok(ReminderRow {
                notification_id,
                fire_at: row.get::<_, Option<i64>>(10)?.unwrap_or(0),
                status: row.get::<_, Option<String>>(11)?.unwrap_or_else(|| "scheduled".into()),
                created_at: row.get::<_, Option<i64>>(12)?.unwrap_or(0),
            })
        })
        .transpose()?;
    Ok(TodoWithReminder {
        id: row.get(0)?,
        meeting_id: row.get(1)?,
        meeting_title: row.get(2)?,
        meeting_created_at: row.get(13)?,
        text: row.get(3)?,
        owner: row.get(4)?,
        due_date: row.get(5)?,
        completed: row.get::<_, i32>(6)? != 0,
        source: row.get(7)?,
        created_at: row.get(8)?,
        reminder,
    })
}

/// To-dos (one meeting's, or all) newest first, optionally only open or done ones, a page at a time; and how many there
/// are in all.
pub fn list_todos_with_reminders(
    conn: &Connection,
    meeting_id: Option<&MeetingId>,
    completed_filter: Option<bool>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> Result<(Vec<TodoWithReminder>, i64)> {
    let filter = "(?1 IS NULL OR t.meeting_id = ?1) AND (?2 IS NULL OR t.completed = ?2)";
    let filters = rusqlite::params![meeting_id, completed_filter.map(i32::from)];
    let total: i64 = conn.query_row(
        &format!("SELECT COUNT(*) FROM todos t WHERE {filter}"),
        filters,
        |row| row.get(0),
    )?;
    let mut stmt = conn.prepare(&format!(
        "{TODO_SELECT} WHERE {filter} ORDER BY t.created_at DESC LIMIT ?3 OFFSET ?4"
    ))?;
    let rows = stmt.query_map(
        rusqlite::params![
            meeting_id,
            completed_filter.map(i32::from),
            limit.unwrap_or(200),
            offset.unwrap_or(0)
        ],
        read_todo_row,
    )?;
    let items = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok((items, total))
}

/// The to-dos with these ids, in no particular order; unknown ids are left out.
pub fn get_todos(conn: &Connection, ids: &[TodoId]) -> Result<Vec<TodoWithReminder>> {
    let ids = serde_json::to_string(ids)?;
    let mut stmt = conn.prepare(&format!(
        "{TODO_SELECT} WHERE t.id IN (SELECT value FROM json_each(?1))"
    ))?;
    let rows = stmt.query_map([ids], read_todo_row)?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

/// One meeting's to-dos, newest first.
pub fn list_meeting_todos(conn: &Connection, meeting_id: &MeetingId) -> Result<Vec<TodoWithReminder>> {
    let (items, _) = list_todos_with_reminders(conn, Some(meeting_id), None, None, None)?;
    Ok(items)
}

/// Every to-do, newest first, a page at a time.
pub fn list_todos(
    conn: &Connection,
    completed: Option<bool>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> Result<TodosListResult> {
    let (items, total) = list_todos_with_reminders(conn, None, completed, limit, offset)?;
    Ok(TodosListResult { items, total })
}

/// Saves a new to-do or a to-do's changes.
pub fn save_todo(conn: &Connection, input: &TodoUpsertInput) -> Result<()> {
    let now = now_ms();
    let created_at = input.created_at.unwrap_or(now);

    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO todos (id, meeting_id, text, owner, due_date, completed, source, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(id) DO UPDATE SET
            text = excluded.text,
            owner = excluded.owner,
            due_date = excluded.due_date,
            completed = excluded.completed,
            -- an AI action item the user rewrites becomes theirs, so a later summary never replaces it
            source = CASE
                WHEN todos.text IS NOT excluded.text OR todos.owner IS NOT excluded.owner
                  OR todos.due_date IS NOT excluded.due_date THEN 'user'
                ELSE todos.source
            END",
        rusqlite::params![
            input.id,
            input.meeting_id,
            input.text,
            input.owner,
            input.due_date,
            i32::from(input.completed.unwrap_or(false)),
            input.source.clone().unwrap_or_else(|| "user".into()),
            created_at,
        ],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn set_todo_completed(conn: &Connection, id: &TodoId, completed: bool) -> Result<()> {
    let affected = conn.execute(
        "UPDATE todos SET completed = ?2 WHERE id = ?1",
        rusqlite::params![id, i32::from(completed)],
    )?;
    if affected == 0 {
        return Err(Error::NotFound("Todo not found".into()));
    }
    Ok(())
}

pub fn delete_todo(conn: &Connection, id: &TodoId) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    let affected = tx.execute("DELETE FROM todos WHERE id = ?1", [id])?;
    if affected == 0 {
        return Err(Error::NotFound("Todo not found".into()));
    }
    tx.commit()?;
    Ok(())
}

/// The meeting a to-do came from; none for a to-do of its own or no such to-do.
pub fn find_todo_meeting(conn: &Connection, id: &TodoId) -> Result<Option<MeetingId>> {
    Ok(conn
        .query_row("SELECT meeting_id FROM todos WHERE id = ?1", [id], |row| {
            row.get::<_, Option<MeetingId>>(0)
        })
        .optional()?
        .flatten())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::meetings::open_test_db;
    use crate::meetings::records::tests::{count, seed_meeting};

    pub(crate) fn seed_todo(conn: &Connection, todo_id: &str, meeting_id: &str) {
        save_todo(
            conn,
            &TodoUpsertInput {
                id: todo_id.into(),
                meeting_id: Some(meeting_id.into()),
                text: "Do the thing".into(),
                owner: None,
                due_date: None,
                completed: None,
                source: None,
                created_at: None,
            },
        )
        .expect("seed todo");
    }

    #[test]
    fn a_todo_without_a_meeting_saves_lists_and_resolves_by_id() {
        let conn = open_test_db();
        seed_meeting(&conn, "m1");
        seed_todo(&conn, "t1", "m1");
        save_todo(
            &conn,
            &TodoUpsertInput {
                id: "t2".into(),
                meeting_id: None,
                text: "Book the flight".into(),
                owner: None,
                due_date: Some("2026-11-20".into()),
                completed: None,
                source: None,
                created_at: None,
            },
        )
        .expect("a to-do of its own");

        let (all, total) = list_todos_with_reminders(&conn, None, None, None, None).unwrap();
        assert_eq!(total, 2);
        let own = all.iter().find(|t| t.id.as_str() == "t2").expect("listed");
        assert_eq!((own.meeting_id.as_ref(), own.meeting_title.as_deref()), (None, None));
        let (open, _) = list_todos_with_reminders(&conn, None, Some(false), None, None).unwrap();
        assert_eq!(open.len(), 2);
        let (in_meeting, _) = list_todos_with_reminders(&conn, Some(&"m1".into()), None, None, None).unwrap();
        assert_eq!(in_meeting.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["t1"]);
        assert_eq!(in_meeting[0].meeting_title.as_deref(), Some("Seed"));

        let found = get_todos(&conn, &["t2".into(), "missing".into()]).unwrap();
        assert_eq!(found.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["t2"]);
        assert_eq!(find_todo_meeting(&conn, &"t2".into()).unwrap(), None);
    }

    #[test]
    fn todo_meeting_id_resolves_before_delete() {
        let conn = open_test_db();
        seed_meeting(&conn, "m1");
        seed_todo(&conn, "t1", "m1");
        assert_eq!(find_todo_meeting(&conn, &"t1".into()).unwrap(), Some("m1".into()));
        assert_eq!(find_todo_meeting(&conn, &"missing".into()).unwrap(), None);
    }

    #[test]
    fn todos_upsert_create_then_update() {
        let conn = open_test_db();
        seed_meeting(&conn, "m1");

        seed_todo(&conn, "t1", "m1");

        // Update path.
        save_todo(
            &conn,
            &TodoUpsertInput {
                id: "t1".into(),
                meeting_id: Some("m1".into()),
                text: "Changed".into(),
                owner: Some("alice".into()),
                due_date: None,
                completed: None,
                source: None,
                created_at: None,
            },
        )
        .unwrap();

        let text: String = conn
            .query_row("SELECT text FROM todos WHERE id = 't1'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(text, "Changed");
    }

    #[test]
    fn todos_set_completed_and_delete() {
        let conn = open_test_db();
        seed_meeting(&conn, "m1");
        seed_todo(&conn, "t1", "m1");
        let t1 = TodoId::from("t1");

        set_todo_completed(&conn, &t1, true).unwrap();
        let done: i32 = conn
            .query_row("SELECT completed FROM todos WHERE id = 't1'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(done, 1);

        delete_todo(&conn, &t1).unwrap();
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM todos WHERE id = ?1", "t1"), 0);
        // Deleting a child never touches its parent.
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM meetings WHERE id = ?1", "m1"), 1);

        // Both report NotFound on a missing id.
        assert_eq!(
            set_todo_completed(&conn, &t1, true).unwrap_err().to_string(),
            "not found: Todo not found"
        );
        assert_eq!(
            delete_todo(&conn, &t1).unwrap_err().to_string(),
            "not found: Todo not found"
        );
    }
}
