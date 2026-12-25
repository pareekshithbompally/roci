//! Meetings and what belongs to them; the functions here run a store write, then announce the change.

pub mod calendar_meta;
pub mod call_detection;
pub mod call_links;
pub mod categories;
pub mod corrections;
pub mod due;
pub mod export;
pub mod find;
pub mod imports;
pub mod notes;
pub mod records;
pub mod reminder_schedule;
pub mod reminders;
pub mod steps;
pub mod todos;
pub mod transcripts;
pub mod versions;

use rusqlite::Connection;

use crate::events::Event;
use crate::integrations::calendar::CalendarEvent;
use crate::store::Store;
use crate::{Result, define_id};
use records::{MeetingCreateInput, MeetingStatus};
use steps::{Step, StepEnd};
use todos::TodoUpsertInput;
use transcripts::{SummarySaveInput, SummarySaved, TranscriptSaveInput};

define_id!(
    /// One meeting: a `meetings` row.
    MeetingId
);
define_id!(
    /// One note on a meeting.
    NoteId
);
define_id!(
    /// One to-do, from a meeting or of its own.
    TodoId
);

/// The rows `rows` read; a row that can't be read is logged and left out, as the old lists left it out.
pub(crate) fn collect_readable_rows<T>(rows: impl Iterator<Item = rusqlite::Result<T>>, what: &str) -> Vec<T> {
    rows.filter_map(|row| row.map_err(|error| tracing::warn!("{what} row skipped: {error}")).ok())
        .collect()
}

/// Runs `write` on the blocking pool, then announces that the meeting changed.
async fn write_meeting<T, F>(store: &Store, meeting_id: &MeetingId, write: F) -> Result<T>
where
    T: Send + 'static,
    F: FnOnce(&mut Connection) -> Result<T> + Send + 'static,
{
    let written = store.write_blocking(write).await?;
    announce_meeting(store, meeting_id);
    Ok(written)
}

/// Announces that these to-dos changed, so every list and the Reminders sync read them again.
pub(crate) fn announce_todos(store: &Store, todo_ids: Vec<String>) {
    if !todo_ids.is_empty() {
        store.events().send_event(Event::TodosChanged { todo_ids });
    }
}

pub(crate) fn announce_meeting(store: &Store, meeting_id: &MeetingId) {
    store.events().send_event(Event::MeetingUpdated {
        meeting_id: meeting_id.to_string(),
    });
}

/// Creates the meeting in one write; false when one with this id already exists.
pub async fn create_meeting(store: &Store, input: MeetingCreateInput) -> Result<bool> {
    let id = input.id.clone();
    write_meeting(store, &id, move |conn| records::create_meeting(conn, &input)).await
}

/// Deletes a meeting and everything it owns, then its files.
pub async fn delete_meeting(store: &Store, id: MeetingId) -> Result<()> {
    let root = store.paths().app_data.clone();
    let deleted = id.clone();
    let todo_ids = store
        .write_blocking(move |conn| {
            let todo_ids = records::delete_meeting(conn, &deleted)?;
            crate::library::assets::remove_queued_files(conn, &root);
            Ok(todo_ids)
        })
        .await?;
    store.events().send_event(Event::MeetingDeleted {
        meeting_id: id.to_string(),
    });
    // Its to-dos went with it.
    announce_todos(store, todo_ids);
    Ok(())
}

/// Sets the status, and for `captured` the recording's length.
pub async fn set_meeting_status(
    store: &Store,
    id: MeetingId,
    status: MeetingStatus,
    duration_seconds: Option<f64>,
) -> Result<()> {
    let target = id.clone();
    write_meeting(store, &id, move |conn| {
        records::set_meeting_status(conn, &target, &status)?;
        if let Some(duration) = duration_seconds {
            records::set_recording_duration(conn, &target, duration)?;
        }
        Ok(())
    })
    .await
}

/// Saves why the meeting's recording stopped by itself.
pub async fn save_stop_reason(store: &Store, id: MeetingId, reason: records::StopReason) -> Result<()> {
    let target = id.clone();
    write_meeting(store, &id, move |conn| records::set_stop_reason(conn, &target, reason)).await
}

