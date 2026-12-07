//! Settings › Integrations › Reminders: two-way to-do ↔ Reminders sync while the switch is on. To-dos go to the chosen
//! list, each reminder tagged with its to-do's link (`<scheme>://todo/<id>`). Each to-do's completion as both sides last
//! agreed is kept in `meta`, so a change on one side wins over the other's old value: a tick made in Reminders comes
//! back, one made in the app goes out. A reminder is written only when it differs from its to-do, and a to-do counts as
//! synced only once the Mac app confirms its reminder was saved; one the user deleted in Reminders isn't re-created.
//! This module decides; the Mac app reads the list and applies the plan (EventKit) and words the reminder's notes.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension};

use crate::Result;
use crate::meetings::todos::{TodoWithReminder, list_todos_with_reminders};
use crate::meetings::{self, TodoId};
use crate::settings::integrations::IntegrationSetting;
use crate::store::Store;

/// `meta` key: each synced to-do's completion as both sides last agreed, a JSON object of id → done.
const SYNCED_KEY: &str = "reminders_synced";

/// A reminder the Mac app found in the list, as it is there now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundReminder {
    /// EventKit's id for it.
    pub reminder_id: String,
    pub url: Option<String>,
    pub title: String,
    pub due: Option<DueDay>,
    pub completed: bool,
}

/// An all-day due date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DueDay {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

/// A reminder to create (no `reminder_id`) or update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReminderWrite {
    pub todo_id: String,
    pub reminder_id: Option<String>,
    pub title: String,
    /// The meeting the to-do came from, which the app words into the reminder's notes (on creation).
    pub meeting_title: Option<String>,
    /// The to-do's link, which tags the reminder.
    pub url: String,
    pub due: Option<DueDay>,
    pub completed: bool,
}

/// What the Mac app does to the list: writes, then deletes (by reminder id); then it confirms the writes it saved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemindersPlan {
    pub list_id: String,
    pub writes: Vec<ReminderWrite>,
    pub deletes: Vec<String>,
}

/// One sync's decisions: completion the to-dos take from Reminders, the plan for the list, and the to-dos both sides
/// already agree on (recorded at once).
#[derive(Debug, Default, PartialEq, Eq)]
struct SyncDecision {
    completions: Vec<(TodoId, bool)>,
    plan: RemindersPlan,
    agreed: Vec<(String, bool)>,
}

/// A to-do's link: what tags its reminder.
pub fn make_todo_link(scheme: &str, todo_id: &str) -> String {
    format!("{scheme}://todo/{todo_id}")
}

/// The to-do a reminder's link names; None for a reminder the app didn't tag.
fn read_todo_link<'a>(url: &'a str, scheme: &str) -> Option<&'a str> {
    url.strip_prefix(scheme)?
        .strip_prefix("://todo/")
        .filter(|id| !id.is_empty())
}

/// "YYYY-MM-DD…" as an all-day date.
fn read_due_day(text: &str) -> Option<DueDay> {
    let mut parts = text.get(..10)?.split('-');
    let day = DueDay {
        year: parts.next()?.parse().ok()?,
        month: parts.next()?.parse().ok()?,
        day: parts.next()?.parse().ok()?,
    };
    parts.next().is_none().then_some(day)
}

/// The tagged reminders in the list, by to-do id.
fn index_found<'a>(found: &'a [FoundReminder], scheme: &str) -> HashMap<&'a str, &'a FoundReminder> {
    found
        .iter()
        .filter_map(|reminder| Some((read_todo_link(reminder.url.as_deref()?, scheme)?, reminder)))
        .collect()
}

