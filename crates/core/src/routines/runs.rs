//! Runs: each time a routine ran or waits to, once per occasion, and how it ended.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use super::{RoutineId, RunId};
use crate::meetings::MeetingId;
use crate::sessions::SessionId;
use crate::sessions::chats::REPLIED;
use crate::sessions::items::ItemCursor;
use crate::{Error, Result};

/// A run cut off by a quit or a crash is tried this many times in all.
const MAX_ATTEMPTS: u32 = 2;
/// Why a run cut off twice failed; the app words it.
pub const INTERRUPTED: &str = "interrupted";

/// Most characters of a last result a run is given.
pub const MAX_LAST_RESULT_CHARS: u32 = 4_000;

/// What set a run off; a routine runs once for each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Occasion {
    /// A schedule's time.
    At(i64),
    /// A meeting's summary.
    Meeting(MeetingId),
    /// A calendar occurrence (`occurrence_key`).
    Event(String),
    /// Run Now.
    Manual(String),
}

impl Occasion {
    fn to_key(&self) -> String {
        match self {
            Self::At(ms) => format!("at:{ms}"),
            Self::Meeting(id) => format!("meeting:{id}"),
            Self::Event(occurrence) => format!("event:{occurrence}"),
            Self::Manual(id) => format!("manual:{id}"),
        }
    }

    /// The occasion a stored key names.
    pub fn from_key(key: &str) -> Option<Self> {
        let (kind, rest) = key.split_once(':')?;
        Some(match kind {
            "at" => Self::At(rest.parse().ok()?),
            "meeting" => Self::Meeting(MeetingId::from(rest)),
            "event" => Self::Event(rest.to_owned()),
            "manual" => Self::Manual(rest.to_owned()),
            _ => return None,
        })
    }

    fn meeting(&self) -> Option<&MeetingId> {
        match self {
            Self::Meeting(id) => Some(id),
            _ => None,
        }
    }

    /// The earlier runs this one builds on, as SQL over `r.occasion` and `?3`, and that value; None: it stands alone.
    fn match_earlier(&self) -> Option<(&'static str, String)> {
        match self {
            Self::At(_) | Self::Manual(_) => Some((
                "substr(r.occasion, 1, 3) = 'at:' OR substr(r.occasion, 1, 7) = ?3",
                "manual:".into(),
            )),
            // A recurring event's occurrences share its id.
            Self::Event(occurrence) => {
                let (event, _) = occurrence.rsplit_once('@')?;
                Some(("substr(r.occasion, 1, length(?3)) = ?3", format!("event:{event}@")))
            }
            Self::Meeting(_) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Queued,
    Running,
    Done,
    Failed,
    Stopped,
}

impl RunStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::Stopped => "stopped",
        }
    }

    fn from_stored(text: &str) -> Self {
        match text {
            "queued" => Self::Queued,
            "running" => Self::Running,
            "done" => Self::Done,
            "stopped" => Self::Stopped,
            _ => Self::Failed,
        }
    }

    pub fn is_live(self) -> bool {
        matches!(self, Self::Queued | Self::Running)
    }
}

/// One run, with what its chat adds: how many of its proposals still wait, and what it cost.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct Run {
    pub id: RunId,
    pub routine_id: RoutineId,
    pub routine_name: String,
    pub occasion: String,
    pub meeting_id: Option<MeetingId>,
    pub meeting_title: Option<String>,
    pub status: RunStatus,
    pub attempts: u32,
    /// None on a done run: there was nothing to report.
    pub headline: Option<String>,
    /// A stable code; the app words it.
    pub error: Option<String>,
    pub created_at: i64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
    pub seen_at: Option<i64>,
    /// Its chat; none before it starts, or once that was deleted.
    pub chat_id: Option<SessionId>,
    /// The user wrote in its chat: it is listed as one of their own.
    pub is_replied: bool,
    /// The proposals in its chat nobody has answered.
    pub waiting: u32,
    /// What its calls cost; none when no price is known.
    pub cost: Option<f64>,
}

