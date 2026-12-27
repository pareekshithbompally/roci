//! Routines: what to do (the user's words, a skill or both), when, and with which model and tools; `runs` keeps each run.

mod app_routines;
pub mod runs;
pub mod triggers;

use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::events::Event;
use crate::library::assets::remove_queued_files;
use crate::sessions::chats::REPLIED;
use crate::skills::SkillId;
use crate::store::Store;
use crate::{Error, Result, collapse_spaces, define_id, now_ms};

pub(crate) use app_routines::add_app_routines;
pub use app_routines::find_idle_morning_plan;
use triggers::Trigger;

define_id!(
    /// One routine.
    RoutineId
);
define_id!(
    /// One time a routine ran.
    RunId
);

pub const MAX_ROUTINE_NAME_CHARS: usize = 64;
pub const MAX_REQUEST_CHARS: usize = 2_000;
/// Most routines kept: every list reads them whole.
pub const MAX_ROUTINES: usize = 100;

/// What a routine may do with a tool; one it doesn't name isn't offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolGrant {
    /// It runs by itself.
    Allow,
    /// Its call waits on a card.
    Ask,
}

/// The tools a routine uses: a built-in tool by name, a connected app's as `server/tool`.
pub type ToolGrants = BTreeMap<String, ToolGrant>;

fn make_grants(tools: &[&str]) -> ToolGrants {
    tools
        .iter()
        .map(|tool| ((*tool).to_owned(), ToolGrant::Allow))
        .collect()
}

/// When a run's end is told in a notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Notify {
    #[default]
    Result,
    NeedsYou,
    Never,
}

impl Notify {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Result => "result",
            Self::NeedsYou => "needs_you",
            Self::Never => "never",
        }
    }

    fn from_stored(text: &str) -> Self {
        match text {
            "needs_you" => Self::NeedsYou,
            "never" => Self::Never,
            _ => Self::Result,
        }
    }
}

/// The skill a routine follows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct RoutineSkill {
    pub id: SkillId,
    pub name: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct Routine {
    pub id: RoutineId,
    pub name: String,
    pub skill: Option<RoutineSkill>,
    /// What it adds to its skill, or the whole job without one.
    pub request: Option<String>,
    /// None when what is stored can't be read: it is left alone, and the routine can't run until it is edited.
    pub trigger: Option<Trigger>,
    /// A model key; None runs on the chat model.
    pub model: Option<String>,
    /// None when what is stored can't be read, as `trigger`.
    pub tools: Option<ToolGrants>,
    pub notify: Notify,
    pub enabled: bool,
    pub next_run_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Routine {
    /// It as a draft that would change nothing; None when what is stored can't be read.
    pub fn to_draft(&self) -> Option<RoutineDraft> {
        Some(RoutineDraft {
            id: Some(self.id.clone()),
            name: self.name.clone(),
            skill_id: self.skill.as_ref().map(|skill| skill.id.clone()),
            request: self.request.clone(),
            trigger: self.trigger.clone()?,
            model: self.model.clone(),
            tools: self.tools.clone()?,
            notify: self.notify,
            enabled: self.enabled,
        })
    }
}

/// A routine to save: a new one (no `id`) or an edit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RoutineDraft {
    pub id: Option<RoutineId>,
    pub name: String,
    /// None: `request` says it all.
    pub skill_id: Option<SkillId>,
    pub request: Option<String>,
    pub trigger: Trigger,
    pub model: Option<String>,
    pub tools: ToolGrants,
    pub notify: Notify,
    pub enabled: bool,
}

/// Runs `write` on the blocking pool, then announces that routines changed.
pub async fn write_routines<T, F>(store: &Store, write: F) -> Result<T>
where
    T: Send + 'static,
    F: FnOnce(&mut Connection) -> Result<T> + Send + 'static,
{
    let written = store.write_blocking(write).await?;
    store.events().send_event(Event::RoutinesChanged);
    Ok(written)
}

fn select_routines(conn: &Connection, tail: &str, params: impl rusqlite::Params) -> Result<Vec<Routine>> {
    Ok(conn
        .prepare(&format!(
            "SELECT w.id, w.name, w.skill_id, s.name, s.enabled, w.request, w.starts_on, w.model, w.tools, w.notify,
                    w.enabled, w.next_run_at, w.created_at, w.updated_at
             FROM routines w LEFT JOIN skills s ON s.id = w.skill_id {tail}"
        ))?
        .query_map(params, read_routine)?
        .collect::<rusqlite::Result<_>>()?)
}

