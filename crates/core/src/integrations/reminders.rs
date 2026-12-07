//! Settings › Integrations › Reminders: two-way to-do ↔ Reminders sync while the switch is on. To-dos go to the chosen
//! list, each reminder tagged with its to-do's link (`<scheme>://todo/<id>`); completion made in Reminders comes back.
//! A to-do's reminder is created once: one the user deleted in Reminders isn't re-created on a later edit (the sent
//! to-dos are kept in `meta`). This module decides; the Mac app reads the list and applies the plan (EventKit).

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension};

use crate::Result;
use crate::meetings::todos::{TodoWithReminder, list_todos_with_reminders};
use crate::meetings::{self, TodoId};
use crate::settings::integrations::IntegrationSetting;
use crate::store::Store;

/// `meta` key: the to-dos that have had a reminder, as a JSON array of ids.
const SENT_KEY: &str = "reminders_sent_todo_ids";

/// A reminder the Mac app found in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundReminder {
    /// EventKit's id for it.
    pub reminder_id: String,
    pub url: Option<String>,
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
    pub reminder_id: Option<String>,
    pub title: String,
    pub notes: Option<String>,
    /// The to-do's link, which tags the reminder.
    pub url: String,
    pub due: Option<DueDay>,
    pub completed: bool,
}

/// What the Mac app does to the list: writes, then deletes (by reminder id).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemindersPlan {
    pub list_id: String,
    pub writes: Vec<ReminderWrite>,
    pub deletes: Vec<String>,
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

/// The completion each to-do takes from its reminder, where Reminders differs.
pub fn list_completion_changes(
    todos: &[TodoWithReminder],
    found: &[FoundReminder],
    scheme: &str,
) -> Vec<(TodoId, bool)> {
    let tagged = index_found(found, scheme);
    todos
        .iter()
        .filter_map(|todo| {
            let reminder = tagged.get(todo.id.0.as_str())?;
            (reminder.completed != todo.completed).then(|| (todo.id.clone(), reminder.completed))
        })
        .collect()
}

/// The writes and deletes that bring the list in line with the to-dos: a to-do with a reminder updates it; one never
/// sent and still open gets one; a reminder whose to-do is gone is deleted. Also the to-dos now sent.
pub fn plan_reminders(
    todos: &[TodoWithReminder],
    found: &[FoundReminder],
    sent: &HashSet<String>,
    scheme: &str,
    app_name: &str,
    list_id: &str,
) -> (RemindersPlan, Vec<String>) {
    let tagged = index_found(found, scheme);
    let mut plan = RemindersPlan {
        list_id: list_id.to_string(),
        ..RemindersPlan::default()
    };
    let mut newly_sent = Vec::new();
    for todo in todos {
        let existing = tagged.get(todo.id.0.as_str());
        if existing.is_none() && (sent.contains(&todo.id.0) || todo.completed) {
            continue;
        }
        plan.writes.push(ReminderWrite {
            reminder_id: existing.map(|reminder| reminder.reminder_id.clone()),
            title: todo.text.clone(),
            notes: todo
                .meeting_title
                .as_ref()
                .map(|title| format!("From “{title}” in {app_name}")),
            url: make_todo_link(scheme, &todo.id.0),
            due: todo.due_date.as_deref().and_then(read_due_day),
            completed: todo.completed,
        });
        newly_sent.push(todo.id.0.clone());
    }
    let ids: HashSet<&str> = todos.iter().map(|todo| todo.id.0.as_str()).collect();
    plan.deletes = tagged
        .iter()
        .filter(|(todo_id, _)| !ids.contains(**todo_id))
        .map(|(_, reminder)| reminder.reminder_id.clone())
        .collect();
    plan.deletes.sort();
    (plan, newly_sent)
}

