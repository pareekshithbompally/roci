//! Meetings: their rows, notes, to-dos and reminders, and how a pipeline step ended.

use serde::{Deserialize, Serialize};

use crate::{ModelRef, TextRange, TodoDue};

/// A meeting with its phase, transcript turns, summary, recordings and notes (its to-dos: `list_meeting_todos`).
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct MeetingDetail {
    pub id: String,
    pub title: String,
    pub input_source: Option<String>,
    pub phase: MeetingPhase,
    /// The step Run goes on with (Transcribe, Summarize, Retry), as Rust decides it; none when nothing waits.
    pub next_step: Option<MeetingStep>,
    /// Whether its recording can be transcribed again.
    pub can_retranscribe: bool,
    /// Whether its text is settled: its summary can be written again, and a name in it corrected.
    pub is_text_settled: bool,
    /// Whether the version its last redo replaced can be brought back.
    pub can_restore: bool,
    /// The speech model that wrote its transcript.
    pub transcript_model: Option<ModelRef>,
    pub calendar_event_id: Option<String>,
    /// The calendar event's participants by name or address, when it was recorded from one.
    pub participants: Vec<String>,
    /// Those of them who were coming, without the user.
    pub guests: Vec<String>,
    /// The names it is told as it is transcribed and summarized.
    pub names: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub categories: Vec<String>,
    pub audio_removed_at: Option<i64>,
    /// Why its recording stopped by itself, when it did.
    pub stop_reason: Option<StopReason>,
    /// The transcript's first turns (`FIRST_TURNS`); the rest: `get_meeting_turns`.
    pub turns: Vec<Turn>,
    /// How many turns the transcript has in all.
    pub turn_count: u32,
    pub summary: Option<Summary>,
    pub recordings: Vec<RecordingRow>,
    pub notes: MeetingNotes,
}

/// Why a recording stopped by itself: the recording check went unanswered after `minutes` with nothing heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum StopReason {
    Silence { minutes: u8 },
}

/// A stretch of a meeting's transcript turns and how many it has in all.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct MeetingTurns {
    pub turns: Vec<Turn>,
    pub total: u32,
}

/// Where a find matches on a meeting's page: each chapter's title and line, then each turn, empty where none.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct MeetingMatches {
    pub chapters: Vec<ChapterMatch>,
    pub turns: Vec<Vec<TextRange>>,
}

/// A chapter's matches in its title and its line.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct ChapterMatch {
    pub title: Vec<TextRange>,
    pub summary: Vec<TextRange>,
}

/// How Copy and Export write a meeting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ExportFormat {
    Markdown,
    PlainText,
    Json,
}

/// Which part of a meeting Copy and Export write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ExportPart {
    Summary,
    Transcript,
    All,
    /// One chapter of the summary, by its place: its title, its line and its transcript (Copy Section).
    Chapter {
        index: u32,
    },
}

/// Where a meeting is: recording, waiting for or running a step, ready, or failed at a step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum MeetingPhase {
    Recording,
    Captured,
    Transcribing,
    Transcribed,
    Summarizing,
    Ready,
    /// `needs_setup`: setting up AI (a model or key) fixes it.
    Failed {
        step: FailedStep,
        error: String,
        needs_setup: bool,
    },
}

/// A pipeline step: the one a meeting goes on with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum MeetingStep {
    Transcribe,
    Summarize,
}

/// What one run of a meeting does its own way; None: as Settings have it.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct RunChoices {
    /// The first step's model.
    pub model: Option<ModelRef>,
    /// The languages spoken in it (ISO 639-1).
    pub languages: Option<Vec<String>>,
    /// What to change in the summary.
    pub note: Option<String>,
}

/// The pipeline step a meeting failed at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum FailedStep {
    Record,
    Transcribe,
    Summarize,
}

/// One speaker's stretch of talk, from `start_ms`, with the quiet before it when that was a pause.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct Turn {
    pub speaker: Option<String>,
    pub start_ms: i64,
    pub text: String,
    pub pause_before_ms: Option<i64>,
    /// The summary's chapter it falls in, by its place; none before the first or without chapters.
    pub chapter: Option<u32>,
    /// Each line it joins, in order: where it sits in `text` and when it was said; none without timings (an import).
    pub lines: Vec<TurnLine>,
}

/// One line of a turn: its words' place in the turn's text, said from `start_ms`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct TurnLine {
    pub start_ms: i64,
    pub range: TextRange,
}

/// A meeting's summary in its sections; its action items are the meeting's to-dos.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct Summary {
    pub overview: String,
    pub key_points: Vec<String>,
    pub decisions: Vec<String>,
    pub next_steps: Vec<String>,
    pub filled_notes: Vec<FilledNote>,
    pub chapters: Vec<Chapter>,
    pub updated_at: i64,
}

/// One topic of a meeting, from `start_ms` to the next chapter's.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct Chapter {
    pub title: String,
    pub summary: String,
    pub start_ms: i64,
}

/// One line of the user's notes and the summary's filled-in text for it.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct FilledNote {
    pub note: String,
    pub text: String,
}

/// A meeting's notes: one Markdown document.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct MeetingNotes {
    pub text: String,
    /// None until the first save.
    pub updated_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct RecordingRow {
    pub id: String,
    pub filename: String,
    /// Where it is kept, under the app's data folder.
    pub path: String,
    pub duration_seconds: Option<f64>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct CategoryRow {
    pub id: String,
    pub name: String,
    pub created_at: i64,
}

/// A meeting made from a file: a WAV recording or a transcript's text.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct ImportInput {
    pub title: String,
    pub audio_path: Option<String>,
    pub transcript: Option<String>,
    pub created_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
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

/// Which to-dos a list shows (the To-dos screen's Show menu).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum TodoShow {
    All,
    Open,
    Today,
    Overdue,
    Completed,
}

/// Where a to-do sits in a list: open ones by when they are due, then the done ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum TodoSection {
    Overdue,
    Today,
    Upcoming,
    NoDate,
    Completed,
}

/// A to-do list's question: text whose every word must match (text, meeting title or owner) and what it shows.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct TodoQuery {
    pub text: String,
    pub show: TodoShow,
    /// The one meeting it lists (a meeting page); none lists every to-do.
    pub meeting_id: Option<String>,
}

/// A page of the To-dos list, how many match in all, and how many of those the words match are open and done.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct TodoSearchResult {
    pub items: Vec<TodoWithReminder>,
    pub total: i64,
    pub open: i64,
    pub done: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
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

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct ReminderRow {
    pub notification_id: i32,
    pub fire_at: i64,
    pub status: String,
    pub created_at: i64,
}

/// How a meeting step ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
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