fn read_routine(row: &Row<'_>) -> rusqlite::Result<Routine> {
    let (trigger, tools): (String, String) = (row.get(6)?, row.get(8)?);
    let skill = match row.get::<_, Option<SkillId>>(2)? {
        Some(id) => Some(RoutineSkill {
            id,
            name: row.get(3)?,
            enabled: row.get(4)?,
        }),
        None => None,
    };
    Ok(Routine {
        id: row.get(0)?,
        name: row.get(1)?,
        skill,
        request: row.get(5)?,
        trigger: serde_json::from_str(&trigger).ok(),
        model: row.get(7)?,
        tools: serde_json::from_str(&tools).ok(),
        notify: Notify::from_stored(&row.get::<_, String>(9)?),
        enabled: row.get(10)?,
        next_run_at: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
    })
}

/// Every routine, the one that ran last first; one that never ran goes by when it was made.
pub fn list_routines(conn: &Connection) -> Result<Vec<Routine>> {
    select_routines(
        conn,
        "ORDER BY COALESCE((SELECT MAX(r.created_at) FROM runs r WHERE r.routine_id = w.id), w.created_at) DESC, w.id DESC",
        [],
    )
}

pub fn get_routine(conn: &Connection, id: &RoutineId) -> Result<Routine> {
    select_routines(conn, "WHERE w.id = ?1", [id])?
        .pop()
        .ok_or_else(|| Error::NotFound("That routine was deleted".into()))
}

/// The routines that use a skill, by name: it can't be deleted while there are any.
pub fn list_skill_routines(conn: &Connection, skill: &SkillId) -> Result<Vec<String>> {
    Ok(conn
        .prepare("SELECT name FROM routines WHERE skill_id = ?1 ORDER BY name COLLATE NOCASE")?
        .query_map([skill], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

/// The draft as it is kept; `InvalidInput` says what is wrong with it.
pub fn check_draft(draft: RoutineDraft) -> Result<RoutineDraft> {
    let name = collapse_spaces(&draft.name);
    if name.is_empty() || name.chars().count() > MAX_ROUTINE_NAME_CHARS {
        return Err(Error::InvalidInput(format!(
            "a routine needs a name of at most {MAX_ROUTINE_NAME_CHARS} characters"
        )));
    }
    let request = draft
        .request
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty());
    if request.is_none() && draft.skill_id.is_none() {
        return Err(Error::InvalidInput(
            "a routine needs a request saying what to do, or a skill".into(),
        ));
    }
    if request
        .as_ref()
        .is_some_and(|text| text.chars().count() > MAX_REQUEST_CHARS)
    {
        return Err(Error::InvalidInput(format!(
            "a routine's request is at most {MAX_REQUEST_CHARS} characters"
        )));
    }
    Ok(RoutineDraft {
        name,
        request,
        trigger: draft.trigger.check()?,
        ..draft
    })
}

/// Saves a routine inside the caller's transaction, its next time worked out from `now`.
pub fn save_routine(conn: &Connection, draft: RoutineDraft, now: i64) -> Result<RoutineId> {
    let draft = check_draft(draft)?;
    let next = draft.trigger.find_next(now, &jiff::tz::TimeZone::system());
    let (trigger, tools) = (
        serde_json::to_string(&draft.trigger)?,
        serde_json::to_string(&draft.tools)?,
    );
    let Some(id) = draft.id else {
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM routines", [], |row| row.get(0))?;
        if usize::try_from(count).unwrap_or(usize::MAX) >= MAX_ROUTINES {
            return Err(Error::InvalidInput(format!(
                "there can be at most {MAX_ROUTINES} routines"
            )));
        }
        let id = RoutineId::new_random();
        conn.execute(
            "INSERT INTO routines (id, name, skill_id, request, starts_on, model, tools, notify, enabled, next_run_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11)",
            params![id, draft.name, draft.skill_id, draft.request, trigger, draft.model, tools, draft.notify.as_str(), draft.enabled, next, now],
        )?;
        return Ok(id);
    };
    let changed = conn.execute(
        "UPDATE routines SET name = ?2, skill_id = ?3, request = ?4, starts_on = ?5, model = ?6, tools = ?7, notify = ?8,
            enabled = ?9, next_run_at = ?10, updated_at = ?11 WHERE id = ?1",
        params![id, draft.name, draft.skill_id, draft.request, trigger, draft.model, tools, draft.notify.as_str(), draft.enabled, next, now],
    )?;
    if changed == 0 {
        return Err(Error::NotFound("That routine was deleted".into()));
    }
    Ok(id)
}

/// Turns a routine on or off; turned on, it starts from now, never from a time it was off for.
pub fn set_routine_enabled(conn: &Connection, id: &RoutineId, enabled: bool, now: i64) -> Result<()> {
    let next = get_routine(conn, id)?
        .trigger
        .and_then(|trigger| trigger.find_next(now, &jiff::tz::TimeZone::system()));
    conn.execute(
        "UPDATE routines SET enabled = ?2, next_run_at = ?3, updated_at = ?4 WHERE id = ?1",
        params![id, enabled, next, now],
    )?;
    Ok(())
}

pub fn set_next_run(conn: &Connection, id: &RoutineId, at: Option<i64>) -> Result<()> {
    conn.execute("UPDATE routines SET next_run_at = ?2 WHERE id = ?1", params![id, at])?;
    Ok(())
}

/// What goes with a routine, for its confirmation; a result the user replied in stays as a chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct RoutineContents {
    pub runs: u32,
    pub results: u32,
    pub files: u32,
    pub kept_chats: u32,
}

pub fn count_routine_contents(conn: &Connection, id: &RoutineId) -> Result<RoutineContents> {
    Ok(conn.query_row(
        &format!(
            "WITH mine AS (SELECT c.id, {REPLIED} AS replied FROM chats c JOIN runs r ON r.id = c.run_id WHERE r.routine_id = ?1)
             SELECT (SELECT COUNT(*) FROM runs WHERE routine_id = ?1),
                    (SELECT COUNT(*) FROM mine WHERE NOT replied),
                    (SELECT COUNT(*) FROM assets WHERE chat_id IN (SELECT id FROM mine WHERE NOT replied)),
                    (SELECT COUNT(*) FROM mine WHERE replied)"
        ),
        [id],
        |row| {
            Ok(RoutineContents {
                runs: row.get(0)?,
                results: row.get(1)?,
                files: row.get(2)?,
                kept_chats: row.get(3)?,
            })
        },
    )?)
}

/// Deletes a routine with its runs, their chats and files; a chat the user replied in stays, as their own.
/// Returns the chats that went.
pub fn delete_routine_rows(conn: &Connection, id: &RoutineId) -> Result<Vec<String>> {
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        &format!(
            "UPDATE chats SET run_id = NULL WHERE id IN (
                SELECT c.id FROM chats c JOIN runs r ON r.id = c.run_id WHERE r.routine_id = ?1 AND {REPLIED})"
        ),
        [id],
    )?;
    let chats = tx
        .prepare("SELECT c.id FROM chats c JOIN runs r ON r.id = c.run_id WHERE r.routine_id = ?1")?
        .query_map([id], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    tx.execute("DELETE FROM routines WHERE id = ?1", [id])?;
    tx.commit()?;
    Ok(chats)
}