/// The proposals still open in chat `c`, read from its messages: each answer is kept there alone.
/// The LIKE leaves out messages with none before their JSON is read.
const WAITING: &str = r#"(SELECT COUNT(*) FROM chat_messages m, json_each(m.data, '$.parts') p
    WHERE m.chat_id = c.id AND m.role = 'model' AND m.data LIKE '%"proposed"%'
      AND json_extract(p.value, '$.output.meta.proposed.decision') = 'proposed')"#;

fn run_sql(tail: &str) -> String {
    format!(
        "SELECT r.id, r.routine_id, w.name, r.occasion, r.meeting_id, t.title, r.status, r.attempts, r.headline, r.error,
                r.created_at, r.started_at, r.finished_at, r.seen_at, c.id, c.id IS NOT NULL AND {REPLIED}, {WAITING},
                (SELECT SUM(u.estimated_cost) FROM usage_log u WHERE u.session_id = c.id)
         FROM runs r JOIN routines w ON w.id = r.routine_id
         LEFT JOIN meetings t ON t.id = r.meeting_id
         LEFT JOIN chats c ON c.run_id = r.id {tail}"
    )
}

fn read_run(row: &Row<'_>) -> rusqlite::Result<Run> {
    Ok(Run {
        id: row.get(0)?,
        routine_id: row.get(1)?,
        routine_name: row.get(2)?,
        occasion: row.get(3)?,
        meeting_id: row.get(4)?,
        meeting_title: row.get(5)?,
        status: RunStatus::from_stored(&row.get::<_, String>(6)?),
        attempts: row.get(7)?,
        headline: row.get(8)?,
        error: row.get(9)?,
        created_at: row.get(10)?,
        started_at: row.get(11)?,
        finished_at: row.get(12)?,
        seen_at: row.get(13)?,
        chat_id: row.get(14)?,
        is_replied: row.get(15)?,
        waiting: row.get(16)?,
        cost: row.get(17)?,
    })
}

fn select_runs(conn: &Connection, tail: &str, params: impl rusqlite::Params) -> Result<Vec<Run>> {
    Ok(conn
        .prepare(&run_sql(tail))?
        .query_map(params, read_run)?
        .collect::<rusqlite::Result<_>>()?)
}

/// Queues a run of `routine` for `occasion`; None when it already ran or waits for it.
pub fn queue_run(conn: &Connection, routine: &RoutineId, occasion: &Occasion, now: i64) -> Result<Option<RunId>> {
    let id = RunId::new_random();
    let added = conn.execute(
        "INSERT INTO runs (id, routine_id, occasion, meeting_id, status, created_at)
         VALUES (?1, ?2, ?3, (SELECT id FROM meetings WHERE id = ?4), 'queued', ?5)
         ON CONFLICT(routine_id, occasion) DO NOTHING",
        params![id, routine, occasion.to_key(), occasion.meeting(), now],
    )?;
    Ok((added > 0).then_some(id))
}

/// Takes the run that has waited longest and marks it running; None when nothing waits.
pub fn claim_run(conn: &Connection, now: i64) -> Result<Option<Run>> {
    let id: Option<RunId> = conn
        .query_row(
            "UPDATE runs SET status = 'running', attempts = attempts + 1, started_at = ?1, error = NULL
             WHERE id = (SELECT id FROM runs WHERE status = 'queued' ORDER BY created_at, id LIMIT 1)
             RETURNING id",
            [now],
            |row| row.get(0),
        )
        .optional()?;
    id.map(|id| get_run(conn, &id)).transpose()
}

pub fn get_run(conn: &Connection, id: &RunId) -> Result<Run> {
    select_runs(conn, "WHERE r.id = ?1", [id])?
        .pop()
        .ok_or_else(|| Error::NotFound("That run was deleted".into()))
}

