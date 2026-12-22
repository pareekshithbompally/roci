//! To-dos: a meeting's action items (from its summary or the user) and to-dos of their own, each with its reminder.

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::meetings::due::{TodoDue, local_today, normalize_due};
use crate::meetings::reminders::ReminderRow;
use crate::meetings::{MeetingId, TodoId};
use crate::{Error, Result, now_ms};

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

#[derive(Debug, Clone, Serialize)]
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
    /// `due_date` read; none when it names no date.
    #[serde(skip)]
    pub due: Option<TodoDue>,
    /// Where it sits in a list today.
    #[serde(skip)]
    pub section: TodoSection,
}

/// Where a to-do sits in a list: open ones by when they are due, then the done ones (in this order).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TodoSection {
    Overdue,
    Today,
    Upcoming,
    #[default]
    NoDate,
    Completed,
}

impl TodoSection {
    /// The section of a to-do done or not, due then or never, on day `today`.
    pub fn of(completed: bool, due: Option<&TodoDue>, today: (i32, u32, u32)) -> Self {
        match due.map(TodoDue::day) {
            _ if completed => Self::Completed,
            None => Self::NoDate,
            Some(day) if day < today => Self::Overdue,
            Some(day) if day == today => Self::Today,
            Some(_) => Self::Upcoming,
        }
    }
}

/// Which to-dos a list shows (the To-dos screen's Show menu).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TodoShow {
    #[default]
    All,
    Open,
    Today,
    Overdue,
    Completed,
}

/// A to-do list's question: words that must all match, what it shows, and the one meeting it lists (or all).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct TodoQuery {
    pub text: String,
    pub show: TodoShow,
    pub meeting_id: Option<MeetingId>,
}

/// A page of a to-do list, with how many match in all and how many of the to-dos the words match are open and done.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct TodoSearchResult {
    pub items: Vec<TodoWithReminder>,
    pub total: i64,
    pub open: i64,
    pub done: i64,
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
        due: None,
        section: TodoSection::NoDate,
    })
    .map(|todo| todo.placed(local_today()))
}

impl TodoWithReminder {
    /// The to-do with its due read and its section on day `today`.
    fn placed(mut self, today: (i32, u32, u32)) -> Self {
        self.due = self.due_date.as_deref().and_then(TodoDue::read);
        self.section = TodoSection::of(self.completed, self.due.as_ref(), today);
        self
    }

    /// Whether every word (lowercase) is in its text, its meeting's title or its owner.
    fn matches(&self, words: &[String]) -> bool {
        let fields = [Some(&self.text), self.meeting_title.as_ref(), self.owner.as_ref()];
        let haystack: Vec<String> = fields.into_iter().flatten().map(|field| field.to_lowercase()).collect();
        words
            .iter()
            .all(|word| haystack.iter().any(|field| field.contains(word.as_str())))
    }

    /// Whether `show` lists it.
    fn shown_by(&self, show: TodoShow) -> bool {
        match show {
            TodoShow::All => true,
            TodoShow::Open => !self.completed,
            TodoShow::Today => self.section == TodoSection::Today,
            TodoShow::Overdue => self.section == TodoSection::Overdue,
            TodoShow::Completed => self.completed,
        }
    }
}

/// The To-dos list on day `today`: the to-dos `query` matches, by section, a page at a time.
pub fn search_todos(
    conn: &Connection,
    query: &TodoQuery,
    today: (i32, u32, u32),
    limit: u32,
    offset: u32,
) -> Result<TodoSearchResult> {
    let words: Vec<String> = query.text.split_whitespace().map(str::to_lowercase).collect();
    let (all, _) = list_todos_with_reminders(conn, query.meeting_id.as_ref(), None, Some(u32::MAX), None)?;
    let matched: Vec<TodoWithReminder> = all
        .into_iter()
        .map(|todo| todo.placed(today))
        .filter(|todo| todo.matches(&words))
        .collect();
    let done = matched.iter().filter(|todo| todo.completed).count();
    let open = matched.len() - done;
    let mut shown: Vec<TodoWithReminder> = matched.into_iter().filter(|todo| todo.shown_by(query.show)).collect();
    // Listed newest first, so a stable sort keeps the undated and done ones newest first.
    shown.sort_by_key(|todo| match todo.section {
        TodoSection::Overdue | TodoSection::Today | TodoSection::Upcoming => {
            (todo.section, todo.due.map(|due| due.sort_key()))
        }
        section => (section, None),
    });
    let total = shown.len();
    let items = shown.into_iter().skip(offset as usize).take(limit as usize).collect();
    let count = |n: usize| i64::try_from(n).unwrap_or(i64::MAX);
    Ok(TodoSearchResult {
        items,
        total: count(total),
        open: count(open),
        done: count(done),
    })
}

