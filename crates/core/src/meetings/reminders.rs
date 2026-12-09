//! A to-do's reminder rows: when it fires and whether it has. The notice itself is the Mac app's.

use rusqlite::Connection;
use serde::Serialize;

use crate::meetings::{MeetingId, TodoId, collect_readable_rows};
use crate::{Error, Result, now_ms};

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ReminderRow {
    pub notification_id: i32,
    pub fire_at: i64,
    pub status: String,
    pub created_at: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ReminderDueItem {
    pub todo_id: TodoId,
    /// The to-do's meeting and its title; none for a to-do of its own.
    pub meeting_id: Option<MeetingId>,
    pub todo_text: String,
    pub meeting_title: Option<String>,
    pub fire_at: i64,
    pub notification_id: i32,
}

/// Schedules a to-do's reminder, replacing the one it had.
pub fn save_reminder(conn: &Connection, todo_id: &TodoId, notification_id: i32, fire_at: i64) -> Result<()> {
    let now = now_ms();

    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO reminders (todo_id, notification_id, fire_at, status, created_at)
         VALUES (?1, ?2, ?3, 'scheduled', ?4)
         ON CONFLICT(todo_id) DO UPDATE SET
            notification_id = excluded.notification_id,
            fire_at = excluded.fire_at,
            status = 'scheduled'",
        rusqlite::params![todo_id, notification_id, fire_at, now],
    )?;
    tx.commit()?;
    Ok(())
}

/// Cancels a to-do's scheduled reminder; none scheduled is fine.
pub fn cancel_reminder(conn: &Connection, todo_id: &TodoId) -> Result<()> {
    conn.execute(
        "UPDATE reminders SET status = 'cancelled' WHERE todo_id = ?1 AND status = 'scheduled'",
        [todo_id],
    )?;
    Ok(())
}

pub fn set_reminder_status(conn: &Connection, todo_id: &TodoId, status: &str) -> Result<()> {
    let affected = conn.execute(
        "UPDATE reminders SET status = ?2 WHERE todo_id = ?1",
        rusqlite::params![todo_id, status],
    )?;
    if affected == 0 {
        return Err(Error::NotFound("Reminder not found".into()));
    }
    Ok(())
}

/// Every scheduled reminder, soonest first.
pub fn list_due_reminders(conn: &Connection) -> Result<Vec<ReminderDueItem>> {
    let mut stmt = conn.prepare(
        "SELECT r.todo_id, t.meeting_id, t.text, m.title, r.fire_at, r.notification_id
         FROM reminders r
         JOIN todos t ON t.id = r.todo_id
         LEFT JOIN meetings m ON m.id = t.meeting_id
         WHERE r.status = 'scheduled'
         ORDER BY r.fire_at",
    )?;
    let items = collect_readable_rows(
        stmt.query_map([], |row| {
            Ok(ReminderDueItem {
                todo_id: row.get(0)?,
                meeting_id: row.get(1)?,
                todo_text: row.get(2)?,
                meeting_title: row.get(3)?,
                fire_at: row.get(4)?,
                notification_id: row.get(5)?,
            })
        })?,
        "reminder",
    );
    Ok(items)
}

/// Removes fired and cancelled reminders made more than `max_age_ms` ago.
pub fn prune_reminders(conn: &Connection, max_age_ms: i64) -> Result<()> {
    let cutoff = now_ms() - max_age_ms;
    conn.execute(
        "DELETE FROM reminders WHERE status IN ('fired', 'cancelled') AND created_at < ?1",
        [cutoff],
    )?;
    tracing::info!("Pruned stale reminders older than {}", cutoff);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meetings::open_test_db;
    use crate::meetings::records::tests::seed_meeting;
    use crate::meetings::todos::tests::seed_todo;

    // ── Reminders regression (historical bug #1) ──────────────────────

    // A reminder saves and saves again (create, then update).

    #[test]
    fn reminders_upsert_persists_and_updates() {
        let conn = open_test_db();
        seed_meeting(&conn, "m1");
        seed_todo(&conn, "t1", "m1");
        let t1 = TodoId::from("t1");

        // First call → create.
        save_reminder(&conn, &t1, 42, 1_000).expect("first upsert ok");

        let status: String = conn
            .query_row("SELECT status FROM reminders WHERE todo_id = 't1'", [], |r| r.get(0))
            .expect("reminder row exists");
        assert_eq!(status, "scheduled");

        // Second call for the same todo → update path, no duplicate row.
        save_reminder(&conn, &t1, 99, 2_000).expect("second upsert ok");

        let rows: i64 = conn
            .query_row("SELECT COUNT(*) FROM reminders WHERE todo_id = 't1'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 1, "reminder must be updated in place, not duplicated");

        let (notif, fire_at): (i32, i64) = conn
            .query_row(
                "SELECT notification_id, fire_at FROM reminders WHERE todo_id = 't1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(notif, 99, "updated notification_id");
        assert_eq!(fire_at, 2_000, "updated fire_at");
    }

    #[test]
    fn reminders_set_status_updates() {
        let conn = open_test_db();
        seed_meeting(&conn, "m1");
        seed_todo(&conn, "t1", "m1");
        save_reminder(&conn, &"t1".into(), 1, 100).unwrap();

        set_reminder_status(&conn, &"t1".into(), "fired").expect("set status ok");
        let status: String = conn
            .query_row("SELECT status FROM reminders WHERE todo_id = 't1'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(status, "fired");

        // Missing reminder → NotFound.
        let err = set_reminder_status(&conn, &"missing".into(), "fired").unwrap_err();
        assert_eq!(err.to_string(), "not found: Reminder not found");
    }

    #[test]
    fn reminders_due_returns_only_scheduled_ordered_by_fire_at() {
        let conn = open_test_db();
        seed_meeting(&conn, "m1");
        seed_todo(&conn, "a", "m1");
        seed_todo(&conn, "b", "m1");
        seed_todo(&conn, "c", "m1");
        save_reminder(&conn, &"a".into(), 1, 300).unwrap();
        save_reminder(&conn, &"b".into(), 2, 100).unwrap();
        save_reminder(&conn, &"c".into(), 3, 200).unwrap();
        set_reminder_status(&conn, &"c".into(), "fired").unwrap();

        let due = list_due_reminders(&conn).expect("due ok");
        let ids: Vec<&str> = due.iter().map(|d| d.todo_id.as_str()).collect();
        assert_eq!(ids, vec!["b", "a"], "only scheduled, ordered by fire_at");
    }
}