pub async fn delete_routine(store: &Store, id: RoutineId) -> Result<()> {
    let root = store.paths().app_data.clone();
    let chats = write_routines(store, move |conn| {
        let chats = delete_routine_rows(conn, &id)?;
        remove_queued_files(conn, &root);
        Ok(chats)
    })
    .await?;
    for session_id in chats {
        store.events().send_event(Event::ChatDeleted { session_id });
    }
    Ok(())
}

/// Brings every schedule up to `now`: each queues at most one missed run and gets its next time. Whether any was queued.
pub fn queue_due_schedules(conn: &Connection, now: i64, zone: &jiff::tz::TimeZone) -> Result<bool> {
    let tx = conn.unchecked_transaction()?;
    let mut queued = false;
    for routine in list_routines(&tx)? {
        let (Some(trigger), Some(due)) = (&routine.trigger, routine.next_run_at) else {
            continue;
        };
        if routine.enabled
            && due <= now
            && let Some(at) = trigger.find_owed(due, now, zone)
        {
            queued |= runs::queue_run(&tx, &routine.id, &runs::Occasion::At(at), now)?.is_some();
        }
        // Worked out again even when it isn't due: the clock or the time zone may have moved.
        let next = trigger.find_next(now, zone);
        if next != routine.next_run_at {
            set_next_run(&tx, &routine.id, next)?;
        }
    }
    tx.commit()?;
    Ok(queued)
}

