//! The Agenda's Overview: what needs the user, what others owe them, and what this week's meetings discussed.

use std::collections::HashMap;

use rusqlite::Connection;

use super::EntityId;
use super::entities::EntityHit;
use super::names::normalize_name;
use super::pages::{OwnedTodo, get_hit, list_meeting_entities, list_owned_todos};
use crate::Result;
use crate::meetings::MeetingId;
use crate::meetings::records::MeetingRow;
use crate::meetings::todos::{TodoSection, TodoWithReminder};
use crate::memories::is_memory_on;
use crate::sessions::items::{Item, ItemFilter, list_items};

/// Most meetings listed as stopped at a failed step.
const MAX_FAILED: u32 = 5;
/// Most names listed as discussed.
const MAX_DISCUSSED: usize = 6;

/// A to-do's place by due: dated before undated, then soonest first.
type DueOrder = (bool, Option<((i32, u32, u32), (u32, u32))>);

/// What the Overview lists, each in the order shown; the calendar is read beside it.
#[derive(Debug)]
pub struct Overview {
    /// The user's open to-dos past their day, the oldest first.
    pub late: Vec<TodoWithReminder>,
    /// The user's open to-dos due today, those with a time first.
    pub due_today: Vec<TodoWithReminder>,
    /// Meetings stopped at a failed step, newest first.
    pub failed: Vec<MeetingRow>,
    /// Open to-dos someone else owns, one group per owner, the soonest due first.
    pub waiting: Vec<WaitingOn>,
    /// What the meetings since the week began discussed most, the user left out.
    pub discussed: Vec<EntityHit>,
}

/// Someone's open to-dos for the user to wait on.
#[derive(Debug)]
pub struct WaitingOn {
    /// Who it is as Roci knows them, else the name the to-do gives.
    pub owner: String,
    /// Who that name means, when Roci knows them.
    pub entity_id: Option<EntityId>,
    pub todos: Vec<TodoWithReminder>,
}

/// The Overview's lists; `since` (epoch ms) starts the window of meetings whose names count as discussed.
pub fn read_overview(conn: &Connection, since: i64) -> Result<Overview> {
    let (yours, theirs): (Vec<OwnedTodo>, Vec<OwnedTodo>) =
        list_owned_todos(conn)?.into_iter().partition(|owned| owned.yours);
    Ok(Overview {
        late: pick_section(&yours, TodoSection::Overdue),
        due_today: pick_section(&yours, TodoSection::Today),
        failed: list_failed(conn)?,
        waiting: group_waiting(conn, theirs)?,
        discussed: list_discussed(conn, since)?,
    })
}

fn due_order(todo: &TodoWithReminder) -> DueOrder {
    (todo.due.is_none(), todo.due.map(|due| due.sort_key()))
}

/// The to-dos in `section`, by due.
fn pick_section(todos: &[OwnedTodo], section: TodoSection) -> Vec<TodoWithReminder> {
    let mut picked: Vec<TodoWithReminder> = todos
        .iter()
        .filter(|owned| owned.todo.section == section)
        .map(|owned| owned.todo.clone())
        .collect();
    picked.sort_by_key(due_order);
    picked
}

/// Meetings stopped at a failed step, newest first.
fn list_failed(conn: &Connection) -> Result<Vec<MeetingRow>> {
    let filter = ItemFilter {
        statuses: Some(vec!["failed".into()]),
        ..ItemFilter::default()
    };
    Ok(list_items(conn, None, MAX_FAILED, &filter)?
        .into_iter()
        .filter_map(|item| match item {
            Item::Meeting(row) => Some(*row),
            Item::Chat(_) => None,
        })
        .collect())
}

/// One group per owner (who the name means, else the name itself), each and all by soonest due.
fn group_waiting(conn: &Connection, todos: Vec<OwnedTodo>) -> Result<Vec<WaitingOn>> {
    let mut groups: Vec<WaitingOn> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for owned in todos {
        let name = owned.todo.owner.as_deref().unwrap_or_default().trim().to_string();
        let key = owned
            .owner
            .as_ref()
            .map_or_else(|| normalize_name(&name), |id| id.0.clone());
        let at = *index.entry(key).or_insert_with(|| {
            groups.push(WaitingOn {
                owner: name,
                entity_id: owned.owner.clone(),
                todos: Vec::new(),
            });
            groups.len() - 1
        });
        if let Some(group) = groups.get_mut(at) {
            group.todos.push(owned.todo);
        }
    }
    let memory_on = is_memory_on(conn)?;
    for group in &mut groups {
        group.todos.sort_by_key(due_order);
        if let Some(id) = &group.entity_id
            && let Some(hit) = get_hit(conn, id, memory_on)?
        {
            group.owner = hit.name;
        }
    }
    groups.sort_by_key(|group| group.todos.first().map(due_order));
    Ok(groups)
}

