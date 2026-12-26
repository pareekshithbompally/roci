//! From the backend's meetings types to the wire's, and back.

use roci_core::meetings::categories;
use roci_core::meetings::due as core_due;
use roci_core::meetings::export;
use roci_core::meetings::find;
use roci_core::meetings::notes;
use roci_core::meetings::records;
use roci_core::meetings::reminders;
use roci_core::meetings::steps;
use roci_core::meetings::todos;
use roci_core::meetings::transcripts;
use roci_core::models::registry::keys::parse_model_key;
use roci_core::transcription::meeting as core_meeting;
use roci_core::transcription::meeting::find_waiting_step;
use roci_core::transcription::turns;

use super::*;
use crate::*;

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

impl From<records::StopReason> for StopReason {
    fn from(reason: records::StopReason) -> Self {
        match reason {
            records::StopReason::Silence { minutes } => Self::Silence { minutes },
        }
    }
}

impl From<turns::TurnPage> for MeetingTurns {
    fn from(page: turns::TurnPage) -> Self {
        Self {
            turns: convert_all(page.turns),
            total: u32::try_from(page.total).unwrap_or(u32::MAX),
        }
    }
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

impl From<ExportFormat> for export::ExportFormat {
    fn from(format: ExportFormat) -> Self {
        match format {
            ExportFormat::Markdown => Self::Markdown,
            ExportFormat::PlainText => Self::PlainText,
            ExportFormat::Json => Self::Json,
        }
    }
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

impl From<RunChoices> for roci_api::RunChoices {
    fn from(choices: RunChoices) -> Self {
        Self {
            model: choices.model.map(Into::into),
            languages: choices.languages,
            note: choices.note,
        }
    }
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

impl From<transcripts::FilledNote> for FilledNote {
    fn from(note: transcripts::FilledNote) -> Self {
        Self {
            note: note.note,
            text: note.text,
        }
    }
}

impl From<notes::MeetingNotes> for MeetingNotes {
    fn from(notes: notes::MeetingNotes) -> Self {
        Self {
            text: notes.text,
            updated_at: notes.updated_at,
        }
    }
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

impl From<categories::CategoryRow> for CategoryRow {
    fn from(row: categories::CategoryRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            created_at: row.created_at,
        }
    }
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
