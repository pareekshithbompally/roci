//! Meetings: their rows, notes, to-dos and reminders, and how a pipeline step ended.

use roci_core::meetings::due as core_due;
use roci_core::meetings::{categories, notes, records, reminders, todos};
use roci_core::transcription::meeting as core_meeting;

use super::{MeetingStatus, TodoDue, convert_all};

/// A meeting with its transcript, summary, recordings, notes and to-dos.
#[derive(Debug, Clone, uniffi::Record)]
pub struct MeetingDetail {
    pub id: String,
    pub title: String,
    pub input_source: Option<String>,
    pub status: MeetingStatus,
    pub calendar_event_id: Option<String>,
    /// The calendar event's participants by name or address, when it was recorded from one.
    pub participants: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub categories: Vec<String>,
    pub audio_removed_at: Option<i64>,
    pub transcript: Option<TranscriptRow>,
    pub summary: Option<SummaryRow>,
    pub recordings: Vec<RecordingRow>,
    pub notes: Vec<NoteRow>,
    pub todos: Vec<TodoRow>,
}

impl From<records::MeetingDetail> for MeetingDetail {
    fn from(meeting: records::MeetingDetail) -> Self {
        Self {
            id: meeting.id.0,
            title: meeting.title,
            input_source: meeting.input_source,
            status: meeting.status.into(),
            calendar_event_id: meeting.calendar_event_id,
            participants: roci_core::meetings::calendar_meta::CalendarMeta::read(meeting.calendar_meta.as_deref())
                .map(|meta| meta.list_participant_labels())
                .unwrap_or_default(),
            created_at: meeting.created_at,
            updated_at: meeting.updated_at,
            categories: meeting.categories,
            audio_removed_at: meeting.audio_removed_at,
            transcript: meeting.transcript.map(Into::into),
            summary: meeting.summary.map(Into::into),
            recordings: convert_all(meeting.recordings),
            notes: convert_all(meeting.notes),
            todos: convert_all(meeting.todos),
        }
    }
}

/// `segments` is JSON text.
#[derive(Debug, Clone, uniffi::Record)]
pub struct TranscriptRow {
    pub text: String,
    pub language: Option<String>,
    pub model: Option<String>,
    pub segments: Option<String>,
    pub created_at: i64,
}

impl From<records::TranscriptRow> for TranscriptRow {
    fn from(row: records::TranscriptRow) -> Self {
        Self {
            text: row.text,
            language: row.language,
            model: row.model,
            segments: row.segments,
            created_at: row.created_at,
        }
    }
}

/// `data` is JSON text.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SummaryRow {
    pub overview: String,
    pub data: String,
    pub created_at: i64,
    pub updated_at: i64,
}

