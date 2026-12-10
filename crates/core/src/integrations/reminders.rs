//! Two-way to-do ↔ Reminders sync (title, due, done; rules in docs/plans/todos.md); the Mac app applies it (EventKit).

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension};

use serde::{Deserialize, Serialize};

use crate::Result;
use crate::meetings;
use crate::meetings::due::TodoDue;
use crate::meetings::todos::{self, TodoUpsertInput, TodoWithReminder, list_todos_with_reminders};
use crate::settings::integrations::IntegrationSetting;
use crate::store::Store;

/// `meta` key: each synced to-do as both sides last agreed, a JSON object of id → `Agreed`.
const SYNCED_KEY: &str = "reminders_synced";

/// A to-do as both sides last agreed. Older builds kept only completion (a bare bool): its title and due are unknown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
enum Agreed {
    Fields {
        title: String,
        due: Option<TodoDue>,
        completed: bool,
    },
    Completed(bool),
}

impl Agreed {
    fn completed(&self) -> bool {
        match self {
            Self::Fields { completed, .. } | Self::Completed(completed) => *completed,
        }
    }
}

/// A reminder the Mac app found in the list, as it is there now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundReminder {
    /// EventKit's id for it.
    pub reminder_id: String,
    pub url: Option<String>,
    pub title: String,
    pub due: Option<TodoDue>,
    pub completed: bool,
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
    pub due: Option<TodoDue>,
    pub completed: bool,
}

/// What the Mac app does to the list: writes, then deletes (by reminder id); then it confirms the writes it saved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemindersPlan {
    pub list_id: String,
    pub writes: Vec<ReminderWrite>,
    pub deletes: Vec<String>,
}

/// One sync's decisions: what the to-dos take from Reminders, the plan for the list, and what both sides agree on.
#[derive(Debug, Default)]
struct SyncDecision {
    pulled: Vec<TodoUpsertInput>,
    plan: RemindersPlan,
    agreed: Vec<(String, Agreed)>,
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

/// The tagged reminders in the list, by to-do id.
fn index_found<'a>(found: &'a [FoundReminder], scheme: &str) -> HashMap<&'a str, &'a FoundReminder> {
    found
        .iter()
        .filter_map(|reminder| Some((read_todo_link(reminder.url.as_deref()?, scheme)?, reminder)))
        .collect()
}

/// The value a field takes: Reminders' when only Reminders changed it since they last agreed, else the to-do's.
fn merge_field<T: PartialEq + Clone>(last: Option<&T>, reminder: &T, todo: &T) -> T {
    match last {
        Some(was) if reminder != was && todo == was => reminder.clone(),
        _ => todo.clone(),
    }
}

/// The sync's decisions, per field by `merge_field`; the rules are in the module comment and docs/plans/todos.md.
fn decide_sync(
    todos: &[TodoWithReminder],
    found: &[FoundReminder],
    synced: &HashMap<String, Agreed>,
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
        let last = synced.get(id);
        let todo_due = todo.due_date.as_deref().and_then(TodoDue::read);
        let Some(reminder) = tagged.get(id) else {
            if !pull_only && last.is_none() && !todo.completed {
                let write = make_write(todo, None, todo.text.clone(), todo_due, false, scheme);
                decision.plan.writes.push(write);
            }
            continue;
        };
        let (last_title, last_due) = match last {
            Some(Agreed::Fields { title, due, .. }) => (Some(title), Some(due)),
            _ => (None, None),
        };
        let title = merge_field(last_title, &reminder.title, &todo.text);
        let due = merge_field(last_due, &reminder.due, &todo_due);
        let completed = match last {
            Some(agreed) => merge_field(Some(&agreed.completed()), &reminder.completed, &todo.completed),
            None => reminder.completed,
        };
        if title != todo.text || due != todo_due || completed != todo.completed {
            decision.pulled.push(TodoUpsertInput {
                id: todo.id.clone(),
                meeting_id: todo.meeting_id.clone(),
                text: title.clone(),
                owner: todo.owner.clone(),
                // The to-do's own due stays as stored (even text naming no date); only Reminders' new one is formatted.
                due_date: if due == todo_due {
                    todo.due_date.clone()
                } else {
                    due.map(|due| due.format())
                },
                completed: Some(completed),
                source: Some(todo.source.clone()),
                created_at: Some(todo.created_at),
            });
        }
        let differs = reminder.completed != completed || reminder.title != title || reminder.due != due;
        if differs && !pull_only {
            let write = make_write(todo, Some(reminder.reminder_id.clone()), title, due, completed, scheme);
            decision.plan.writes.push(write);
        } else if !differs {
            decision
                .agreed
                .push((id.to_string(), Agreed::Fields { title, due, completed }));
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
    title: String,
    due: Option<TodoDue>,
    completed: bool,
    scheme: &str,
) -> ReminderWrite {
    ReminderWrite {
        todo_id: todo.id.0.clone(),
        reminder_id,
        title,
        meeting_title: todo.meeting_title.clone(),
        url: make_todo_link(scheme, &todo.id.0),
        due,
        completed,
    }
}

/// One sync: Reminders' changes come back, then (unless `pull_only`) the plan for the list; None while it's off.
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
        .write_blocking(move |conn| {
            let todos = read_all_todos(conn)?;
            let mut synced = read_synced(conn)?;
            let decision = decide_sync(&todos, &found, &synced, &scheme, &list_id, pull_only);
            // Pulled under the same lock as the read, so no edit or delete made since can be undone by it.
            for input in &decision.pulled {
                todos::save_todo(conn, input)?;
            }
            synced.extend(decision.agreed.iter().cloned());
            let ids: HashSet<&str> = todos.iter().map(|todo| todo.id.0.as_str()).collect();
            synced.retain(|id, _| ids.contains(id.as_str()));
            write_synced(conn, &synced)?;
            Ok(decision)
        })
        .await?;
    for input in &decision.pulled {
        if let Some(meeting_id) = &input.meeting_id {
            meetings::announce_meeting(store, meeting_id);
        }
    }
    meetings::announce_todos(store, decision.pulled.into_iter().map(|input| input.id.0).collect());
    Ok(Some(decision.plan))
}