/// Moves every schedule past `now` without running anything: what came due while all routines were paused is let go.
pub fn skip_due_schedules(conn: &Connection) -> Result<()> {
    let (now, zone) = (now_ms(), jiff::tz::TimeZone::system());
    let tx = conn.unchecked_transaction()?;
    for routine in list_routines(&tx)? {
        let next = routine
            .trigger
            .as_ref()
            .and_then(|trigger| trigger.find_next(now, &zone));
        set_next_run(&tx, &routine.id, next)?;
    }
    tx.commit()?;
    Ok(())
}

/// The soonest time a schedule that is on comes due.
pub fn find_next_due(conn: &Connection) -> Result<Option<i64>> {
    Ok(conn
        .query_row("SELECT MIN(next_run_at) FROM routines WHERE enabled = 1", [], |row| {
            row.get(0)
        })
        .optional()?
        .flatten())
}

#[cfg(test)]
mod tests {
    use super::runs::*;
    use super::*;
    use crate::search::testing::open_test_store;
    use jiff::tz::TimeZone;

    const DAY: i64 = 86_400_000;

    fn draft(trigger: Trigger) -> RoutineDraft {
        RoutineDraft {
            id: None,
            name: "Plan".into(),
            skill_id: Some(SkillId::from("app-morning-plan")),
            request: None,
            trigger,
            model: None,
            tools: make_grants(&["roci_todo"]),
            notify: Notify::Result,
            enabled: true,
        }
    }

    fn daily() -> Trigger {
        Trigger::Schedule {
            days: vec![1, 2, 3, 4, 5, 6, 7],
            hour: 8,
            minute: 0,
        }
    }

    fn save_chat_row(conn: &Connection, id: &str, run: &RunId, questions: u32) {
        conn.execute(
            "INSERT INTO chats (id, title, created_at, last_message_at, run_id) VALUES (?1, 'Plan', 1, 1, ?2)",
            params![id, run],
        )
        .unwrap();
        for n in 0..questions {
            conn.execute(
                "INSERT INTO chat_messages (id, chat_id, seq, role, created_at) VALUES (?1, ?2, ?3, 'user', 1)",
                params![format!("{id}-{n}"), id, n],
            )
            .unwrap();
        }
    }

