//! The meeting rows: create, read, change, move through the pipeline and delete.

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::integrations::calendar::CalendarEvent;
use crate::knowledge::{forget_meeting_knowledge, invite_people, replace_invited};
use crate::library::AssetId;
use crate::library::assets::{extract_recording_filename, insert_recording};
use crate::meetings::calendar_meta::{CalendarMeta, make_calendar_meta};
use crate::meetings::categories::{list_categories_for_meetings, list_meeting_categories};
use crate::meetings::notes::{MeetingNotes, get_meeting_notes};
use crate::meetings::todos::list_todo_ids;
use crate::meetings::transcripts::write_transcript;
use crate::meetings::versions::has_version;
use crate::meetings::{MeetingId, collect_readable_rows};
use crate::transcription::turns::{TurnPage, read_chapter_starts};
use crate::{Error, Result, now_ms};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MeetingRow {
    pub id: MeetingId,
    pub title: String,
    pub input_source: Option<String>,
    #[serde(flatten)]
    pub status: MeetingStatus,
    pub calendar_event_id: Option<String>,
    pub calendar_meta: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub categories: Vec<String>,
    pub recording_filename: Option<String>,
    /// When Keep or Delete All removed its recording; the meeting says "Audio removed".
    pub audio_removed_at: Option<i64>,
}

/// Where a meeting is in its pipeline as stored; `failed_step`, `error` and `needs_setup` only when `failed`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct MeetingStatus {
    pub status: String,
    pub failed_step: Option<String>,
    pub error: Option<String>,
    /// It failed for want of a model or key; the app offers Set up AI.
    #[serde(default)]
    pub needs_setup: bool,
}

impl MeetingStatus {
    pub fn at(status: &str) -> Self {
        Self {
            status: status.into(),
            failed_step: None,
            error: None,
            needs_setup: false,
        }
    }

    pub fn failed(step: &str, error: impl Into<String>) -> Self {
        Self {
            status: "failed".into(),
            failed_step: Some(step.into()),
            error: Some(error.into()),
            needs_setup: false,
        }
    }

    /// The same failure, marked as one that setting up AI fixes.
    pub fn needing_setup(mut self, needs_setup: bool) -> Self {
        self.needs_setup = needs_setup;
        self
    }

    /// The phase the app shows: the stored status read into one typed value.
    pub fn phase(&self) -> MeetingPhase {
        match self.status.as_str() {
            "recording" => MeetingPhase::Recording,
            "captured" => MeetingPhase::Captured,
            "transcribing" => MeetingPhase::Transcribing,
            "transcribed" => MeetingPhase::Transcribed,
            "summarizing" => MeetingPhase::Summarizing,
            "failed" => MeetingPhase::Failed {
                step: match self.failed_step.as_deref() {
                    Some("record") => FailedStep::Record,
                    Some("summarize") => FailedStep::Summarize,
                    _ => FailedStep::Transcribe,
                },
                error: self.error.clone().unwrap_or_default(),
                needs_setup: self.needs_setup,
            },
            "ready" => MeetingPhase::Ready,
            other => {
                tracing::warn!("meeting status {other:?} isn't known; shown as ready");
                MeetingPhase::Ready
            }
        }
    }
}

impl MeetingDetail {
    /// Whether its text is settled: a ready meeting with a transcript, to summarize again or correct a name in.
    pub fn is_text_settled(&self) -> bool {
        self.status.phase() == MeetingPhase::Ready && self.transcript.as_ref().is_some_and(|t| !t.text.is_empty())
    }

    /// Whether its recording can be transcribed again: a ready meeting whose recording is still kept.
    pub fn can_retranscribe(&self) -> bool {
        self.status.phase() == MeetingPhase::Ready && !self.recordings.is_empty() && self.audio_removed_at.is_none()
    }

    /// Whether the version its last redo replaced can be brought back: one is kept, and nothing is being written.
    pub fn can_restore(&self) -> bool {
        use MeetingPhase::{Recording, Summarizing, Transcribing};
        self.has_version && !matches!(self.status.phase(), Recording | Transcribing | Summarizing)
    }
}