/// One sync: completion made in Reminders comes back to the to-dos, then (unless `pull_only`) the plan that brings the
/// list in line. None while the switch is off or no list is chosen.
pub async fn sync_reminders(
    store: &Store,
    setting: &IntegrationSetting,
    found: Vec<FoundReminder>,
    scheme: &str,
    app_name: &str,
    pull_only: bool,
) -> Result<Option<RemindersPlan>> {
    let Some(list_id) = setting.list_id.clone().filter(|_| setting.enabled) else {
        return Ok(None);
    };
    let todos = store.run_blocking(|conn| read_all_todos(conn)).await?;
    for (id, completed) in list_completion_changes(&todos, &found, scheme) {
        meetings::set_todo_completed(store, id, completed).await?;
    }
    if pull_only {
        return Ok(Some(RemindersPlan {
            list_id,
            ..RemindersPlan::default()
        }));
    }
    let (scheme, app_name) = (scheme.to_string(), app_name.to_string());
    store
        .run_blocking(move |conn| {
            let todos = read_all_todos(conn)?;
            let mut sent = read_sent(conn)?;
            let (plan, newly_sent) = plan_reminders(&todos, &found, &sent, &scheme, &app_name, &list_id);
            if newly_sent.iter().any(|id| !sent.contains(id)) {
                sent.extend(newly_sent);
                write_sent(conn, &sent)?;
            }
            Ok(Some(plan))
        })
        .await
}

/// Adds to-dos the Mac app had marked as sent (its old `UserDefaults` state), once.
pub async fn import_sent_todos(store: &Store, ids: Vec<String>) -> Result<()> {
    store
        .run_blocking(move |conn| {
            let mut sent = read_sent(conn)?;
            sent.extend(ids);
            write_sent(conn, &sent)
        })
        .await
}

fn read_all_todos(conn: &Connection) -> Result<Vec<TodoWithReminder>> {
    Ok(list_todos_with_reminders(conn, None, None, Some(u32::MAX), None)?.0)
}

fn read_sent(conn: &Connection) -> Result<HashSet<String>> {
    let text: Option<String> = conn
        .query_row("SELECT value FROM meta WHERE key = ?1", [SENT_KEY], |row| row.get(0))
        .optional()?;
    Ok(text
        .and_then(|text| serde_json::from_str::<Vec<String>>(&text).ok())
        .map(HashSet::from_iter)
        .unwrap_or_default())
}

fn write_sent(conn: &Connection, sent: &HashSet<String>) -> Result<()> {
    let mut ids: Vec<&String> = sent.iter().collect();
    ids.sort();
    conn.execute(
        "INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        rusqlite::params![SENT_KEY, serde_json::to_string(&ids)?],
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

    fn found(id: &str, todo: &str, completed: bool) -> FoundReminder {
        FoundReminder {
            reminder_id: id.into(),
            url: Some(make_todo_link("roci", todo)),
            completed,
        }
    }

    // T1: an open to-do gets a reminder once (a done one never does); one the user deleted in Reminders isn't
    // re-created; completion made in Reminders comes back; the reminder of a to-do that is gone is deleted; nothing
    // happens while the switch is off or no list is chosen.
    #[tokio::test]
    async fn the_list_follows_the_todos_and_completion_comes_back() {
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
            async move {
                sync_reminders(&store, &setting, found, "roci", "Roci", false)
                    .await
                    .unwrap()
            }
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
        assert_eq!(
            first.writes,
            [ReminderWrite {
                reminder_id: None,
                title: "Do a".into(),
                notes: None,
                url: "roci://todo/a".into(),
                due: Some(DueDay {
                    year: 2026,
                    month: 12,
                    day: 24
                }),
                completed: false,
            }]
        );
        assert!(sync(vec![], on.clone()).await.unwrap().writes.is_empty());

        let next = sync(vec![found("r1", "a", true), found("r9", "gone", false)], on.clone())
            .await
            .unwrap();
        assert_eq!(next.writes[0].reminder_id.as_deref(), Some("r1"));
        assert!(next.writes[0].completed);
        assert_eq!(next.deletes, ["r9"]);
        let todo = store
            .run_blocking(|conn| get_todos(conn, &[TodoId("a".into())]))
            .await
            .unwrap();
        assert!(todo[0].completed);
    }
}