    // A routine in the user's own words is lost from the list, or one with nothing to do is saved.
    #[test]
    fn a_routine_needs_its_own_words_or_a_skill() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                let bare = RoutineDraft {
                    skill_id: None,
                    ..draft(Trigger::ByHand)
                };
                assert!(save_routine(conn, bare.clone(), 1).is_err());
                let own = RoutineDraft {
                    request: Some("Tell me what is late".into()),
                    ..bare
                };
                let id = save_routine(conn, own.clone(), 1)?;
                let listed = list_routines(conn)?.into_iter().find(|routine| routine.id == id);
                let saved = listed.unwrap().to_draft().unwrap();
                assert_eq!(saved, RoutineDraft { id: Some(id), ..own });
                Ok(())
            })
            .unwrap();
    }

    // T1: one occasion runs a routine twice, or a Mac asleep for days wakes to a pile of runs.
    #[test]
    fn an_occasion_runs_once_and_missed_days_run_once() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                let after = save_routine(conn, draft(Trigger::SummaryReady), 1)?;
                let meeting = Occasion::Meeting("m".into());
                assert!(queue_run(conn, &after, &meeting, 1)?.is_some());
                assert!(queue_run(conn, &after, &meeting, 2)?.is_none());

                let plan = save_routine(conn, draft(daily()), 0)?;
                let due = get_routine(conn, &plan)?.next_run_at.unwrap();
                let now = due + 3 * DAY + 3_600_000;
                assert!(queue_due_schedules(conn, now, &TimeZone::system())?);
                assert!(!queue_due_schedules(conn, now, &TimeZone::system())?);
                assert_eq!(count_runs(conn, &plan)?, 1);
                assert!(get_routine(conn, &plan)?.next_run_at.unwrap() > now);
                Ok(())
            })
            .unwrap();
    }

    // T2: a run cut off by a crash is lost, or tries for ever.
    #[test]
    fn a_cut_off_run_is_tried_again_once() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                let id = save_routine(conn, draft(Trigger::ByHand), 1)?;
                let run = queue_run(conn, &id, &Occasion::Manual("a".into()), 1)?.unwrap();
                assert_eq!(claim_run(conn, 2)?.unwrap().id, run);
                assert!(claim_run(conn, 2)?.is_none());
                recover_runs(conn, 3)?;
                assert_eq!(claim_run(conn, 4)?.unwrap().attempts, 2);
                recover_runs(conn, 5)?;
                let ended = get_run(conn, &run)?;
                assert_eq!(
                    (ended.status, ended.error.as_deref()),
                    (RunStatus::Failed, Some(INTERRUPTED))
                );
                Ok(())
            })
            .unwrap();
    }

    // T3: deleting a routine takes a chat the user wrote in, or leaves its other results behind.
    #[test]
    fn deleting_a_routine_keeps_a_chat_the_user_replied_in() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                let id = save_routine(conn, draft(Trigger::ByHand), 1)?;
                for (chat, questions) in [("quiet", 1), ("replied", 2)] {
                    let run = queue_run(conn, &id, &Occasion::Manual(chat.into()), 1)?.unwrap();
                    save_chat_row(conn, chat, &run, questions);
                }
                let contents = count_routine_contents(conn, &id)?;
                assert_eq!((contents.runs, contents.results, contents.kept_chats), (2, 1, 1));
                assert_eq!(delete_routine_rows(conn, &id)?, ["quiet"]);
                let left: Vec<String> = conn
                    .prepare("SELECT id FROM chats")?
                    .query_map([], |row| row.get(0))?
                    .collect::<rusqlite::Result<_>>()?;
                assert_eq!(left, ["replied"]);
                Ok(())
            })
            .unwrap();
    }

    // T5: a run is given a failed, quiet or unrelated run's words, or a later reply instead of the result.
    #[test]
    fn a_run_builds_on_the_last_result_of_its_own_kind() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                let id = save_routine(conn, draft(Trigger::ByHand), 1)?;
                let end = |occasion: Occasion, at: i64, end: RunEnd| -> Result<RunId> {
                    let run = queue_run(conn, &id, &occasion, at)?.unwrap();
                    finish_run(conn, &run, &end, at)?;
                    Ok(run)
                };
                let said = |line: &str| RunEnd::Done(Some(line.into()));
                let first = end(Occasion::At(1), 1, said("2 late"))?;
                save_chat_row(conn, "chat", &first, 1);
                for (seq, text) in [(1, "The result"), (3, "Later chat")] {
                    conn.execute(
                        "INSERT INTO chat_messages (id, chat_id, seq, role, text, created_at) VALUES (?1, 'chat', ?2, 'model', ?1, 1)",
                        params![text, seq],
                    )?;
                }
                end(Occasion::At(2), 2, RunEnd::Done(None))?;
                end(Occasion::At(3), 3, RunEnd::Failed("internal".into()))?;
                end(Occasion::Event("weekly@10".into()), 4, said("Weekly brief"))?;
                end(Occasion::Event("other@11".into()), 5, said("Other brief"))?;

                let find = |occasion: Occasion| -> Result<Option<LastResult>> {
                    let run = queue_run(conn, &id, &occasion, 9)?.unwrap();
                    find_last_result(conn, &get_run(conn, &run)?)
                };
                let last = find(Occasion::At(9))?.unwrap();
                assert_eq!((last.headline.as_str(), last.text.as_deref()), ("2 late", Some("The result")));
                let brief = find(Occasion::Event("weekly@99".into()))?.unwrap();
                assert_eq!((brief.headline.as_str(), brief.text), ("Weekly brief", None));
                assert!(find(Occasion::Meeting("m".into()))?.is_none());
                Ok(())
            })
            .unwrap();
    }

    // T4: a result leaves the Agenda while something in it still waits for the user.
    #[test]
    fn a_result_stays_new_until_it_is_seen_and_answered() {
        let store = open_test_store();
        store
            .write_now(|conn| {
                let id = save_routine(conn, draft(Trigger::ByHand), 1)?;
                let run = queue_run(conn, &id, &Occasion::Manual("a".into()), 1)?.unwrap();
                save_chat_row(conn, "chat", &run, 1);
                conn.execute(
                    "INSERT INTO chat_messages (id, chat_id, seq, role, data, created_at) VALUES ('r', 'chat', 5, 'model', ?1, 1)",
                    [r#"{"parts":[{"type":"text"},{"output":{"meta":{"proposed":{"decision":"proposed"}}}}]}"#],
                )?;
                claim_run(conn, 2)?;
                assert!(finish_run(conn, &run, &RunEnd::Done(Some("2 late".into())), 3)?);
                mark_run_seen(conn, &run, 4)?;
                assert_eq!(list_new_results(conn)?[0].waiting, 1);
                conn.execute("UPDATE chat_messages SET data = replace(data, '\"decision\":\"proposed\"', '\"decision\":\"declined\"')", [])?;
                assert!(list_new_results(conn)?.is_empty());
                Ok(())
            })
            .unwrap();
    }
}