/// Where a meeting is: recording, waiting for or running a step, ready, or failed at a step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum MeetingPhase {
    Recording,
    Captured,
    Transcribing,
    Transcribed,
    Summarizing,
    Ready,
    Failed {
        step: FailedStep,
        error: String,
        needs_setup: bool,
    },
}

/// Why a recording stopped by itself: the recording check went unanswered after `minutes` with nothing heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    Silence { minutes: u8 },
}

/// The pipeline step a meeting failed at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FailedStep {
    Record,
    Transcribe,
    Summarize,
}

/// A new meeting, created before its pipeline starts (at Record, or by an import).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MeetingCreateInput {
    pub id: MeetingId,
    pub title: String,
    pub status: String,
    pub input_source: Option<String>,
    pub recording_filename: Option<String>,
    pub calendar_event_id: Option<String>,
    pub calendar_meta: Option<String>,
    pub created_at: Option<i64>,
    /// The transcript it arrives with (an import): saved in the same write, and the meeting starts `transcribed`.
    pub transcript: Option<NewTranscript>,
}

/// A transcript that comes with a new meeting.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct NewTranscript {
    pub text: String,
    pub language: Option<String>,
    pub model: Option<String>,
    pub segments: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct MeetingDetail {
    pub id: MeetingId,
    pub title: String,
    pub input_source: Option<String>,
    #[serde(flatten)]
    pub status: MeetingStatus,
    pub calendar_event_id: Option<String>,
    pub calendar_meta: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub categories: Vec<String>,
    pub audio_removed_at: Option<i64>,
    /// Why its recording stopped by itself, when it did.
    pub stop_reason: Option<StopReason>,
    pub transcript: Option<TranscriptRow>,
    pub summary: Option<SummaryRow>,
    pub recordings: Vec<RecordingRow>,
    pub notes: MeetingNotes,
    /// The names it is told as it is transcribed and summarized.
    pub names: Vec<String>,
    /// Who spoke when, as the recording's own audio showed it (`StoredSegment`s without words).
    #[serde(skip)]
    pub spoken: Option<String>,
    /// The version its last redo replaced is kept.
    pub has_version: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct TranscriptRow {
    pub text: String,
    pub language: Option<String>,
    pub model: Option<String>,
    pub segments: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct SummaryRow {
    pub overview: String,
    pub data: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct RecordingRow {
    pub id: AssetId,
    pub filename: String,
    /// Where it is kept, under the app's data folder (the app plays it from there).
    pub path: String,
    pub duration_seconds: Option<f64>,
    pub created_at: i64,
}

/// The status columns starting at `first` (status, failed_step, error, needs_setup).
fn read_status(row: &rusqlite::Row<'_>, first: usize) -> rusqlite::Result<MeetingStatus> {
    Ok(MeetingStatus {
        status: row.get(first)?,
        failed_step: row.get(first + 1)?,
        error: row.get(first + 2)?,
        needs_setup: row.get::<_, i32>(first + 3)? != 0,
    })
}

/// A meeting's transcript row, by its key; none before it is transcribed.
pub(crate) fn get_transcript(conn: &Connection, id: &MeetingId) -> Result<Option<TranscriptRow>> {
    Ok(conn
        .query_row(
            "SELECT text, language, model, segments, created_at FROM transcripts WHERE meeting_id = ?1",
            [id],
            |row| {
                Ok(TranscriptRow {
                    text: row.get(0)?,
                    language: row.get(1)?,
                    model: row.get(2)?,
                    segments: row.get(3)?,
                    created_at: row.get(4)?,
                })
            },
        )
        .optional()?)
}

/// A meeting's summary row, by its key; none before it is summarized.
pub fn get_summary(conn: &Connection, id: &MeetingId) -> Result<Option<SummaryRow>> {
    Ok(conn
        .query_row(
            "SELECT overview, data, created_at, updated_at FROM summaries WHERE meeting_id = ?1",
            [id],
            |row| {
                Ok(SummaryRow {
                    overview: row.get(0)?,
                    data: row.get(1)?,
                    created_at: row.get(2)?,
                    updated_at: row.get(3)?,
                })
            },
        )
        .optional()?)
}

/// Turns `from..from + limit` of a meeting's transcript, split at its chapters, and their count.
pub fn get_meeting_turns(conn: &Connection, id: &MeetingId, from: usize, limit: usize) -> Result<TurnPage> {
    let starts = read_chapter_starts(get_summary(conn, id)?.as_ref());
    let turns = get_transcript(conn, id)?
        .map(|t| t.read_turns(&starts))
        .unwrap_or_default();
    Ok(TurnPage::new(turns, from, limit))
}

/// A meeting with its transcript, summary, recordings and notes (its to-dos come from `list_meeting_todos`).
pub fn get_meeting(conn: &Connection, id: &MeetingId) -> Result<MeetingDetail> {
    type DetailRow = (
        MeetingId,
        String,
        Option<String>,
        MeetingStatus,
        Option<String>,
        Option<String>,
        i64,
        i64,
        Option<i64>,
        Option<String>,
        Option<String>,
    );
    let meeting: DetailRow = conn
        .query_row(
            "SELECT id, title, input_source, status, failed_step, error, needs_setup,
                    calendar_event_id, calendar_meta, created_at, updated_at, audio_removed_at, stop_reason, spoken
             FROM meetings WHERE id = ?1",
            [id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    read_status(row, 3)?,
                    row.get(7)?,
                    row.get(8)?,
                    row.get(9)?,
                    row.get(10)?,
                    row.get(11)?,
                    row.get(12)?,
                    row.get(13)?,
                ))
            },
        )
        .map_err(|_| Error::NotFound("Meeting not found".into()))?;

    let categories = list_meeting_categories(conn, id)?;

    let transcript = get_transcript(conn, id)?;

    let summary = get_summary(conn, id)?;

    let mut rec_stmt = conn.prepare(
        "SELECT id, path, duration_seconds, created_at FROM assets
         WHERE meeting_id = ?1 AND kind = 'recording' ORDER BY created_at",
    )?;
    let recordings = collect_readable_rows(
        rec_stmt.query_map([id], |row| {
            let path: String = row.get(1)?;
            Ok(RecordingRow {
                id: row.get(0)?,
                filename: extract_recording_filename(&path),
                path,
                duration_seconds: row.get(2)?,
                created_at: row.get(3)?,
            })
        })?,
        "recording",
    );

    let notes = get_meeting_notes(conn, id)?;

    Ok(MeetingDetail {
        id: meeting.0,
        title: meeting.1,
        input_source: meeting.2,
        status: meeting.3,
        calendar_event_id: meeting.4,
        calendar_meta: meeting.5,
        created_at: meeting.6,
        updated_at: meeting.7,
        categories,
        audio_removed_at: meeting.8,
        stop_reason: meeting.9.and_then(|reason| serde_json::from_str(&reason).ok()),
        transcript,
        summary,
        recordings,
        notes,
        names: get_names(conn, id)?,
        spoken: meeting.10,
        has_version: has_version(conn, id)?,
    })
}

/// A meeting with everything it owns; none when it is missing.
pub fn find_meeting(conn: &Connection, id: &MeetingId) -> Result<Option<MeetingDetail>> {
    let exists = conn
        .query_row("SELECT 1 FROM meetings WHERE id = ?1", [id], |_| Ok(()))
        .optional()?
        .is_some();
    if !exists {
        return Ok(None);
    }
    get_meeting(conn, id).map(Some)
}

/// A meeting's title and pipeline status alone (the activity list's light read); none when it is missing.
pub fn find_meeting_status(conn: &Connection, id: &MeetingId) -> Result<Option<(String, MeetingStatus)>> {
    Ok(conn
        .query_row(
            "SELECT title, status, failed_step, error, needs_setup FROM meetings WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, read_status(row, 1)?)),
        )
        .optional()?)
}

/// Whether there is any meeting yet.
pub fn has_meetings(conn: &Connection) -> Result<bool> {
    Ok(conn.query_row("SELECT EXISTS (SELECT 1 FROM meetings)", [], |row| row.get(0))?)
}

/// Every meeting's id.
pub fn list_meeting_ids(conn: &Connection) -> Result<Vec<MeetingId>> {
    let mut stmt = conn.prepare("SELECT id FROM meetings")?;
    let ids = stmt
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(ids)
}

/// Which of `ids` are meetings still kept; a chat's meeting chip says "removed" for the rest.
pub fn list_existing_meetings(conn: &Connection, ids: &[MeetingId]) -> Result<Vec<MeetingId>> {
    let ids_json = serde_json::to_string(ids)?;
    let kept = conn
        .prepare("SELECT id FROM meetings WHERE id IN (SELECT value FROM json_each(?1))")?
        .query_map([ids_json], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(kept)
}

/// Deletes a meeting and everything it owns in one transaction.
pub fn delete_meeting(conn: &Connection, id: &MeetingId) -> Result<Vec<String>> {
    let tx = conn.unchecked_transaction()?;
    let todo_ids = delete_meeting_rows(&tx, id)?;
    tx.commit()?;
    Ok(todo_ids)
}

/// A meeting and everything it owns, inside the caller's transaction; returns the ids of the to-dos that went with it.
pub(crate) fn delete_meeting_rows(tx: &Connection, id: &MeetingId) -> Result<Vec<String>> {
    let todo_ids = list_todo_ids(tx, id)?;
    // CASCADE removes the meeting's transcripts, summaries, notes, todos, reminders and assets; a trigger its search pieces.
    tx.execute("DELETE FROM meetings WHERE id = ?1", [id])?;
    forget_meeting_knowledge(tx, id)?;
    tracing::info!("Deleted meeting {}", id);
    Ok(todo_ids)
}

/// Creates the meeting (and its recording row, and its transcript when it comes with one) in one write.
pub fn create_meeting(conn: &Connection, input: &MeetingCreateInput) -> Result<bool> {
    let created_at = input.created_at.unwrap_or_else(now_ms);
    let tx = conn.unchecked_transaction()?;
    let inserted = tx.execute(
        "INSERT INTO meetings (id, title, title_source, status, input_source, calendar_event_id, calendar_meta, created_at, updated_at)
         VALUES (?1, ?2, CASE WHEN ?5 IS NULL THEN 'default' ELSE 'calendar' END, ?3, ?4, ?5, ?6, ?7, ?7)
         ON CONFLICT(id) DO NOTHING",
        rusqlite::params![
            input.id,
            input.title,
            input.status,
            input.input_source,
            input.calendar_event_id,
            input.calendar_meta,
            created_at,
        ],
    )? > 0;
    if !inserted {
        return Ok(false);
    }
    if let Some(filename) = &input.recording_filename {
        insert_recording(&tx, &AssetId::new_random(), &input.id, filename, created_at)?;
    }
    if let Some(transcript) = &input.transcript {
        write_transcript(&tx, &input.id, transcript)?;
    }
    if let Some(event) = CalendarMeta::read(input.calendar_meta.as_deref()) {
        invite_people(&tx, &input.id, &event, created_at)?;
    }
    tx.commit()?;
    Ok(true)
}

/// Says which calendar event a meeting was, or none: its guests are who it invited. Its title stays.
pub fn attach_event(conn: &Connection, id: &MeetingId, event: Option<&CalendarEvent>) -> Result<()> {
    let meta = event.map(make_calendar_meta);
    let now = now_ms();
    let tx = conn.unchecked_transaction()?;
    let changed = tx.execute(
        "UPDATE meetings SET calendar_event_id = ?2, calendar_meta = ?3, updated_at = ?4 WHERE id = ?1",
        rusqlite::params![
            id,
            event.map(|event| &event.event_id),
            meta.as_ref().map(CalendarMeta::to_json),
            now
        ],
    )?;
    if changed == 0 {
        return Err(Error::NotFound("Meeting not found".into()));
    }
    replace_invited(&tx, id, meta.as_ref(), now)?;
    tx.commit()?;
    Ok(())
}

pub fn set_meeting_status(conn: &Connection, id: &MeetingId, status: &MeetingStatus) -> Result<()> {
    let changed = conn.execute(
        "UPDATE meetings SET status = ?2, failed_step = ?3, error = ?4, needs_setup = ?5, updated_at = ?6 WHERE id = ?1",
        rusqlite::params![
            id,
            status.status,
            status.failed_step,
            status.error,
            i32::from(status.needs_setup),
            now_ms()
        ],
    )?;
    if changed == 0 {
        return Err(Error::NotFound("Meeting not found".into()));
    }
    Ok(())
}

/// The names a meeting is told: those saved for it, else the guests of its calendar event.
pub fn get_names(conn: &Connection, id: &MeetingId) -> Result<Vec<String>> {
    let (saved, calendar): (Option<String>, Option<String>) =
        conn.query_row("SELECT names, calendar_meta FROM meetings WHERE id = ?1", [id], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;
    if let Ok(Some(names)) = read_saved_names(saved) {
        return Ok(names);
    }
    Ok(CalendarMeta::read(calendar.as_deref())
        .map(|meta| meta.list_names())
        .unwrap_or_default())
}

/// The names saved for a meeting; an error when they can't be read.
fn read_saved_names(saved: Option<String>) -> Result<Option<Vec<String>>> {
    saved
        .map(|json| serde_json::from_str(&json))
        .transpose()
        .map_err(|_| Error::Conflict("the meeting's saved names can't be read; they were left as they are".into()))
}

/// Saves the names a meeting is told; saved ones that can't be read are left as they are.
pub fn save_names(conn: &Connection, id: &MeetingId, names: &[String]) -> Result<()> {
    read_saved_names(conn.query_row("SELECT names FROM meetings WHERE id = ?1", [id], |row| row.get(0))?)?;
    set_text(conn, id, "names", &serde_json::to_string(names)?)
}

/// Saves who spoke when (`StoredSegment`s without words).
pub fn save_spoken(conn: &Connection, id: &MeetingId, spoken: &str) -> Result<()> {
    set_text(conn, id, "spoken", spoken)
}

/// Writes one of a meeting's own text columns.
fn set_text(conn: &Connection, id: &MeetingId, column: &'static str, text: &str) -> Result<()> {
    let changed = conn.execute(
        &format!("UPDATE meetings SET {column} = ?2, updated_at = ?3 WHERE id = ?1"),
        rusqlite::params![id, text, now_ms()],
    )?;
    if changed == 0 {
        return Err(Error::NotFound("Meeting not found".into()));
    }
    Ok(())
}

/// Saves why a meeting's recording stopped by itself.
pub fn set_stop_reason(conn: &Connection, id: &MeetingId, reason: StopReason) -> Result<()> {
    set_text(conn, id, "stop_reason", &serde_json::to_string(&reason)?)
}

/// The recording's length, once it is captured.
pub fn set_recording_duration(conn: &Connection, id: &MeetingId, duration_seconds: f64) -> Result<()> {
    conn.execute(
        "UPDATE assets SET duration_seconds = ?2 WHERE meeting_id = ?1 AND kind = 'recording'",
        rusqlite::params![id, duration_seconds],
    )?;
    Ok(())
}

/// Ids of meetings in `status`, oldest first.
pub fn list_meetings_with_status(conn: &Connection, status: &str) -> Result<Vec<MeetingId>> {
    let mut stmt = conn.prepare("SELECT id FROM meetings WHERE status = ?1 ORDER BY created_at")?;
    let ids = stmt
        .query_map([status], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(ids)
}

/// Meeting list rows for a query tail; a row that can't be read fails the read rather than vanishing from the list.
pub(crate) fn select_meeting_rows(
    conn: &Connection,
    tail: &str,
    params: impl rusqlite::Params,
) -> Result<Vec<MeetingRow>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT m.id, m.title, m.input_source, m.status, m.failed_step, m.error, m.needs_setup,
                m.calendar_event_id, m.calendar_meta, m.created_at, m.updated_at,
                (SELECT a.path FROM assets a WHERE a.meeting_id = m.id AND a.kind = 'recording'
                 ORDER BY a.created_at LIMIT 1),
                m.audio_removed_at
         FROM meetings m {tail}"
    ))?;
    type ListRow = (
        MeetingId,
        String,
        Option<String>,
        MeetingStatus,
        Option<String>,
        Option<String>,
        i64,
        i64,
        Option<String>,
        Option<i64>,
    );
    let rows: Vec<ListRow> = stmt
        .query_map(params, |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                read_status(row, 3)?,
                row.get(7)?,
                row.get(8)?,
                row.get(9)?,
                row.get(10)?,
                row.get(11)?,
                row.get(12)?,
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let ids: Vec<MeetingId> = rows.iter().map(|r| r.0.clone()).collect();
    let category_map = list_categories_for_meetings(conn, &ids)?;
    Ok(rows
        .into_iter()
        .map(
            |(id, title, input_source, status, ceid, cmeta, cat, uat, recording, audio_removed_at)| MeetingRow {
                categories: category_map.get(&id).cloned().unwrap_or_default(),
                recording_filename: recording.as_deref().map(extract_recording_filename),
                id,
                title,
                input_source,
                status,
                calendar_event_id: ceid,
                calendar_meta: cmeta,
                created_at: cat,
                updated_at: uat,
                audio_removed_at,
            },
        )
        .collect())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::meetings::notes::tests::seed_note;
    use crate::meetings::open_test_db;
    use crate::meetings::transcripts::tests::{summary, transcript};
    use crate::meetings::transcripts::{save_summary, save_transcript};
    use crate::sessions::chats::{ChatsUpsertInput, save_chat};

    pub(crate) fn seed_meeting(conn: &Connection, id: &str) {
        create_meeting(
            conn,
            &MeetingCreateInput {
                id: id.into(),
                title: "Seed".into(),
                status: "ready".into(),
                input_source: None,
                recording_filename: None,
                calendar_event_id: None,
                calendar_meta: None,
                created_at: None,
                transcript: None,
            },
        )
        .expect("seed meeting");
    }

    pub(crate) fn count(conn: &Connection, sql: &str, id: &str) -> i64 {
        conn.query_row(sql, [id], |r| r.get(0)).unwrap()
    }

    pub(crate) fn create_recording(conn: &Connection, id: &str) {
        create_meeting(
            conn,
            &MeetingCreateInput {
                id: id.into(),
                title: "Recording".into(),
                status: "recording".into(),
                input_source: Some("systemAndMicrophone".into()),
                recording_filename: Some(format!("{id}.wav")),
                calendar_event_id: Some("evt-123".into()),
                calendar_meta: Some(r#"{"scheduledTitle":"Standup"}"#.into()),
                created_at: Some(1234),
                transcript: None,
            },
        )
        .expect("create meeting");
    }

    fn import(conn: &Connection, id: &str, text: &str) -> bool {
        create_meeting(
            conn,
            &MeetingCreateInput {
                id: id.into(),
                title: "From Hex".into(),
                status: "transcribed".into(),
                input_source: Some("hex".into()),
                recording_filename: None,
                calendar_event_id: None,
                calendar_meta: None,
                created_at: Some(1234),
                transcript: Some(NewTranscript {
                    text: text.into(),
                    language: None,
                    model: None,
                    segments: Some("[]".into()),
                }),
            },
        )
        .expect("import meeting")
    }

    #[test]
    fn an_imported_meeting_arrives_with_its_transcript_in_one_write() {
        let conn = open_test_db();
        assert!(import(&conn, "hex-1", "We ship Friday"));
        let (status, text): (String, String) = conn
            .query_row(
                "SELECT m.status, t.text FROM meetings m JOIN transcripts t ON t.meeting_id = m.id WHERE m.id = 'hex-1'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("meeting with transcript");
        assert_eq!((status.as_str(), text.as_str()), ("transcribed", "We ship Friday"));
    }

    #[test]
    fn creating_a_meeting_that_exists_changes_nothing() {
        let conn = open_test_db();
        assert!(import(&conn, "hex-1", "first"));
        assert!(!import(&conn, "hex-1", "second"));
        let text: String = conn
            .query_row("SELECT text FROM transcripts WHERE meeting_id = 'hex-1'", [], |row| {
                row.get(0)
            })
            .expect("transcript");
        assert_eq!(text, "first");
    }

    // The phase the app shows, read from every stored status; a failure keeps its step, reason and Set up AI.
    #[test]
    fn every_stored_status_reads_as_one_phase() {
        let phases: Vec<MeetingPhase> = [
            "recording",
            "captured",
            "transcribing",
            "transcribed",
            "summarizing",
            "ready",
        ]
        .into_iter()
        .map(|status| MeetingStatus::at(status).phase())
        .collect();
        assert_eq!(
            phases,
            [
                MeetingPhase::Recording,
                MeetingPhase::Captured,
                MeetingPhase::Transcribing,
                MeetingPhase::Transcribed,
                MeetingPhase::Summarizing,
                MeetingPhase::Ready,
            ]
        );
        let failed = MeetingStatus::failed("summarize", "No summary model").needing_setup(true);
        assert_eq!(
            failed.phase(),
            MeetingPhase::Failed {
                step: FailedStep::Summarize,
                error: "No summary model".into(),
                needs_setup: true,
            }
        );
    }

    fn status_of(conn: &Connection, id: &str) -> MeetingStatus {
        get_meeting(conn, &id.into()).expect("get ok").status
    }

    #[test]
    fn meeting_created_at_record_has_its_recording_and_status() {
        let conn = open_test_db();
        create_recording(&conn, "m1");

        let detail = get_meeting(&conn, &"m1".into()).expect("get ok");
        assert_eq!(detail.status, MeetingStatus::at("recording"));
        assert_eq!(detail.created_at, 1234);
        assert_eq!(detail.recordings.len(), 1);
        assert_eq!(detail.recordings[0].filename, "m1.wav");
        assert_eq!(
            get_meeting(&conn, &"nope".into()).unwrap_err().to_string(),
            "not found: Meeting not found"
        );
    }

    #[test]
    fn a_stop_reason_is_saved_with_the_meeting() {
        let conn = open_test_db();
        create_recording(&conn, "m-silent");
        assert_eq!(get_meeting(&conn, &"m-silent".into()).unwrap().stop_reason, None);
        let reason = StopReason::Silence { minutes: 5 };
        set_stop_reason(&conn, &"m-silent".into(), reason).unwrap();
        assert_eq!(
            get_meeting(&conn, &"m-silent".into()).unwrap().stop_reason,
            Some(reason)
        );
    }

    #[test]
    fn status_moves_through_the_pipeline() {
        let conn = open_test_db();
        create_recording(&conn, "m1");
        let m1 = MeetingId::from("m1");

        set_meeting_status(&conn, &m1, &MeetingStatus::at("captured")).unwrap();
        assert_eq!(status_of(&conn, "m1"), MeetingStatus::at("captured"));

        set_meeting_status(&conn, &m1, &MeetingStatus::failed("transcribe", "no key")).unwrap();
        assert_eq!(status_of(&conn, "m1"), MeetingStatus::failed("transcribe", "no key"));

        save_transcript(&conn, &transcript("m1")).unwrap();
        assert_eq!(
            status_of(&conn, "m1"),
            MeetingStatus::at("transcribed"),
            "saving the transcript clears the failure"
        );

        save_summary(&conn, &summary("m1")).unwrap();
        let detail = get_meeting(&conn, &m1).unwrap();
        assert_eq!(detail.status, MeetingStatus::at("ready"));
        assert_eq!(
            detail.title, "Recording",
            "a calendar meeting keeps its title; the summary's never replaces it"
        );
        assert_eq!(detail.categories, vec!["sales".to_string()]);
        let todos = crate::meetings::todos::list_meeting_todos(&conn, &m1).unwrap();
        assert_eq!(todos.len(), 2);
        assert!(todos.iter().all(|t| t.source == "ai"));
        assert_eq!(detail.calendar_event_id.as_deref(), Some("evt-123"));

        assert_eq!(
            set_meeting_status(&conn, &"nope".into(), &MeetingStatus::at("ready"))
                .unwrap_err()
                .to_string(),
            "not found: Meeting not found"
        );
    }

    #[test]
    fn failed_summary_keeps_the_transcript() {
        let conn = open_test_db();
        create_recording(&conn, "m1");
        save_transcript(&conn, &transcript("m1")).unwrap();

        conn.execute_batch(
            "CREATE TRIGGER fail_on_summary BEFORE INSERT ON summaries BEGIN
                 SELECT RAISE(ABORT, 'forced failure');
             END;",
        )
        .unwrap();
        let err = save_summary(&conn, &summary("m1")).unwrap_err();
        assert!(err.to_string().contains("forced failure"), "got: {err}");

        assert_eq!(
            count(&conn, "SELECT COUNT(*) FROM transcripts WHERE meeting_id = ?1", "m1"),
            1
        );
        assert_eq!(
            count(&conn, "SELECT COUNT(*) FROM todos WHERE meeting_id = ?1", "m1"),
            0
        );
        assert_eq!(status_of(&conn, "m1"), MeetingStatus::at("transcribed"));
    }

    #[test]
    fn meetings_delete_cascades_children_keeps_chat() {
        let conn = open_test_db();
        create_recording(&conn, "m1");
        save_transcript(&conn, &transcript("m1")).unwrap();
        save_summary(&conn, &summary("m1")).unwrap();

        // Add a note, a chunk, and a chat linked to the meeting.
        seed_note(&conn, "m1");
        conn.execute(
            "INSERT INTO chunks (owner_kind, owner_id, chunk_index, chunk_text, chunk_type) VALUES ('meeting', 'm1', 0, 'chunk text', 'transcript')",
            [],
        )
        .unwrap();
        save_chat(
            &conn,
            &ChatsUpsertInput {
                id: "c1".into(),
                title: "Linked chat".into(),
                meeting_id: Some("m1".into()),
                asset_paths: vec![],
                last_message_at: 10,
                messages: vec![],
                created_at: None,
                run_id: None,
            },
        )
        .unwrap();

        delete_meeting(&conn, &"m1".into()).expect("delete ok");
        assert_eq!(
            count(
                &conn,
                "SELECT COUNT(*) FROM purge_queue WHERE ref = ?1",
                "assets/m1.wav"
            ),
            1
        );

        for (table, col) in [
            ("transcripts", "meeting_id"),
            ("summaries", "meeting_id"),
            ("notes", "meeting_id"),
            ("todos", "meeting_id"),
            ("assets", "meeting_id"),
            ("chunks", "owner_id"),
            ("meeting_categories", "meeting_id"),
        ] {
            let n: i64 = conn
                .query_row(
                    &format!("SELECT COUNT(*) FROM {} WHERE {} = 'm1'", table, col),
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 0, "{} should be empty after cascade", table);
        }
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM meetings WHERE id = ?1", "m1"), 0);

        // Chat survives with meeting_id set NULL (ON DELETE SET NULL).
        let (chat_exists, mid): (i64, Option<String>) = conn
            .query_row("SELECT COUNT(*), MAX(meeting_id) FROM chats WHERE id = 'c1'", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!(chat_exists, 1, "chat must survive");
        assert!(mid.is_none(), "chat.meeting_id must be NULL");
    }

    // Turns page in order from `from`, at most `limit`, with the transcript's count; past the end, none.
    #[test]
    fn meeting_turns_page_through_the_transcript() {
        let conn = open_test_db();
        seed_meeting(&conn, "m1");
        let mut input = transcript("m1");
        // Five speakers in turn, so each line is its own turn.
        input.transcript.segments = Some(
            r#"[{"text":"a","startSecond":0,"endSecond":1,"speaker":"1"},{"text":"b","startSecond":1,"endSecond":2,"speaker":"2"},{"text":"c","startSecond":2,"endSecond":3,"speaker":"1"},{"text":"d","startSecond":3,"endSecond":4,"speaker":"2"},{"text":"e","startSecond":4,"endSecond":5,"speaker":"1"}]"#.into(),
        );
        save_transcript(&conn, &input).unwrap();
        let texts = |page: &TurnPage| page.turns.iter().map(|t| t.text.clone()).collect::<Vec<_>>();
        let m1 = MeetingId::from("m1");

        let first = get_meeting_turns(&conn, &m1, 0, 2).unwrap();
        assert_eq!((texts(&first), first.total), (vec!["a".into(), "b".into()], 5));
        let last = get_meeting_turns(&conn, &m1, 4, 2).unwrap();
        assert_eq!((texts(&last), last.total), (vec!["e".into()], 5));
        let past = get_meeting_turns(&conn, &m1, 5, 2).unwrap();
        assert_eq!((texts(&past), past.total), (Vec::<String>::new(), 5));
    }
}