/// Saves a finished transcript; the meeting moves to `transcribed`.
pub async fn save_transcript(store: &Store, input: TranscriptSaveInput) -> Result<()> {
    let id = input.meeting_id.clone();
    write_meeting(store, &id, move |conn| transcripts::save_transcript(conn, &input)).await
}

/// Saves a finished summary; returns which AI to-dos it replaced and which it added.
pub async fn save_summary(store: &Store, input: SummarySaveInput) -> Result<SummarySaved> {
    let id = input.meeting_id.clone();
    let saved = write_meeting(store, &id, move |conn| transcripts::save_summary(conn, &input)).await?;
    announce_summary_todos(store, &saved);
    if saved.is_first {
        store.events().send_event(Event::SummaryReady {
            meeting_id: id.to_string(),
        });
    }
    Ok(saved)
}

/// Announces the to-dos a saved summary replaced and added.
fn announce_summary_todos(store: &Store, saved: &SummarySaved) {
    let changed = saved.replaced_todo_ids.iter().chain(&saved.new_todo_ids);
    announce_todos(store, changed.map(|id| id.0.clone()).collect());
}

/// Swaps a meeting with the version its last redo replaced.
pub async fn restore_version(store: &Store, id: MeetingId) -> Result<()> {
    let target = id.clone();
    let saved = write_meeting(store, &id, move |conn| versions::restore_version(conn, &target)).await?;
    announce_summary_todos(store, &saved);
    Ok(())
}

/// Writes `heard` as `name` everywhere a meeting says it, its to-dos too.
pub async fn correct_name(store: &Store, id: MeetingId, heard: String, name: String) -> Result<()> {
    let target = id.clone();
    let todo_ids = write_meeting(store, &id, move |conn| {
        corrections::correct_name(conn, &target, &heard, &name)?;
        todos::list_todo_ids(conn, &target)
    })
    .await?;
    announce_todos(store, todo_ids);
    store.events().send_event(Event::EntitiesChanged);
    Ok(())
}

/// Says which calendar event a meeting was, or none.
pub async fn attach_event(store: &Store, id: MeetingId, event: Option<CalendarEvent>) -> Result<()> {
    let target = id.clone();
    write_meeting(store, &id, move |conn| {
        records::attach_event(conn, &target, event.as_ref())
    })
    .await?;
    store.events().send_event(Event::EntitiesChanged);
    Ok(())
}

/// Saves the names a meeting is told as it is transcribed and summarized.
pub async fn save_names(store: &Store, id: MeetingId, names: Vec<String>) -> Result<()> {
    let target = id.clone();
    write_meeting(store, &id, move |conn| records::save_names(conn, &target, &names)).await
}

/// Saves who spoke when in a meeting's recording (`StoredSegment`s without words).
pub async fn save_spoken(store: &Store, id: MeetingId, spoken: String) -> Result<()> {
    let target = id.clone();
    write_meeting(store, &id, move |conn| records::save_spoken(conn, &target, &spoken)).await
}

/// Starts `step`; false when this meeting already runs a step (the caller leaves it alone).
pub async fn begin_step(store: &Store, id: MeetingId, step: Step) -> Result<bool> {
    let target = id.clone();
    write_meeting(store, &id, move |conn| steps::begin_step(conn, &target, step)).await
}

pub async fn end_step(store: &Store, id: MeetingId, step: Step, end: StepEnd) -> Result<()> {
    let target = id.clone();
    write_meeting(store, &id, move |conn| steps::end_step(conn, &target, step, &end)).await
}

/// Renames a meeting; the title is the user's from now on.
pub async fn rename_meeting(store: &Store, id: MeetingId, title: String) -> Result<()> {
    let target = id.clone();
    write_meeting(store, &id, move |conn| steps::rename_meeting(conn, &target, &title)).await
}