/// The sync's decisions. For a to-do with a reminder: when only Reminders changed its completion since they last
/// agreed, the to-do takes it; otherwise the reminder takes the to-do's, and it is written only when something differs.
/// A to-do never synced and still open gets a reminder; one synced whose reminder is gone was deleted there and isn't
/// re-created. A reminder whose to-do is gone is deleted. `pull_only` brings completion back and writes nothing.
fn decide_sync(
    todos: &[TodoWithReminder],
    found: &[FoundReminder],
    synced: &HashMap<String, bool>,
    scheme: &str,
    list_id: &str,
    pull_only: bool,
) -> SyncDecision {
    let tagged = index_found(found, scheme);
    let mut decision = SyncDecision {
        plan: RemindersPlan {
            list_id: list_id.to_string(),
            ..RemindersPlan::default()
        },
        ..SyncDecision::default()
    };
    for todo in todos {
        let id = todo.id.0.as_str();
        let last = synced.get(id).copied();
        let due = todo.due_date.as_deref().and_then(read_due_day);
        let Some(reminder) = tagged.get(id) else {
            if !pull_only && last.is_none() && !todo.completed {
                decision
                    .plan
                    .writes
                    .push(make_write(todo, None, due, todo.completed, scheme));
            }
            continue;
        };
        let reminders_changed = last.map_or(reminder.completed != todo.completed, |last| {
            reminder.completed != last && todo.completed == last
        });
        let completed = if reminders_changed {
            decision.completions.push((todo.id.clone(), reminder.completed));
            reminder.completed
        } else {
            todo.completed
        };
        let differs = reminder.completed != completed || reminder.title != todo.text || reminder.due != due;
        if differs && !pull_only {
            let write = make_write(todo, Some(reminder.reminder_id.clone()), due, completed, scheme);
            decision.plan.writes.push(write);
        } else if !differs {
            decision.agreed.push((id.to_string(), completed));
        }
    }
    if !pull_only {
        let ids: HashSet<&str> = todos.iter().map(|todo| todo.id.0.as_str()).collect();
        decision.plan.deletes = tagged
            .iter()
            .filter(|(todo_id, _)| !ids.contains(**todo_id))
            .map(|(_, reminder)| reminder.reminder_id.clone())
            .collect();
        decision.plan.deletes.sort();
    }
    decision
}

fn make_write(
    todo: &TodoWithReminder,
    reminder_id: Option<String>,
    due: Option<DueDay>,
    completed: bool,
    scheme: &str,
) -> ReminderWrite {
    ReminderWrite {
        todo_id: todo.id.0.clone(),
        reminder_id,
        title: todo.text.clone(),
        meeting_title: todo.meeting_title.clone(),
        url: make_todo_link(scheme, &todo.id.0),
        due,
        completed,
    }
}

/// One sync: completion changed in Reminders comes back to the to-dos, then (unless `pull_only`) the plan that brings
/// the list in line. None while the switch is off or no list is chosen. The plan's writes count as synced only when the
/// app confirms them (`confirm_reminders_written`).
pub async fn sync_reminders(
    store: &Store,
    setting: &IntegrationSetting,
    found: Vec<FoundReminder>,
    scheme: &str,
    pull_only: bool,
) -> Result<Option<RemindersPlan>> {
    let Some(list_id) = setting.list_id.clone().filter(|_| setting.enabled) else {
        return Ok(None);
    };
    let scheme = scheme.to_string();
    let decision = store
        .run_blocking(move |conn| {
            let todos = read_all_todos(conn)?;
            let mut synced = read_synced(conn)?;
            let decision = decide_sync(&todos, &found, &synced, &scheme, &list_id, pull_only);
            synced.extend(decision.agreed.iter().cloned());
            synced.extend(decision.completions.iter().map(|(id, done)| (id.0.clone(), *done)));
            let ids: HashSet<&str> = todos.iter().map(|todo| todo.id.0.as_str()).collect();
            synced.retain(|id, _| ids.contains(id.as_str()));
            write_synced(conn, &synced)?;
            Ok(decision)
        })
        .await?;
    for (id, completed) in decision.completions {
        meetings::set_todo_completed(store, id, completed).await?;
    }
    Ok(Some(decision.plan))
}

/// The writes the app saved to Reminders: their to-dos now count as synced, at the completion written.
pub async fn confirm_reminders_written(store: &Store, written: Vec<(String, bool)>) -> Result<()> {
    store
        .run_blocking(move |conn| {
            let mut synced = read_synced(conn)?;
            synced.extend(written);
            write_synced(conn, &synced)
        })
        .await
}

/// To-dos the Mac app had marked as sent (its old `UserDefaults` state), once: synced at their current completion.
pub async fn import_sent_todos(store: &Store, ids: Vec<String>) -> Result<()> {
    store
        .run_blocking(move |conn| {
            let todos = read_all_todos(conn)?;
            let mut synced = read_synced(conn)?;
            for todo in todos.iter().filter(|todo| ids.contains(&todo.id.0)) {
                synced.entry(todo.id.0.clone()).or_insert(todo.completed);
            }
            write_synced(conn, &synced)
        })
        .await
}

fn read_all_todos(conn: &Connection) -> Result<Vec<TodoWithReminder>> {
    Ok(list_todos_with_reminders(conn, None, None, Some(u32::MAX), None)?.0)
}

fn read_synced(conn: &Connection) -> Result<HashMap<String, bool>> {
    let text: Option<String> = conn
        .query_row("SELECT value FROM meta WHERE key = ?1", [SYNCED_KEY], |row| row.get(0))
        .optional()?;
    Ok(text
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default())
}