impl From<records::SummaryRow> for SummaryRow {
    fn from(row: records::SummaryRow) -> Self {
        Self {
            overview: row.overview,
            data: row.data,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct RecordingRow {
    pub id: String,
    pub filename: String,
    pub duration_seconds: Option<f64>,
    pub created_at: i64,
}

impl From<records::RecordingRow> for RecordingRow {
    fn from(row: records::RecordingRow) -> Self {
        Self {
            id: row.id.0,
            filename: row.filename,
            duration_seconds: row.duration_seconds,
            created_at: row.created_at,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct NoteRow {
    pub id: String,
    pub text: String,
    pub created_at: i64,
    pub updated_at: i64,
}

impl From<notes::NoteRow> for NoteRow {
    fn from(row: notes::NoteRow) -> Self {
        Self {
            id: row.id.0,
            text: row.text,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct TodoRow {
    pub id: String,
    pub text: String,
    pub owner: Option<String>,
    pub due_date: Option<String>,
    pub completed: bool,
    pub source: String,
    pub created_at: i64,
}

impl From<todos::TodoRow> for TodoRow {
    fn from(row: todos::TodoRow) -> Self {
        Self {
            id: row.id.0,
            text: row.text,
            owner: row.owner,
            due_date: row.due_date,
            completed: row.completed,
            source: row.source,
            created_at: row.created_at,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct CategoryRow {
    pub id: String,
    pub name: String,
    pub created_at: i64,
}

impl From<categories::CategoryRow> for CategoryRow {
    fn from(row: categories::CategoryRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            created_at: row.created_at,
        }
    }
}

/// A meeting update; only the fields given change.
#[derive(Debug, Clone, uniffi::Record)]
pub struct MeetingUpsertInput {
    pub id: String,
    pub title: Option<String>,
    pub input_source: Option<String>,
    pub calendar_event_id: Option<String>,
    pub categories: Option<Vec<String>>,
    pub created_at: Option<i64>,
}

impl From<MeetingUpsertInput> for records::MeetingUpsertInput {
    fn from(input: MeetingUpsertInput) -> Self {
        Self {
            id: input.id.into(),
            title: input.title,
            input_source: input.input_source,
            calendar_event_id: input.calendar_event_id,
            calendar_meta: None,
            categories: input.categories,
            created_at: input.created_at,
        }
    }
}

/// A meeting made from a file: a WAV recording or a transcript's text.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ImportInput {
    pub title: String,
    pub audio_path: Option<String>,
    pub transcript: Option<String>,
    pub created_at: Option<i64>,
}

impl From<ImportInput> for roci_api::ImportInput {
    fn from(input: ImportInput) -> Self {
        Self {
            title: input.title,
            audio_path: input.audio_path,
            transcript: input.transcript,
            created_at: input.created_at,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct NoteUpsertInput {
    pub id: String,
    pub meeting_id: String,
    pub text: String,
    pub created_at: Option<i64>,
}

impl From<NoteUpsertInput> for notes::NoteUpsertInput {
    fn from(input: NoteUpsertInput) -> Self {
        Self {
            id: input.id.into(),
            meeting_id: input.meeting_id.into(),
            text: input.text,
            created_at: input.created_at,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct TodoUpsertInput {
    pub id: String,
    /// The meeting it came from; none for a to-do of its own.
    pub meeting_id: Option<String>,
    pub text: String,
    pub owner: Option<String>,
    pub due: Option<TodoDue>,
    pub completed: Option<bool>,
    pub source: Option<String>,
    pub created_at: Option<i64>,
}

impl From<TodoUpsertInput> for todos::TodoUpsertInput {
    fn from(input: TodoUpsertInput) -> Self {
        Self {
            id: input.id.into(),
            meeting_id: input.meeting_id.map(Into::into),
            text: input.text,
            owner: input.owner,
            due_date: input.due.map(|due| core_due::TodoDue::from(due).format()),
            completed: input.completed,
            source: input.source,
            created_at: input.created_at,
        }
    }
}

/// Which to-dos a list shows (the To-dos screen's Show menu).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum TodoShow {
    All,
    Open,
    Today,
    Overdue,
    Completed,
}

/// Where a to-do sits in a list: open ones by when they are due, then the done ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum TodoSection {
    Overdue,
    Today,
    Upcoming,
    NoDate,
    Completed,
}

impl From<todos::TodoSection> for TodoSection {
    fn from(section: todos::TodoSection) -> Self {
        match section {
            todos::TodoSection::Overdue => Self::Overdue,
            todos::TodoSection::Today => Self::Today,
            todos::TodoSection::Upcoming => Self::Upcoming,
            todos::TodoSection::NoDate => Self::NoDate,
            todos::TodoSection::Completed => Self::Completed,
        }
    }
}

/// A to-do list's question: text whose every word must match (text, meeting title or owner) and what it shows.
#[derive(Debug, Clone, uniffi::Record)]
pub struct TodoQuery {
    pub text: String,
    pub show: TodoShow,
}

impl From<TodoQuery> for todos::TodoQuery {
    fn from(query: TodoQuery) -> Self {
        Self {
            text: query.text,
            show: match query.show {
                TodoShow::All => todos::TodoShow::All,
                TodoShow::Open => todos::TodoShow::Open,
                TodoShow::Today => todos::TodoShow::Today,
                TodoShow::Overdue => todos::TodoShow::Overdue,
                TodoShow::Completed => todos::TodoShow::Completed,
            },
        }
    }
}

/// A page of the To-dos list, how many match in all, and how many of those the words match are open and done.
#[derive(Debug, Clone, uniffi::Record)]
pub struct TodoSearchResult {
    pub items: Vec<TodoWithReminder>,
    pub total: i64,
    pub open: i64,
    pub done: i64,
}

impl From<todos::TodoSearchResult> for TodoSearchResult {
    fn from(result: todos::TodoSearchResult) -> Self {
        Self {
            items: convert_all(result.items),
            total: result.total,
            open: result.open,
            done: result.done,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct TodoWithReminder {
    pub id: String,
    pub meeting_id: Option<String>,
    pub meeting_title: Option<String>,
    /// When its meeting was made (epoch ms).
    pub meeting_created_at: Option<i64>,
    pub text: String,
    pub owner: Option<String>,
    /// When it is due; none for no date.
    pub due: Option<TodoDue>,
    /// The stored due when it names no date (old text, kept), to show as it is.
    pub due_text: Option<String>,
    pub section: TodoSection,
    pub completed: bool,
    pub source: String,
    pub created_at: i64,
    pub reminder: Option<ReminderRow>,
}

impl From<todos::TodoWithReminder> for TodoWithReminder {
    fn from(todo: todos::TodoWithReminder) -> Self {
        Self {
            id: todo.id.0,
            meeting_id: todo.meeting_id.map(|id| id.0),
            meeting_title: todo.meeting_title,
            meeting_created_at: todo.meeting_created_at,
            text: todo.text,
            owner: todo.owner,
            due_text: todo.due_date.filter(|_| todo.due.is_none()),
            due: todo.due.map(Into::into),
            section: todo.section.into(),
            completed: todo.completed,
            source: todo.source,
            created_at: todo.created_at,
            reminder: todo.reminder.map(Into::into),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ReminderRow {
    pub notification_id: i32,
    pub fire_at: i64,
    pub status: String,
    pub created_at: i64,
}

impl From<reminders::ReminderRow> for ReminderRow {
    fn from(row: reminders::ReminderRow) -> Self {
        Self {
            notification_id: row.notification_id,
            fire_at: row.fire_at,
            status: row.status,
            created_at: row.created_at,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ReminderDueItem {
    pub todo_id: String,
    /// The to-do's meeting and its title; none for a to-do of its own.
    pub meeting_id: Option<String>,
    pub todo_text: String,
    pub meeting_title: Option<String>,
    pub fire_at: i64,
    pub notification_id: i32,
}

impl From<reminders::ReminderDueItem> for ReminderDueItem {
    fn from(item: reminders::ReminderDueItem) -> Self {
        Self {
            todo_id: item.todo_id.0,
            meeting_id: item.meeting_id.map(|id| id.0),
            todo_text: item.todo_text,
            meeting_title: item.meeting_title,
            fire_at: item.fire_at,
            notification_id: item.notification_id,
        }
    }
}

/// How a meeting step ended.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum StepOutcome {
    /// Saved; the next step can follow.
    Done,
    /// Another run has this meeting's step; nothing was touched.
    Refused,
    /// Stopped; the meeting waits to be run again.
    Cancelled,
    /// Recorded on the meeting, with its reason.
    Failed { error: String },
}

impl From<core_meeting::StepOutcome> for StepOutcome {
    fn from(outcome: core_meeting::StepOutcome) -> Self {
        match outcome {
            core_meeting::StepOutcome::Done => Self::Done,
            core_meeting::StepOutcome::Refused => Self::Refused,
            core_meeting::StepOutcome::Cancelled => Self::Cancelled,
            core_meeting::StepOutcome::Failed { error } => Self::Failed { error },
        }
    }
}
