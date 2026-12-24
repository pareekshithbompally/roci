//! Meetings: their rows, notes, to-dos and reminders, and how a pipeline step ended.

use roci_core::meetings::due as core_due;
use roci_core::meetings::{categories, export, find, notes, records, reminders, steps, todos, transcripts};
use roci_core::models::registry::keys::parse_model_key;
use roci_core::transcription::meeting::{self as core_meeting, find_waiting_step};
use roci_core::transcription::turns;

use super::{ModelRef, TextRange, TodoDue, convert_all};

/// A meeting with its phase, transcript turns, summary, recordings and notes (its to-dos: `list_meeting_todos`).
#[derive(Debug, Clone, uniffi::Record)]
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

impl From<records::MeetingDetail> for MeetingDetail {
    fn from(meeting: records::MeetingDetail) -> Self {
        let first = turns::TurnPage::new(meeting.read_turns(), 0, turns::FIRST_TURNS);
        Self {
            turns: convert_all(first.turns),
            turn_count: u32::try_from(first.total).unwrap_or(u32::MAX),
            summary: meeting.read_summary().map(Into::into),
            phase: meeting.status.phase().into(),
            next_step: find_waiting_step(&meeting.status).map(Into::into),
            can_retranscribe: meeting.can_retranscribe(),
            is_text_settled: meeting.is_text_settled(),
            can_restore: meeting.can_restore(),
            transcript_model: meeting
                .transcript
                .as_ref()
                .and_then(|transcript| parse_model_key(transcript.model.as_deref()?))
                .map(Into::into),
            guests: roci_core::meetings::calendar_meta::CalendarMeta::read(meeting.calendar_meta.as_deref())
                .map(|meta| meta.list_guest_labels())
                .unwrap_or_default(),
            participants: roci_core::meetings::calendar_meta::CalendarMeta::read(meeting.calendar_meta.as_deref())
                .map(|meta| meta.list_participant_labels())
                .unwrap_or_default(),
            id: meeting.id.0,
            title: meeting.title,
            input_source: meeting.input_source,
            calendar_event_id: meeting.calendar_event_id,
            created_at: meeting.created_at,
            updated_at: meeting.updated_at,
            categories: meeting.categories,
            audio_removed_at: meeting.audio_removed_at,
            stop_reason: meeting.stop_reason.map(Into::into),
            recordings: convert_all(meeting.recordings),
            notes: meeting.notes.into(),
            names: meeting.names,
        }
    }
}

/// Why a recording stopped by itself: the recording check went unanswered after `minutes` with nothing heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum StopReason {
    Silence { minutes: u8 },
}

impl From<records::StopReason> for StopReason {
    fn from(reason: records::StopReason) -> Self {
        match reason {
            records::StopReason::Silence { minutes } => Self::Silence { minutes },
        }
    }
}

/// A stretch of a meeting's transcript turns and how many it has in all.
#[derive(Debug, Clone, uniffi::Record)]
pub struct MeetingTurns {
    pub turns: Vec<Turn>,
    pub total: u32,
}

impl From<turns::TurnPage> for MeetingTurns {
    fn from(page: turns::TurnPage) -> Self {
        Self {
            turns: convert_all(page.turns),
            total: u32::try_from(page.total).unwrap_or(u32::MAX),
        }
    }
}

/// Where a find matches on a meeting's page: each chapter's title and line, then each turn, empty where none.
#[derive(Debug, Clone, uniffi::Record)]
pub struct MeetingMatches {
    pub chapters: Vec<ChapterMatch>,
    pub turns: Vec<Vec<TextRange>>,
}

/// A chapter's matches in its title and its line.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ChapterMatch {
    pub title: Vec<TextRange>,
    pub summary: Vec<TextRange>,
}

impl From<find::MeetingMatches> for MeetingMatches {
    fn from(matches: find::MeetingMatches) -> Self {
        Self {
            chapters: matches
                .chapters
                .into_iter()
                .map(|chapter| ChapterMatch {
                    title: convert_all(chapter.title),
                    summary: convert_all(chapter.summary),
                })
                .collect(),
            turns: matches.turns.into_iter().map(convert_all).collect(),
        }
    }
}

/// How Copy and Export write a meeting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ExportFormat {
    Markdown,
    PlainText,
    Json,
}

impl From<ExportFormat> for export::ExportFormat {
    fn from(format: ExportFormat) -> Self {
        match format {
            ExportFormat::Markdown => Self::Markdown,
            ExportFormat::PlainText => Self::PlainText,
            ExportFormat::Json => Self::Json,
        }
    }
}

/// Which part of a meeting Copy and Export write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ExportPart {
    Summary,
    Transcript,
    All,
    /// One chapter of the summary, by its place: its title, its line and its transcript (Copy Section).
    Chapter {
        index: u32,
    },
}

impl From<ExportPart> for export::ExportPart {
    fn from(part: ExportPart) -> Self {
        match part {
            ExportPart::Summary => Self::Summary,
            ExportPart::Transcript => Self::Transcript,
            ExportPart::All => Self::All,
            ExportPart::Chapter { index } => Self::Chapter(index as usize),
        }
    }
}

/// Where a meeting is: recording, waiting for or running a step, ready, or failed at a step.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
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