/// The writes the app saved to Reminders: their to-dos now count as synced, as written.
pub async fn confirm_reminders_written(store: &Store, written: Vec<ReminderWrite>) -> Result<()> {
    store
        .write_blocking(move |conn| {
            let mut synced = read_synced(conn)?;
            synced.extend(written.into_iter().map(|write| {
                let agreed = Agreed::Fields {
                    title: write.title,
                    due: write.due,
                    completed: write.completed,
                };
                (write.todo_id, agreed)
            }));
            write_synced(conn, &synced)
        })
        .await
}

/// To-dos the Mac app had marked as sent (its old `UserDefaults` state), once: synced at their current completion.
pub async fn import_sent_todos(store: &Store, ids: Vec<String>) -> Result<()> {
    store
        .write_blocking(move |conn| {
            let todos = read_all_todos(conn)?;
            let mut synced = read_synced(conn)?;
            for todo in todos.iter().filter(|todo| ids.contains(&todo.id.0)) {
                synced
                    .entry(todo.id.0.clone())
                    .or_insert(Agreed::Completed(todo.completed));
            }
            write_synced(conn, &synced)
        })
        .await
}

fn read_all_todos(conn: &Connection) -> Result<Vec<TodoWithReminder>> {
    Ok(list_todos_with_reminders(conn, None, None, Some(u32::MAX), None)?.0)
}

fn read_synced(conn: &Connection) -> Result<HashMap<String, Agreed>> {
    let text: Option<String> = conn
        .query_row("SELECT value FROM meta WHERE key = ?1", [SYNCED_KEY], |row| row.get(0))
        .optional()?;
    Ok(text
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default())
}

