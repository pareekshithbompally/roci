//! A meeting's pipeline steps, owned here: a step starts only when that meeting runs none, every start is counted.

use parking_lot::Mutex;
use rusqlite::{Connection, OptionalExtension};
use serde::Deserialize;

use crate::meetings::MeetingId;
use crate::meetings::records::{MeetingStatus, set_meeting_status};
use crate::{Error, Result, now_ms};

/// Automatic restarts of one step at launch; after this many the meeting waits for Retry.
const MAX_STEP_ATTEMPTS: i64 = 2;

/// Where a finished meeting is: a step run again from here that doesn't finish leaves it here, its text as it was.
const READY: &str = "ready";

/// Meetings with a step running in this app session; empty at launch.
static RUNNING: Mutex<Vec<MeetingId>> = parking_lot::const_mutex(Vec::new());

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Transcribe,
    Summarize,
}

impl Step {
    fn working(self) -> &'static str {
        match self {
            Step::Transcribe => "transcribing",
            Step::Summarize => "summarizing",
        }
    }

    /// Where a cancelled step leaves the meeting: waiting for the step again.
    fn waiting(self) -> &'static str {
        match self {
            Step::Transcribe => "captured",
            Step::Summarize => "transcribed",
        }
    }

    /// The step a meeting in `status` is running, if any.
    fn running_in(status: &str) -> Option<Self> {
        match status {
            "transcribing" => Some(Step::Transcribe),
            "summarizing" => Some(Step::Summarize),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Step::Transcribe => "transcribe",
            Step::Summarize => "summarize",
        }
    }
}

/// How a step ended. `Done`: its save already moved the meeting on (`transcribed` / `ready`).
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StepEnd {
    Done,
    Cancelled,
    /// It failed; `needs_setup` when setting up AI (a model or key) fixes it.
    Failed {
        error: String,
        needs_setup: bool,
    },
}

/// Starts `step`; false when this meeting already runs a step (the caller leaves it alone).
pub fn begin_step(conn: &Connection, id: &MeetingId, step: Step) -> Result<bool> {
    let mut active = RUNNING.lock();
    if active.contains(id) {
        return Ok(false);
    }
    // A redo a quit cut off is still one when its step starts again.
    conn.execute(
        "UPDATE meetings SET step_attempts = step_attempts + 1,
             redoing = (status = 'ready' OR (redoing AND status IN ('transcribing', 'summarizing')))
         WHERE id = ?1",
        [id],
    )?;
    set_meeting_status(conn, id, &MeetingStatus::at(step.working()))?;
    active.push(id.clone());
    Ok(true)
}

pub fn end_step(conn: &Connection, id: &MeetingId, step: Step, end: &StepEnd) -> Result<()> {
    RUNNING.lock().retain(|m| m != id);
    let redoing = is_redoing(conn, id)?;
    // a step that ended (any way) was not cut off: only starts a quit interrupted count toward the launch limit
    conn.execute("UPDATE meetings SET step_attempts = 0, redoing = 0 WHERE id = ?1", [id])?;
    match end {
        StepEnd::Done => Ok(()),
        StepEnd::Cancelled | StepEnd::Failed { .. } if redoing => {
            set_meeting_status(conn, id, &MeetingStatus::at(READY))
        }
        StepEnd::Cancelled => set_meeting_status(conn, id, &MeetingStatus::at(step.waiting())),
        StepEnd::Failed { error, needs_setup } => set_meeting_status(
            conn,
            id,
            &MeetingStatus::failed(step.name(), error.clone()).needing_setup(*needs_setup),
        ),
    }
}

/// Whether the step the meeting is in runs a finished meeting again.
pub(crate) fn is_redoing(conn: &Connection, id: &MeetingId) -> Result<bool> {
    let redoing = conn
        .query_row(
            "SELECT redoing AND status IN ('transcribing', 'summarizing') FROM meetings WHERE id = ?1",
            [id],
            |row| row.get(0),
        )
        .optional()?;
    Ok(redoing.unwrap_or(false))
}

/// Refuses a change to a meeting's text while a step is writing it.
pub(crate) fn refuse_while_running(id: &MeetingId) -> Result<()> {
    if RUNNING.lock().contains(id) {
        return Err(Error::Conflict("This meeting is already being worked on.".into()));
    }
    Ok(())
}