impl From<records::MeetingPhase> for MeetingPhase {
    fn from(phase: records::MeetingPhase) -> Self {
        use records::MeetingPhase as Core;
        match phase {
            Core::Recording => Self::Recording,
            Core::Captured => Self::Captured,
            Core::Transcribing => Self::Transcribing,
            Core::Transcribed => Self::Transcribed,
            Core::Summarizing => Self::Summarizing,
            Core::Ready => Self::Ready,
            Core::Failed {
                step,
                error,
                needs_setup,
            } => Self::Failed {
                step: step.into(),
                error,
                needs_setup,
            },
        }
    }
}

/// A pipeline step: the one a meeting goes on with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MeetingStep {
    Transcribe,
    Summarize,
}

impl From<steps::Step> for MeetingStep {
    fn from(step: steps::Step) -> Self {
        match step {
            steps::Step::Transcribe => Self::Transcribe,
            steps::Step::Summarize => Self::Summarize,
        }
    }
}

impl From<MeetingStep> for steps::Step {
    fn from(step: MeetingStep) -> Self {
        match step {
            MeetingStep::Transcribe => Self::Transcribe,
            MeetingStep::Summarize => Self::Summarize,
        }
    }
}

/// What one run of a meeting does its own way; None: as Settings have it.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RunChoices {
    /// The first step's model.
    pub model: Option<ModelRef>,
    /// The languages spoken in it (ISO 639-1).
    pub languages: Option<Vec<String>>,
    /// What to change in the summary.
    pub note: Option<String>,
}

impl From<RunChoices> for roci_api::RunChoices {
    fn from(choices: RunChoices) -> Self {
        Self {
            model: choices.model.map(Into::into),
            languages: choices.languages,
            note: choices.note,
        }
    }
}

/// The pipeline step a meeting failed at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FailedStep {
    Record,
    Transcribe,
    Summarize,
}

impl From<records::FailedStep> for FailedStep {
    fn from(step: records::FailedStep) -> Self {
        match step {
            records::FailedStep::Record => Self::Record,
            records::FailedStep::Transcribe => Self::Transcribe,
            records::FailedStep::Summarize => Self::Summarize,
        }
    }
}

/// One speaker's stretch of talk, from `start_ms`, with the quiet before it when that was a pause.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct TurnLine {
    pub start_ms: i64,
    pub range: TextRange,
}

impl From<turns::TurnLine> for TurnLine {
    fn from(line: turns::TurnLine) -> Self {
        Self {
            start_ms: line.start_ms,
            range: line.range.into(),
        }
    }
}

impl From<turns::Turn> for Turn {
    fn from(turn: turns::Turn) -> Self {
        Self {
            speaker: turn.speaker,
            start_ms: turn.start_ms,
            text: turn.text,
            pause_before_ms: turn.pause_before_ms,
            chapter: turn.chapter.and_then(|chapter| u32::try_from(chapter).ok()),
            lines: convert_all(turn.lines),
        }
    }
}

/// A meeting's summary in its sections; its action items are the meeting's to-dos.
#[derive(Debug, Clone, uniffi::Record)]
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
#[derive(Debug, Clone, uniffi::Record)]
pub struct Chapter {
    pub title: String,
    pub summary: String,
    pub start_ms: i64,
}

impl From<transcripts::Chapter> for Chapter {
    fn from(chapter: transcripts::Chapter) -> Self {
        Self {
            title: chapter.title,
            summary: chapter.summary,
            start_ms: chapter.start_ms,
        }
    }
}

impl From<transcripts::Summary> for Summary {
    fn from(summary: transcripts::Summary) -> Self {
        Self {
            overview: summary.overview,
            key_points: summary.key_points,
            decisions: summary.decisions,
            next_steps: summary.next_steps,
            filled_notes: convert_all(summary.filled_notes),
            chapters: convert_all(summary.chapters),
            updated_at: summary.updated_at,
        }
    }
}

/// One line of the user's notes and the summary's filled-in text for it.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FilledNote {
    pub note: String,
    pub text: String,
}

impl From<transcripts::FilledNote> for FilledNote {
    fn from(note: transcripts::FilledNote) -> Self {
        Self {
            note: note.note,
            text: note.text,
        }
    }
}

/// A meeting's notes: one Markdown document.
#[derive(Debug, Clone, uniffi::Record)]
pub struct MeetingNotes {
    pub text: String,
    /// None until the first save.
    pub updated_at: Option<i64>,
}

impl From<notes::MeetingNotes> for MeetingNotes {
    fn from(notes: notes::MeetingNotes) -> Self {
        Self {
            text: notes.text,
            updated_at: notes.updated_at,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct RecordingRow {
    pub id: String,
    pub filename: String,
    /// Where it is kept, under the app's data folder.
    pub path: String,
    pub duration_seconds: Option<f64>,
    pub created_at: i64,
}

impl From<records::RecordingRow> for RecordingRow {
    fn from(row: records::RecordingRow) -> Self {
        Self {
            id: row.id.0,
            filename: row.filename,
            path: row.path,
            duration_seconds: row.duration_seconds,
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
    /// The one meeting it lists (a meeting page); none lists every to-do.
    pub meeting_id: Option<String>,
}

impl From<TodoQuery> for todos::TodoQuery {
    fn from(query: TodoQuery) -> Self {
        Self {
            text: query.text,
            meeting_id: query.meeting_id.map(Into::into),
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