fn write_synced(conn: &Connection, synced: &HashMap<String, Agreed>) -> Result<()> {
    let sorted: std::collections::BTreeMap<&String, &Agreed> = synced.iter().collect();
    conn.execute(
        "INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        rusqlite::params![SYNCED_KEY, serde_json::to_string(&sorted)?],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meetings::TodoId;
    use crate::meetings::due::DueTime;
    use crate::meetings::todos::get_todos;
    use crate::search::testing::open_test_store;

    async fn add_todo(store: &Store, id: &str, completed: bool) {
        let input = TodoUpsertInput {
            id: TodoId(id.into()),
            meeting_id: None,
            text: format!("Do {id}"),
            owner: None,
            due_date: Some("2026-12-24".into()),
            completed: Some(completed),
            source: None,
            created_at: None,
        };
        meetings::save_todo(store, input).await.unwrap();
    }

    const DUE: Option<TodoDue> = Some(TodoDue {
        year: 2026,
        month: 12,
        day: 24,
        time: None,
    });

    fn on() -> IntegrationSetting {
        IntegrationSetting {
            enabled: true,
            since: None,
            list_id: Some("list".into()),
        }
    }

    /// The app saved these to-dos' reminders as they are now.
    async fn confirm(store: &Store, ids: &[&str]) {
        let ids: Vec<TodoId> = ids.iter().map(|id| TodoId((*id).into())).collect();
        let todos = store.write_blocking(move |conn| get_todos(conn, &ids)).await.unwrap();
        let writes = todos
            .iter()
            .map(|todo| make_write(todo, None, todo.text.clone(), DUE, todo.completed, "roci"))
            .collect();
        confirm_reminders_written(store, writes).await.unwrap();
    }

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
        store.write_blocking(move |conn| get_todos(conn, &[id])).await.unwrap()[0].completed
    }

    // T1: open to-dos get a reminder once (not re-created after a delete there); gone to-dos lose theirs; off does nothing.
    #[tokio::test]
    async fn reminders_are_created_once_written_when_they_differ_and_removed_with_their_todo() {
        let store = open_test_store();
        add_todo(&store, "a", false).await;
        add_todo(&store, "b", true).await;
        let on = on();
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
        confirm(&store, &["a"]).await;
        assert!(sync(vec![], on.clone()).await.unwrap().writes.is_empty());

        let same = sync(vec![found("r1", "a", false), found("r9", "gone", false)], on.clone())
            .await
            .unwrap();
        assert!(same.writes.is_empty());
        assert_eq!(same.deletes, ["r9"]);
    }

    // T2: a tick goes to the side that didn't make it (an app tick isn't undone by Reminders' old value), and is announced.
    #[tokio::test]
    async fn completion_follows_the_side_that_changed() {
        let store = open_test_store();
        add_todo(&store, "a", false).await;
        add_todo(&store, "b", false).await;
        confirm(&store, &["a", "b"]).await;
        let on = on();
        let mut events = store.events().subscribe_events();
        meetings::set_todo_completed(&store, TodoId("b".into()), true)
            .await
            .unwrap();
        // A to-do of its own announces its change too: the lists and this sync follow it.
        let changed = crate::events::Event::TodosChanged {
            todo_ids: vec!["b".into()],
        };
        assert_eq!(events.try_recv().unwrap(), changed);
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

    // T3: title and timed due changed only in Reminders come back; both changed → the app's; old records → the app's.
    #[tokio::test]
    async fn title_and_due_follow_the_side_that_changed() {
        let store = open_test_store();
        add_todo(&store, "a", false).await;
        add_todo(&store, "b", false).await;
        confirm(&store, &["a", "b"]).await;
        let at_nine = Some(TodoDue {
            time: Some(DueTime { hour: 9, minute: 30 }),
            ..DUE.unwrap()
        });
        let mut moved = found("r1", "a", false);
        moved.title = "Do a today".into();
        moved.due = at_nine;
        let mut both = found("r2", "b", false);
        both.title = "Reminders' b".into();
        meetings::save_todo(
            &store,
            TodoUpsertInput {
                id: TodoId("b".into()),
                meeting_id: None,
                text: "App's b".into(),
                owner: None,
                due_date: Some("2026-12-24".into()),
                completed: Some(false),
                source: None,
                created_at: None,
            },
        )
        .await
        .unwrap();

        let plan = sync_reminders(&store, &on(), vec![moved, both], "roci", false)
            .await
            .unwrap()
            .unwrap();
        let ids = vec![TodoId("a".into())];
        let a = store
            .write_blocking(move |conn| get_todos(conn, &ids))
            .await
            .unwrap()
            .remove(0);
        assert_eq!(
            (a.text.as_str(), a.due_date.as_deref()),
            ("Do a today", Some("2026-12-24T09:30"))
        );
        let writes: Vec<(&str, &str)> = plan
            .writes
            .iter()
            .map(|w| (w.todo_id.as_str(), w.title.as_str()))
            .collect();
        assert_eq!(writes, [("b", "App's b")]);

        store
            .write_blocking(|conn| write_synced(conn, &HashMap::from([("b".to_string(), Agreed::Completed(false))])))
            .await
            .unwrap();
        let mut renamed = found("r2", "b", false);
        renamed.title = "Old title".into();
        let plan = sync_reminders(&store, &on(), vec![renamed], "roci", false)
            .await
            .unwrap()
            .unwrap();
        let b = plan.writes.iter().find(|w| w.todo_id == "b").unwrap();
        assert_eq!(b.title, "App's b");
    }
}