/// To-dos newest first (those written together in the order written), optionally only open or done ones, a page at a time; and how many there are in all.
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
        "{TODO_SELECT} WHERE {filter} ORDER BY t.created_at DESC, t.rowid LIMIT ?3 OFFSET ?4"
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

/// Saves a new to-do or a to-do's changes; its due date in the stored form (none when it names no date).
pub fn save_todo(conn: &Connection, input: &TodoUpsertInput) -> Result<()> {
    let now = now_ms();
    let created_at = input.created_at.unwrap_or(now);

    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO todos (id, meeting_id, text, owner, due_date, completed, source, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(id) DO UPDATE SET
            meeting_id = excluded.meeting_id,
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
            normalize_due(input.due_date.as_deref()),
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

/// The ids of a meeting's to-dos.
pub(crate) fn list_todo_ids(conn: &Connection, meeting_id: &MeetingId) -> Result<Vec<String>> {
    Ok(conn
        .prepare("SELECT id FROM todos WHERE meeting_id = ?1")?
        .query_map([meeting_id], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?)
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

    // T5: To-dos lists by one rule: sections in order (dated soonest, timed first), Show, every word, counts, meeting.
    #[test]
    fn todo_lists_place_filter_and_count_by_one_rule() {
        let conn = open_test_db();
        seed_meeting(&conn, "m1");
        let add = |id: &str, text: &str, due: Option<&str>, completed: bool, meeting: Option<&str>| {
            let input = TodoUpsertInput {
                id: id.into(),
                meeting_id: meeting.map(Into::into),
                text: text.into(),
                owner: None,
                due_date: due.map(Into::into),
                completed: Some(completed),
                source: None,
                created_at: None,
            };
            save_todo(&conn, &input).unwrap();
        };
        add("late", "Send deck", Some("2026-12-07"), false, None);
        add("noon", "Call Asha", Some("2026-12-09T12:00"), false, None);
        add("today", "Renew domain", Some("2026-12-09"), false, None);
        add("next", "Plan Q1", Some("2026-12-11"), false, Some("m1"));
        add("someday", "Read report", Some("next Friday"), false, None);
        add("done", "Share notes", Some("2026-12-01"), true, None);
        let today = (2026, 12, 9);
        let list = |words: &[&str], show: TodoShow| {
            let query = TodoQuery {
                text: words.join(" "),
                show,
                meeting_id: None,
            };
            let found = search_todos(&conn, &query, today, 50, 0).unwrap();
            let ids: Vec<String> = found.items.iter().map(|todo| todo.id.0.clone()).collect();
            (ids, found.open, found.done)
        };

        let (all, open, done) = list(&[], TodoShow::All);
        assert_eq!(all, ["late", "noon", "today", "next", "someday", "done"]);
        assert_eq!((open, done), (5, 1));
        let shown = |show| list(&[], show).0;
        assert_eq!(shown(TodoShow::Today), ["noon", "today"]);
        assert_eq!(shown(TodoShow::Overdue), ["late"]);
        assert_eq!(shown(TodoShow::Completed), ["done"]);
        assert_eq!(shown(TodoShow::Open).len(), 5);
        // Every word must match, in the to-do or its meeting's title, any case.
        assert_eq!(list(&["plan", "SEED"], TodoShow::All), (vec!["next".to_string()], 1, 0));
        assert_eq!(list(&["plan", "deck"], TodoShow::All).0, Vec::<String>::new());
        // A meeting page lists only its meeting's to-dos, by the same rule.
        let query = TodoQuery {
            meeting_id: Some("m1".into()),
            ..TodoQuery::default()
        };
        let found = search_todos(&conn, &query, today, 50, 0).unwrap();
        assert_eq!(
            found.items.iter().map(|t| t.id.0.as_str()).collect::<Vec<_>>(),
            ["next"]
        );
    }
}