pub fn rename_meeting(conn: &Connection, id: &MeetingId, title: &str) -> Result<()> {
    let changed = conn.execute(
        "UPDATE meetings SET title = ?2, title_source = 'user', updated_at = ?3 WHERE id = ?1",
        rusqlite::params![id, title, now_ms()],
    )?;
    if changed == 0 {
        return Err(Error::NotFound("Meeting not found".into()));
    }
    Ok(())
}

/// At launch: every meeting a quit or crash left mid-step.
pub fn recover_interrupted_meetings(conn: &Connection) -> Result<(Vec<MeetingId>, Vec<MeetingId>)> {
    let mut stmt = conn.prepare(
        "SELECT id, status, step_attempts FROM meetings WHERE status IN ('transcribing', 'summarizing') ORDER BY created_at",
    )?;
    let cut_off: Vec<(MeetingId, String, i64)> = stmt
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    RUNNING.lock().retain(|m| !cut_off.iter().any(|(id, _, _)| id == m));
    let (mut resumable, mut failed) = (Vec::new(), Vec::new());
    for (id, status, attempts) in cut_off {
        let Some(step) = Step::running_in(&status) else {
            continue;
        };
        if attempts < MAX_STEP_ATTEMPTS {
            resumable.push(id);
            continue;
        }
        let left_at = if is_redoing(conn, &id)? {
            MeetingStatus::at(READY)
        } else {
            MeetingStatus::failed(step.name(), "It stopped before finishing twice. Try again.")
        };
        set_meeting_status(conn, &id, &left_at)?;
        failed.push(id);
    }
    Ok((resumable, failed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meetings::TodoId;
    use crate::meetings::open_test_db;
    use crate::meetings::records::{MeetingCreateInput, create_meeting};
    use crate::meetings::transcripts::tests::save_test_summary;

    fn meeting(conn: &Connection, id: &str, status: &str, calendar: Option<&str>) {
        create_meeting(
            conn,
            &MeetingCreateInput {
                id: id.into(),
                title: "Recording".into(),
                status: status.into(),
                input_source: None,
                recording_filename: None,
                calendar_event_id: calendar.map(Into::into),
                calendar_meta: None,
                created_at: None,
                transcript: None,
            },
        )
        .expect("create");
    }

    fn field(conn: &Connection, id: &str, column: &str) -> String {
        conn.query_row(
            &format!("SELECT CAST({column} AS TEXT) FROM meetings WHERE id = ?1"),
            [id],
            |r| r.get(0),
        )
        .optional()
        .expect("query")
        .expect("row")
    }

    fn ids(list: &[&str]) -> Vec<MeetingId> {
        list.iter().map(|id| MeetingId::from(*id)).collect()
    }

    #[test]
    fn a_meeting_runs_one_step_at_a_time() {
        let conn = open_test_db();
        let id = MeetingId::from("m-one-step");
        meeting(&conn, "m-one-step", "captured", None);
        assert!(begin_step(&conn, &id, Step::Transcribe).expect("begin"));
        assert!(
            !begin_step(&conn, &id, Step::Transcribe).expect("second begin"),
            "a second run must be refused"
        );
        assert_eq!(field(&conn, "m-one-step", "status"), "transcribing");
        end_step(&conn, &id, Step::Transcribe, &StepEnd::Cancelled).expect("end");
        assert_eq!(field(&conn, "m-one-step", "status"), "captured");
        assert!(begin_step(&conn, &id, Step::Transcribe).expect("begin again"));
        end_step(
            &conn,
            &id,
            Step::Transcribe,
            &StepEnd::Failed {
                error: "No key".into(),
                needs_setup: true,
            },
        )
        .expect("fail");
        assert_eq!(field(&conn, "m-one-step", "status"), "failed");
        assert_eq!(field(&conn, "m-one-step", "failed_step"), "transcribe");
    }

    // A redo that is cancelled or fails calls a meeting that still has its text "not transcribed".
    #[test]
    fn a_redo_that_doesnt_finish_leaves_the_meeting_ready() {
        let conn = open_test_db();
        let id = MeetingId::from("m-redo");
        meeting(&conn, "m-redo", "ready", None);
        let failed = StepEnd::Failed {
            error: "offline".into(),
            needs_setup: false,
        };
        for (step, end) in [(Step::Transcribe, StepEnd::Cancelled), (Step::Summarize, failed)] {
            assert!(begin_step(&conn, &id, step).expect("begin"));
            end_step(&conn, &id, step, &end).expect("end");
            assert_eq!(field(&conn, "m-redo", "status"), "ready");
        }
    }

    // A quit mid-redo forgets the meeting was finished: its good text is replaced unkept, or it ends as failed.
    #[test]
    fn a_redo_cut_off_by_a_quit_is_still_a_redo() {
        let conn = open_test_db();
        let id = MeetingId::from("m-cut-redo");
        meeting(&conn, "m-cut-redo", "ready", None);
        begin_step(&conn, &id, Step::Transcribe).expect("redo");
        assert_eq!(
            recover_interrupted_meetings(&conn).expect("launch 1").0,
            ids(&["m-cut-redo"])
        );
        begin_step(&conn, &id, Step::Transcribe).expect("resume");
        assert!(is_redoing(&conn, &id).expect("read"));
        recover_interrupted_meetings(&conn).expect("launch 2");
        assert_eq!(field(&conn, "m-cut-redo", "status"), "ready");
    }

    #[test]
    fn a_step_that_ended_never_counts_toward_the_launch_limit() {
        let conn = open_test_db();
        let id = MeetingId::from("m-ended");
        meeting(&conn, "m-ended", "captured", None);
        begin_step(&conn, &id, Step::Transcribe).expect("start");
        end_step(
            &conn,
            &id,
            Step::Transcribe,
            &StepEnd::Failed {
                error: "offline".into(),
                needs_setup: false,
            },
        )
        .expect("fail");
        begin_step(&conn, &id, Step::Transcribe).expect("retry");
        assert_eq!(
            recover_interrupted_meetings(&conn).expect("launch").0,
            ids(&["m-ended"]),
            "one cut-off start: resumed"
        );
    }

    #[test]
    fn launch_resumes_a_cut_off_step_twice_then_waits_for_retry() {
        let conn = open_test_db();
        let id = MeetingId::from("m-cut");
        meeting(&conn, "m-cut", "captured", None);
        begin_step(&conn, &id, Step::Summarize).expect("first start");
        assert_eq!(
            recover_interrupted_meetings(&conn).expect("launch 1").0,
            ids(&["m-cut"])
        );
        begin_step(&conn, &id, Step::Summarize).expect("second start");
        assert_eq!(
            recover_interrupted_meetings(&conn).expect("launch 2"),
            (vec![], ids(&["m-cut"]))
        );
        assert_eq!(field(&conn, "m-cut", "status"), "failed");
        assert_eq!(field(&conn, "m-cut", "failed_step"), "summarize");
    }

    #[test]
    fn a_summary_never_renames_a_calendar_or_user_title() {
        let conn = open_test_db();
        meeting(&conn, "m-cal", "transcribed", Some("event-1"));
        meeting(&conn, "m-user", "transcribed", None);
        meeting(&conn, "m-new", "transcribed", None);
        rename_meeting(&conn, &"m-user".into(), "My name").expect("rename");
        for id in ["m-cal", "m-user", "m-new"] {
            save_test_summary(&conn, id, "AI title").expect("save");
        }
        assert_eq!(field(&conn, "m-cal", "title"), "Recording");
        assert_eq!(field(&conn, "m-user", "title"), "My name");
        assert_eq!(field(&conn, "m-new", "title"), "AI title");
    }

    #[test]
    fn a_new_summary_replaces_untouched_ai_todos_only() {
        let conn = open_test_db();
        meeting(&conn, "m-todos", "transcribed", None);
        let first = save_test_summary(&conn, "m-todos", "T").expect("first");
        assert!(
            first.replaced_todo_ids.is_empty(),
            "nothing to replace on the first summary"
        );
        assert_eq!(first.new_todo_ids.len(), 2);
        let ai: Vec<String> = conn
            .prepare("SELECT id FROM todos WHERE meeting_id = 'm-todos' ORDER BY text")
            .expect("prepare")
            .query_map([], |r| r.get(0))
            .expect("query")
            .collect::<rusqlite::Result<_>>()
            .expect("ids");
        conn.execute("UPDATE todos SET completed = 1 WHERE id = ?1", [&ai[0]])
            .expect("tick one");
        let second = save_test_summary(&conn, "m-todos", "T").expect("second");
        assert_eq!(
            second.replaced_todo_ids,
            vec![TodoId::from(ai[1].as_str())],
            "returns the replaced to-do's id, not the ticked one's"
        );
        assert_eq!(second.new_todo_ids.len(), 2, "and only the two it added");
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM todos WHERE meeting_id = 'm-todos'", [], |r| {
                r.get(0)
            })
            .expect("count");
        assert_eq!(count, 3, "the ticked one stays beside the new summary's two");
    }
}