/// The run whose result `chat` is; None for the user's own chats.
pub fn find_chat_run(conn: &Connection, chat: &SessionId) -> Result<Option<Run>> {
    Ok(select_runs(conn, "WHERE c.id = ?1", [chat])?.pop())
}

/// The run whose result message `id` is in.
pub fn find_message_run(conn: &Connection, id: &str) -> Result<Option<Run>> {
    Ok(select_runs(
        conn,
        "WHERE c.id = (SELECT chat_id FROM chat_messages WHERE id = ?1)",
        [id],
    )?
    .pop())
}

/// What a routine last had to say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastResult {
    pub finished_at: i64,
    pub headline: String,
    /// The start of its answer, at most `MAX_LAST_RESULT_CHARS`; None once its chat was deleted.
    pub text: Option<String>,
}

/// The newest result before `run` that it builds on; runs that failed, stopped or had nothing to report are passed over.
pub fn find_last_result(conn: &Connection, run: &Run) -> Result<Option<LastResult>> {
    let Some((earlier, value)) = Occasion::from_key(&run.occasion).and_then(|occasion| occasion.match_earlier()) else {
        return Ok(None);
    };
    Ok(conn
        .query_row(
            &format!(
                "SELECT r.finished_at, r.headline,
                        (SELECT substr(m.text, 1, ?4) FROM chats c JOIN chat_messages m ON m.chat_id = c.id
                         WHERE c.run_id = r.id AND m.role = 'model' ORDER BY m.seq LIMIT 1)
                 FROM runs r
                 WHERE r.routine_id = ?1 AND r.created_at < ?2 AND r.status = 'done' AND r.headline IS NOT NULL AND ({earlier})
                 ORDER BY r.created_at DESC, r.id DESC LIMIT 1"
            ),
            params![run.routine_id, run.created_at, value, MAX_LAST_RESULT_CHARS],
            |row| {
                Ok(LastResult {
                    finished_at: row.get(0)?,
                    headline: row.get(1)?,
                    text: row.get(2)?,
                })
            },
        )
        .optional()?)
}

/// What a routine's runs say of it now.
#[derive(Debug, Clone, Default)]
pub struct RunsSummary {
    pub last: Option<Run>,
    /// One is working or queued.
    pub is_live: bool,
    /// The proposals waiting in all its results.
    pub waiting: u32,
}

/// Each routine's `RunsSummary`; one that never ran has none.
pub fn summarize_runs(conn: &Connection) -> Result<HashMap<RoutineId, RunsSummary>> {
    let newest = select_runs(
        conn,
        "WHERE r.id = (SELECT id FROM runs WHERE routine_id = r.routine_id ORDER BY created_at DESC, id DESC LIMIT 1)",
        [],
    )?;
    let mut found: HashMap<RoutineId, RunsSummary> = conn
        .prepare(&format!(
            "SELECT r.routine_id, MAX(r.status IN ('queued','running')), SUM({WAITING})
             FROM runs r LEFT JOIN chats c ON c.run_id = r.id GROUP BY r.routine_id"
        ))?
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                RunsSummary {
                    last: None,
                    is_live: row.get(1)?,
                    waiting: row.get(2)?,
                },
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    for run in newest {
        if let Some(summary) = found.get_mut(&run.routine_id) {
            summary.last = Some(run);
        }
    }
    Ok(found)
}

/// One page of a routine's runs, newest first, after `before`.
pub fn list_runs(conn: &Connection, routine: &RoutineId, before: Option<&ItemCursor>, limit: u32) -> Result<Vec<Run>> {
    let (at, id) = before.map_or((i64::MAX, String::new()), |c| (c.at, c.id.clone()));
    select_runs(
        conn,
        "WHERE r.routine_id = ?1 AND (r.created_at < ?2 OR (r.created_at = ?2 AND r.id < ?3))
         ORDER BY r.created_at DESC, r.id DESC LIMIT ?4",
        params![routine, at, id, limit],
    )
}