/// For the recorder's launch recovery: the meetings to run again.
pub async fn recover_interrupted_meetings(store: &Store) -> Result<Vec<MeetingId>> {
    let (resumable, failed) = store
        .write_blocking(|conn| steps::recover_interrupted_meetings(conn))
        .await?;
    failed.iter().for_each(|id| announce_meeting(store, id));
    Ok(resumable)
}

/// Saves a meeting's notes document (Markdown), replacing what it was.
pub async fn save_meeting_notes(store: &Store, meeting_id: MeetingId, text: String) -> Result<()> {
    let id = meeting_id.clone();
    write_meeting(store, &id, move |conn| {
        notes::save_meeting_notes(conn, &meeting_id, &text)
    })
    .await
}

pub async fn save_todo(store: &Store, input: TodoUpsertInput) -> Result<()> {
    let meeting_id = input.meeting_id.clone();
    let todo_id = input.id.0.clone();
    let was_in = store
        .write_blocking(move |conn| {
            let was_in = todos::find_todo_meeting(conn, &input.id)?;
            todos::save_todo(conn, &input)?;
            Ok(was_in)
        })
        .await?;
    // A to-do moved to another meeting changes both.
    let moved_from = was_in.filter(|was| meeting_id.as_ref() != Some(was));
    for meeting_id in [meeting_id, moved_from].into_iter().flatten() {
        announce_meeting(store, &meeting_id);
    }
    announce_todos(store, vec![todo_id]);
    Ok(())
}

pub async fn set_todo_completed(store: &Store, id: TodoId, completed: bool) -> Result<()> {
    let todo_id = id.0.clone();
    let meeting_id = store
        .write_blocking(move |conn| {
            todos::set_todo_completed(conn, &id, completed)?;
            todos::find_todo_meeting(conn, &id)
        })
        .await?;
    // a ticked to-do changes its meeting like any other write
    if let Some(meeting_id) = meeting_id {
        announce_meeting(store, &meeting_id);
    }
    announce_todos(store, vec![todo_id]);
    Ok(())
}

pub async fn delete_todo(store: &Store, id: TodoId) -> Result<()> {
    let todo_id = id.0.clone();
    let meeting_id = store
        .write_blocking(move |conn| {
            let meeting_id = todos::find_todo_meeting(conn, &id)?;
            todos::delete_todo(conn, &id)?;
            Ok(meeting_id)
        })
        .await?;
    if let Some(meeting_id) = meeting_id {
        announce_meeting(store, &meeting_id);
    }
    announce_todos(store, vec![todo_id]);
    Ok(())
}

/// Schedules a to-do's reminder (replacing the one it had) and announces it.
pub async fn save_todo_reminder(store: &Store, id: TodoId, notification_id: i32, fire_at: i64) -> Result<()> {
    let todo_id = id.0.clone();
    store
        .write_blocking(move |conn| reminders::save_reminder(conn, &id, notification_id, fire_at))
        .await?;
    announce_todos(store, vec![todo_id]);
    Ok(())
}

/// Cancels a to-do's scheduled reminder (none is fine) and announces it.
pub async fn cancel_todo_reminder(store: &Store, id: TodoId) -> Result<()> {
    let todo_id = id.0.clone();
    store
        .write_blocking(move |conn| reminders::cancel_reminder(conn, &id))
        .await?;
    announce_todos(store, vec![todo_id]);
    Ok(())
}

/// Cancels the reminders of to-dos done by any route, announces them and says whose they were.
pub async fn cancel_finished_reminders(store: &Store) -> Result<Vec<TodoId>> {
    let cancelled = store
        .write_blocking(|conn| reminders::cancel_finished_reminders(conn))
        .await?;
    if !cancelled.is_empty() {
        announce_todos(store, cancelled.iter().map(|id| id.0.clone()).collect());
    }
    Ok(cancelled)
}

/// An in-memory database at the current schema, for tests.
#[cfg(test)]
pub(crate) fn open_test_db() -> Connection {
    crate::store::schema::register_extensions();
    let conn = Connection::open_in_memory().expect("open in-memory");
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")
        .expect("set pragmas");
    crate::store::schema::migrate_schema(&conn, &crate::secrets::Secrets::from_key([7; 32])).expect("migrate");
    conn
}