fn write_synced(conn: &Connection, synced: &HashMap<String, bool>) -> Result<()> {
    let sorted: std::collections::BTreeMap<&String, &bool> = synced.iter().collect();
    conn.execute(
        "INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        rusqlite::params![SYNCED_KEY, serde_json::to_string(&sorted)?],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meetings::todos::{TodoUpsertInput, get_todos};
    use crate::search::testing::open_test_store;

    async fn add_todo(store: &Store, id: &str, completed: bool) {
        let input = TodoUpsertInput {
            id: TodoId(id.into()),
            meeting_id: None,
            text: format!("Do {id}"),
            owner: None,
            due_date: Some("2026-12-24T00:00:00Z".into()),
            completed: Some(completed),
            source: None,
            created_at: None,
        };
        meetings::save_todo(store, input).await.unwrap();
    }

    const DUE: Option<DueDay> = Some(DueDay {
        year: 2026,
        month: 12,
        day: 24,
    });

    fn found(id: &str, todo: &str, completed: bool) -> FoundReminder {
        FoundReminder {
            reminder_id: id.into(),
            url: Some(make_todo_link("roci", todo)),
            title: format!("Do {todo}"),
            due: DUE,
            completed,
        }
    }

    async fn completed(store: &Store, id: &str) -> bool {
        let id = TodoId(id.into());
        store.run_blocking(move |conn| get_todos(conn, &[id])).await.unwrap()[0].completed
    }

    // T1: an open to-do gets a reminder (a done one never does) and, once the app confirms it, isn't re-created after
    // the user deletes it in Reminders; a reminder matching its to-do isn't rewritten; the reminder of a to-do that is
    // gone is deleted; nothing happens while the switch is off or no list is chosen.
    #[tokio::test]
    async fn reminders_are_created_once_written_when_they_differ_and_removed_with_their_todo() {
        let store = open_test_store();
        add_todo(&store, "a", false).await;
        add_todo(&store, "b", true).await;
        let on = IntegrationSetting {
            enabled: true,
            since: None,
            list_id: Some("list".into()),
        };
        let sync = |found: Vec<FoundReminder>, setting: IntegrationSetting| {
            let store = store.clone();
            async move { sync_reminders(&store, &setting, found, "roci", false).await.unwrap() }
        };
        assert_eq!(
            sync(
                vec![],
                IntegrationSetting {
                    enabled: false,
                    ..on.clone()
                }
            )
            .await,
            None
        );
        assert_eq!(
            sync(
                vec![],
                IntegrationSetting {
                    list_id: None,
                    ..on.clone()
                }
            )
            .await,
            None
        );

        let first = sync(vec![], on.clone()).await.unwrap();
        let ids: Vec<&str> = first.writes.iter().map(|w| w.todo_id.as_str()).collect();
        assert_eq!((ids, first.writes[0].due), (vec!["a"], DUE));
        // Not confirmed (the save failed): it's offered again.
        assert_eq!(sync(vec![], on.clone()).await.unwrap().writes.len(), 1);
        confirm_reminders_written(&store, vec![("a".into(), false)])
            .await
            .unwrap();
        assert!(sync(vec![], on.clone()).await.unwrap().writes.is_empty());

        let same = sync(vec![found("r1", "a", false), found("r9", "gone", false)], on.clone())
            .await
            .unwrap();
        assert!(same.writes.is_empty());
        assert_eq!(same.deletes, ["r9"]);
    }

    // T2: completion goes to the side that didn't change it: a tick in Reminders comes back to the to-do, a tick in the
    // app goes out to the reminder (not undone by the reminder's old value).
    #[tokio::test]
    async fn completion_follows_the_side_that_changed() {
        let store = open_test_store();
        add_todo(&store, "a", false).await;
        add_todo(&store, "b", false).await;
        confirm_reminders_written(&store, vec![("a".into(), false), ("b".into(), false)])
            .await
            .unwrap();
        let on = IntegrationSetting {
            enabled: true,
            since: None,
            list_id: Some("list".into()),
        };
        meetings::set_todo_completed(&store, TodoId("b".into()), true)
            .await
            .unwrap();
        let plan = sync_reminders(
            &store,
            &on,
            vec![found("r1", "a", true), found("r2", "b", false)],
            "roci",
            false,
        )
        .await
        .unwrap()
        .unwrap();
        assert!(completed(&store, "a").await);
        assert!(completed(&store, "b").await);
        let writes: Vec<(&str, bool)> = plan.writes.iter().map(|w| (w.todo_id.as_str(), w.completed)).collect();
        assert_eq!(writes, [("b", true)]);
    }
}