pub fn count_runs(conn: &Connection, routine: &RoutineId) -> Result<u32> {
    Ok(
        conn.query_row("SELECT COUNT(*) FROM runs WHERE routine_id = ?1", [routine], |row| {
            row.get(0)
        })?,
    )
}

/// The results the Agenda shows, newest first: ended with something to say, and not opened yet or still waiting for an answer.
pub fn list_new_results(conn: &Connection) -> Result<Vec<Run>> {
    select_runs(
        conn,
        &format!(
            "WHERE r.status IN ('done','failed') AND c.id IS NOT NULL
               AND ((r.seen_at IS NULL AND (r.headline IS NOT NULL OR r.status = 'failed')) OR {WAITING} > 0)
             ORDER BY r.finished_at DESC, r.id DESC"
        ),
        [],
    )
}

/// How a run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunEnd {
    /// Its headline; None when there was nothing to report.
    Done(Option<String>),
    /// A stable code.
    Failed(String),
    Stopped,
}

/// Ends a run that waits or works; one already ended stays as it is. Whether it changed.
pub fn finish_run(conn: &Connection, id: &RunId, end: &RunEnd, now: i64) -> Result<bool> {
    let (status, headline, error) = match end {
        RunEnd::Done(headline) => (RunStatus::Done, headline.as_deref(), None),
        RunEnd::Failed(code) => (RunStatus::Failed, None, Some(code.as_str())),
        RunEnd::Stopped => (RunStatus::Stopped, None, None),
    };
    let changed = conn.execute(
        "UPDATE runs SET status = ?2, headline = ?3, error = ?4, finished_at = ?5
         WHERE id = ?1 AND status IN ('queued','running')",
        params![id, status.as_str(), headline, error, now],
    )?;
    Ok(changed > 0)
}

/// Puts a failed or stopped run back in the queue, to answer in the chat it has; not once the user replied there.
pub fn requeue_run(conn: &Connection, id: &RunId) -> Result<()> {
    let changed = conn.execute(
        &format!(
            "UPDATE runs SET status = 'queued', attempts = 0, error = NULL, finished_at = NULL, seen_at = NULL
             WHERE id = ?1 AND status IN ('failed','stopped')
               AND NOT EXISTS (SELECT 1 FROM chats c WHERE c.run_id = runs.id AND {REPLIED})"
        ),
        [id],
    )?;
    if changed == 0 {
        return Err(Error::InvalidInput(
            "only a run that failed or stopped can be tried again".into(),
        ));
    }
    Ok(())
}

/// At launch: runs cut off by a quit or a crash wait again once, then count as failed.
pub fn recover_runs(conn: &Connection, now: i64) -> Result<()> {
    conn.execute(
        "UPDATE runs SET status = 'failed', error = ?1, finished_at = ?2 WHERE status = 'running' AND attempts >= ?3",
        params![INTERRUPTED, now, MAX_ATTEMPTS],
    )?;
    conn.execute("UPDATE runs SET status = 'queued' WHERE status = 'running'", [])?;
    Ok(())
}

pub fn mark_run_seen(conn: &Connection, id: &RunId, now: i64) -> Result<bool> {
    let changed = conn.execute(
        "UPDATE runs SET seen_at = ?2 WHERE id = ?1 AND seen_at IS NULL AND status IN ('done','failed','stopped')",
        params![id, now],
    )?;
    Ok(changed > 0)
}

/// What every routine's runs cost since `since`; calls with no known price aren't in it.
pub fn sum_run_cost(conn: &Connection, since: i64) -> Result<f64> {
    Ok(conn.query_row(
        "SELECT COALESCE(SUM(u.estimated_cost), 0) FROM usage_log u JOIN chats c ON c.id = u.session_id
         WHERE c.run_id IS NOT NULL AND u.timestamp >= ?1",
        [since],
        |row| row.get(0),
    )?)
}