/// The names the meetings made since `since` discussed most.
fn list_discussed(conn: &Connection, since: i64) -> Result<Vec<EntityHit>> {
    let meetings: Vec<MeetingId> = conn
        .prepare("SELECT id FROM meetings WHERE created_at >= ?1")?
        .query_map([since], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    if meetings.is_empty() {
        return Ok(Vec::new());
    }
    let mut discussed = list_meeting_entities(conn, &meetings)?;
    discussed.truncate(MAX_DISCUSSED);
    Ok(discussed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knowledge::{EntityRef, MeetingKnowledge, PERSON, record_meeting_knowledge};
    use crate::meetings::due::local_today;
    use crate::meetings::open_test_db;

    // T1: late and today's are the user's or no one's; others' group under who they are; stuck meetings and this week's names are listed.
    #[test]
    fn the_overview_sorts_what_is_open_by_whose_it_is() {
        let conn = open_test_db();
        let (year, month, day) = local_today();
        let today = format!("{year:04}-{month:02}-{day:02}");
        conn.execute_batch(
            "INSERT INTO meetings (id, title, created_at, updated_at) VALUES ('old', 'old', 1, 1), ('new', 'new', 100, 100);
             INSERT INTO meetings (id, title, status, failed_step, error, created_at, updated_at)
                 VALUES ('stuck', 'stuck', 'failed', 'summarize', 'offline', 50, 50);",
        )
        .unwrap();
        let knowledge = MeetingKnowledge {
            entities: vec![EntityRef {
                name: "Priya Raman".into(),
                entity_type: PERSON.into(),
            }],
            relations: vec![],
        };
        record_meeting_knowledge(&conn, &"new".into(), &knowledge, 100).unwrap();
        conn.execute(
            "INSERT INTO todos (id, meeting_id, text, owner, due_date, completed, source, created_at) VALUES
                 ('late', NULL, 'a', NULL, '2000-01-02', 0, 'user', 1),
                 ('later', NULL, 'b', 'You', '2000-01-01', 0, 'ai', 2),
                 ('today', NULL, 'c', '', ?1, 0, 'user', 3),
                 ('soon', NULL, 'd', NULL, '2999-01-01', 0, 'user', 4),
                 ('done', NULL, 'e', NULL, '2000-01-01', 1, 'user', 5),
                 ('priya', 'new', 'f', 'Priya Raman', NULL, 0, 'ai', 6),
                 ('priya-late', 'new', 'g', 'priya  raman', '2000-01-01', 0, 'ai', 7),
                 ('sam', NULL, 'h', 'Sam', ?1, 0, 'ai', 8);",
            [&today],
        )
        .unwrap();
        let overview = read_overview(&conn, 10).unwrap();
        let ids = |todos: &[TodoWithReminder]| todos.iter().map(|t| t.id.0.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&overview.late), ["later", "late"]);
        assert_eq!(ids(&overview.due_today), ["today"]);
        assert_eq!(
            overview.failed.iter().map(|m| m.id.0.as_str()).collect::<Vec<_>>(),
            ["stuck"]
        );
        let waiting: Vec<(String, Vec<String>)> = overview
            .waiting
            .iter()
            .map(|w| (w.owner.clone(), ids(&w.todos)))
            .collect();
        assert_eq!(
            waiting,
            [
                (
                    "Priya Raman".to_string(),
                    vec!["priya-late".to_string(), "priya".to_string()]
                ),
                ("Sam".to_string(), vec!["sam".to_string()]),
            ],
            "one group under the name Roci knows, however a to-do spells it; the soonest due first"
        );
        assert!(overview.waiting[0].entity_id.is_some());
        assert_eq!(
            overview.discussed.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
            ["Priya Raman"]
        );
        assert!(
            read_overview(&conn, 1_000).unwrap().discussed.is_empty(),
            "no meeting since then"
        );
    }
}
