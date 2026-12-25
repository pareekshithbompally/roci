//! Meetings: their rows, notes, to-dos and reminders, and the pipeline that takes a recording to a summary.

use std::sync::Arc;

use futures::FutureExt;
use futures::future::BoxFuture;
use roci_ai::Result as AiResult;
use roci_ai::prompts::personalization::PromptPersonalization;
use roci_ai::prompts::transcription::{MeetingContext, Participant, SummaryChange, UserNote};
use roci_ai::providers::{ModelOptions, create_model};
use roci_ai::structured::{AnalysisInput, UsageLog, analyze_meeting};
use roci_ai::tools::ScheduleReminder;
use roci_ai::tools::todo::TodoChange;
use roci_core::events::Event;
use roci_core::integrations::notifications::Notifications;
use roci_core::knowledge::{get_self_profile, list_expected_entities};
use roci_core::library::assets;
use roci_core::meetings::calendar_meta::CalendarMeta;
use roci_core::meetings::categories::{CategoryRow, list_categories};
use roci_core::meetings::corrections::count_name;
use roci_core::meetings::due::local_today;
use roci_core::meetings::export::{ExportFormat, ExportPart, NoteHeadings, export_meeting, read_meeting_content};
use roci_core::meetings::find::{MeetingMatches, find_in_meeting};
use roci_core::meetings::notes;
use roci_core::meetings::records::{self, MeetingCreateInput, MeetingDetail, NewTranscript};
use roci_core::meetings::reminders;
use roci_core::meetings::steps::{Step, StepEnd};
use roci_core::meetings::todos::{self, TodoQuery, TodoSearchResult, TodoUpsertInput, TodoWithReminder};
use roci_core::meetings::transcripts::{
    ActionItemInput, Chapter, FilledNote, SummarySaveInput, SummarySaved, SummarySections,
};
use roci_core::meetings::{self, MeetingId, TodoId};
use roci_core::models::registry::keys::ModelRef;
use roci_core::models::registry::read_setting_values;
use roci_core::models::registry::summary::require_summary_model;
use roci_core::models::reservation::{wait_until_released, wait_until_reserved};
use roci_core::settings::personalization::read_personalization;
use roci_core::transcription::format::parse_clock;
use roci_core::transcription::list_terms;
use roci_core::transcription::meeting::{StepOutcome, TranscribeFrom, find_next_step};
use roci_core::transcription::pipeline::CancelToken;
use roci_core::transcription::turns::TurnPage;

use tokio::sync::broadcast::{self, error::RecvError};

use crate::error::describe_failure;
use crate::excerpt::{NOTICE_CHARS, make_excerpt};
use crate::notices::{TODO_REMINDER_PREFIX, make_todo_reminder_id, make_todo_reminder_notice};
use crate::personalization::{PersonalizationProblem, make_prompt_personalization};
use crate::{ApiError, ApiResult, Backend};
use serde::Deserialize;

/// What one run of a meeting does its own way; None: as Settings have it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunChoices {
    /// The first step's model.
    pub model: Option<ModelRef>,
    /// The languages spoken in it (ISO 639-1).
    pub languages: Option<Vec<String>>,
    /// What to change in the summary.
    pub note: Option<String>,
}

/// Where a summary's usage rows are filed.
const SUMMARY_USAGE: &str = "summary";

/// A meeting made from a file: a WAV recording (the Mac app converts other audio first) or a transcript's text.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ImportInput {
    pub title: String,
    /// A WAV file, copied in as the meeting's recording.
    pub audio_path: Option<String>,
    /// A transcript's plain text (subtitles already stripped of timecodes).
    pub transcript: Option<String>,
    /// When the meeting happened; now when not given.
    pub created_at: Option<i64>,
}

/// The recordings an import takes: copied in as they are, so WAV only.
pub(crate) const IMPORT_AUDIO_EXTENSIONS: [&str; 1] = ["wav"];
/// The transcripts an import takes, kept as their text.
pub(crate) const IMPORT_TRANSCRIPT_EXTENSIONS: [&str; 4] = ["txt", "md", "vtt", "srt"];

impl Backend {
    /// Creates a meeting from an import and starts its pipeline once the import queue gives it a turn; returns its id.
    pub async fn import_meeting(&self, input: ImportInput) -> ApiResult<String> {
        let id = roci_core::new_id();
        let (source, status, recording_filename, transcript) = match (&input.audio_path, &input.transcript) {
            (Some(audio), None) => {
                let filename = format!("{id}.wav");
                let target = self
                    .store()
                    .paths()
                    .app_data
                    .join(assets::build_recording_path(&filename));
                let source = std::path::PathBuf::from(audio);
                tokio::task::spawn_blocking(move || {
                    if let Some(folder) = target.parent() {
                        std::fs::create_dir_all(folder)?;
                    }
                    std::fs::copy(source, target).map(|_| ())
                })
                .await
                .map_err(|e| ApiError::new("internal", e.to_string()))?
                .map_err(|e| ApiError::new("io", e.to_string()))?;
                ("audio-import", "captured", Some(filename), None)
            }
            (None, Some(text)) if !text.trim().is_empty() => (
                "transcript-import",
                "transcribed",
                None,
                Some(NewTranscript {
                    text: text.trim().to_string(),
                    language: None,
                    model: None,
                    segments: None,
                }),
            ),
            _ => {
                return Err(ApiError::new(
                    "invalid_input",
                    "an import needs one WAV file or a transcript's text",
                ));
            }
        };
        meetings::create_meeting(
            self.store(),
            MeetingCreateInput {
                id: MeetingId(id.clone()),
                title: input.title,
                status: status.into(),
                // The names the old app gave imports, kept for saved meetings (docs/adr/0015).
                input_source: Some(source.into()),
                recording_filename,
                calendar_event_id: None,
                calendar_meta: None,
                created_at: input.created_at,
                transcript,
            },
        )
        .await?;
        self.run_meetings_in_turn(vec![id.clone()], true, "an imported meeting");
        Ok(id)
    }

    /// A meeting with its transcript, summary, recordings, notes and to-dos.
    pub async fn get_meeting(&self, id: String) -> ApiResult<MeetingDetail> {
        let id = MeetingId(id);
        Ok(self
            .store()
            .read_blocking(move |conn| records::get_meeting(conn, &id))
            .await?)
    }

    /// Turns `from..from + limit` of a meeting's transcript, with how many it has.
    pub async fn get_meeting_turns(&self, id: String, from: u32, limit: u32) -> ApiResult<TurnPage> {
        let id = MeetingId(id);
        Ok(self
            .store()
            .read_blocking(move |conn| records::get_meeting_turns(conn, &id, from as usize, limit as usize))
            .await?)
    }

    /// Where `query` matches in a meeting's chapters and transcript turns (⌘F on its page).
    pub async fn find_in_meeting(&self, id: String, query: String) -> ApiResult<MeetingMatches> {
        let meeting = self.get_meeting(id).await?;
        Ok(find_in_meeting(&meeting, &query))
    }

    /// `part` of a meeting written in `format` (Copy and Export), under the user's `headings`.
    pub async fn export_meeting(
        &self,
        id: String,
        headings: NoteHeadings,
        format: ExportFormat,
        part: ExportPart,
    ) -> ApiResult<String> {
        let todos = self.list_meeting_todos(id.clone()).await?;
        let meeting = self.get_meeting(id).await?;
        let content = read_meeting_content(&meeting, &todos, &headings);
        Ok(export_meeting(&content, &headings, format, part))
    }

    /// The ids among `ids` that are meetings still kept.
    pub async fn list_existing_meetings(&self, ids: Vec<String>) -> ApiResult<Vec<String>> {
        let ids: Vec<MeetingId> = ids.into_iter().map(MeetingId).collect();
        let kept = self
            .store()
            .read_blocking(move |conn| records::list_existing_meetings(conn, &ids))
            .await?;
        Ok(kept.into_iter().map(|id| id.0).collect())
    }

    pub async fn rename_meeting(&self, id: String, title: String) -> ApiResult<()> {
        Ok(meetings::rename_meeting(self.store(), MeetingId(id), title).await?)
    }

    /// Deletes a meeting and everything it owns (a running step is cancelled first).
    pub async fn delete_meeting(&self, id: String) -> ApiResult<()> {
        self.cancel_meeting(id.clone());
        Ok(meetings::delete_meeting(self.store(), MeetingId(id)).await?)
    }

    pub async fn list_categories(&self) -> ApiResult<Vec<CategoryRow>> {
        Ok(self.store().read_blocking(list_categories).await?)
    }
}

// ── Notes, to-dos, reminders ──

impl Backend {
    /// Saves a meeting's notes, one Markdown document.
    pub async fn save_meeting_notes(&self, meeting_id: String, text: String) -> ApiResult<()> {
        Ok(meetings::save_meeting_notes(self.store(), MeetingId(meeting_id), text).await?)
    }

    /// The To-dos list today: what `query` matches, by section, a page at a time, with the open and done counts.
    pub async fn list_todos(&self, query: TodoQuery, limit: u32, offset: u32) -> ApiResult<TodoSearchResult> {
        let today = local_today();
        Ok(self
            .store()
            .read_blocking(move |conn| todos::search_todos(conn, &query, today, limit, offset))
            .await?)
    }

    pub async fn list_meeting_todos(&self, meeting_id: String) -> ApiResult<Vec<TodoWithReminder>> {
        let id = MeetingId(meeting_id);
        Ok(self
            .store()
            .read_blocking(move |conn| todos::list_meeting_todos(conn, &id))
            .await?)
    }

    pub async fn save_todo(&self, input: TodoUpsertInput) -> ApiResult<()> {
        Ok(meetings::save_todo(self.store(), input).await?)
    }

    /// Ticks a to-do done or open again; done, its reminder is cancelled (it has nothing left to remind of).
    pub async fn set_todo_completed(&self, id: String, completed: bool) -> ApiResult<()> {
        meetings::set_todo_completed(self.store(), TodoId(id), completed).await?;
        if completed {
            self.inner.todo_reminders.withdraw_finished().await?;
        }
        Ok(())
    }

    pub async fn delete_todo(&self, id: String) -> ApiResult<()> {
        Ok(meetings::delete_todo(self.store(), TodoId(id)).await?)
    }

    /// Reminds of a to-do at `at_ms` (Settings › Notifications › To-do reminders), replacing an earlier reminder.
    pub async fn schedule_todo_reminder(&self, todo_id: String, at_ms: i64) -> ApiResult<()> {
        self.inner.todo_reminders.schedule(todo_id, at_ms).await
    }

    /// Takes a to-do's reminder away: its notification and its row.
    pub async fn remove_todo_reminder(&self, todo_id: String) -> ApiResult<()> {
        self.inner.todo_reminders.cancel(todo_id).await
    }
}

// ── The pipeline ──

impl Backend {
    /// Runs a meeting on from Rust's next step (Transcribe, Summarize, Retry); the last step's outcome.
    pub async fn run_meeting(&self, id: String) -> ApiResult<StepOutcome> {
        let id = MeetingId(id);
        let lookup = id.clone();
        let meeting = self
            .store()
            .read_blocking(move |conn| records::find_meeting(conn, &lookup))
            .await?;
        let Some(step) = meeting.and_then(|m| find_next_step(&m.status)) else {
            return Ok(StepOutcome::Done);
        };
        self.run_meeting_from(id, step, TranscribeFrom::Recording, &RunChoices::default())
            .await
    }

    /// Runs a meeting again from `first`, told `names` from now on; its text stays until the new one is saved.
    pub async fn redo_meeting(
        &self,
        id: String,
        first: Step,
        names: Vec<String>,
        choices: RunChoices,
    ) -> ApiResult<StepOutcome> {
        let id = MeetingId(id);
        meetings::save_names(self.store(), id.clone(), names).await?;
        self.run_meeting_from(id, first, TranscribeFrom::Recording, &choices)
            .await
    }

    /// Swaps a meeting with the version its last redo replaced; again brings this one back.
    pub async fn restore_meeting_version(&self, id: String) -> ApiResult<()> {
        Ok(meetings::restore_version(self.store(), MeetingId(id)).await?)
    }

    /// How many times a meeting says `heard` where it should say `name`.
    pub async fn count_name(&self, id: String, heard: String, name: String) -> ApiResult<usize> {
        let id = MeetingId(id);
        Ok(self
            .store()
            .read_blocking(move |conn| count_name(conn, &id, &heard, &name))
            .await?)
    }

    /// Writes `heard` as `name` everywhere a meeting says it; `remember` adds it to the vocabulary, or says why it can't.
    pub async fn correct_name(
        &self,
        id: String,
        heard: String,
        name: String,
        remember: bool,
    ) -> ApiResult<Option<PersonalizationProblem>> {
        if remember && let Some(problem) = self.remember_spelling(&heard, &name).await? {
            return Ok(Some(problem));
        }
        meetings::correct_name(self.store(), MeetingId(id), heard, name).await?;
        Ok(None)
    }

    /// Runs each meeting's pipeline one after another, `queued` ones each in a turn of the import queue: a backlog never runs at once.
    pub(crate) fn run_meetings_in_turn(&self, ids: Vec<String>, queued: bool, what: &'static str) {
        let backend = self.clone();
        tokio::spawn(async move {
            for id in ids {
                // At most Settings › General's imports at once run their pipeline; the rest wait their turn.
                let _turn = if queued {
                    Some(backend.inner.imports.acquire_slot().await)
                } else {
                    None
                };
                if let Err(error) = backend.run_meeting(id).await {
                    tracing::warn!("{what}: the pipeline failed: {}", error.message);
                }
            }
        });
    }

    /// Stops a meeting's running step; what was saved stays, and the meeting waits for that step again.
    pub fn cancel_meeting(&self, id: String) {
        if let Some(cancel) = self.inner.running.lock().get(&id) {
            cancel.cancel();
        }
    }

    /// Transcribe (with `from`'s transcript), then summarize once the transcript is saved.
    pub(crate) async fn run_meeting_from(
        &self,
        id: MeetingId,
        first: Step,
        from: TranscribeFrom,
        choices: &RunChoices,
    ) -> ApiResult<StepOutcome> {
        let Some(cancel) = self.begin_running(&id) else {
            return Ok(StepOutcome::Refused);
        };
        let ran = self.run_steps(&id, first, from, choices, &cancel).await;
        self.end_running(&id);
        ran
    }

    async fn run_steps(
        &self,
        id: &MeetingId,
        first: Step,
        from: TranscribeFrom,
        choices: &RunChoices,
        cancel: &CancelToken,
    ) -> ApiResult<StepOutcome> {
        if first == Step::Summarize {
            return run_outside_conversations(cancel, |stop| {
                async move { self.run_summarize_step(id, choices, true, &stop).await }.boxed()
            })
            .await;
        }
        let transcribed = run_outside_conversations(cancel, |stop| {
            async move { self.run_transcribe_step(id, from, choices, &stop).await }.boxed()
        })
        .await?;
        if transcribed != StepOutcome::Done {
            return Ok(transcribed);
        }
        // The model chosen was the first step's.
        let choices = &RunChoices {
            model: None,
            ..choices.clone()
        };
        run_outside_conversations(cancel, |stop| {
            async move { self.run_summarize_step(id, choices, false, &stop).await }.boxed()
        })
        .await
    }

    /// The meeting's cancel token for the run starting now; none when a run of it is already going (it keeps its own).
    pub(crate) fn begin_running(&self, id: &MeetingId) -> Option<CancelToken> {
        let mut running = self.inner.running.lock();
        if running.contains_key(id.as_str()) {
            return None;
        }
        let cancel = CancelToken::new();
        running.insert(id.0.clone(), cancel.clone());
        Some(cancel)
    }

    pub(crate) fn end_running(&self, id: &MeetingId) {
        self.inner.running.lock().remove(id.as_str());
    }

    /// The summarize step under the store's guard: done, cancelled, or failed with why (recorded on the meeting).
    async fn run_summarize_step(
        &self,
        id: &MeetingId,
        choices: &RunChoices,
        same_transcript: bool,
        cancel: &CancelToken,
    ) -> ApiResult<StepOutcome> {
        let store = self.store();
        if !meetings::begin_step(store, id.clone(), Step::Summarize).await? {
            return Ok(StepOutcome::Refused);
        }
        let written = tokio::select! {
            written = self.write_summary(id, choices, same_transcript) => Some(written),
            () = cancel.cancelled() => None,
        };
        let (end, outcome) = match written {
            None => (StepEnd::Cancelled, StepOutcome::Cancelled),
            Some(Ok(_)) => (StepEnd::Done, StepOutcome::Done),
            Some(Err(error)) => {
                tracing::error!(%id, "summarize step failed: {error}");
                let needs_setup = error.recovery().is_some_and(|recovery| recovery.is_setup());
                let error = describe_failure(&error);
                let end = StepEnd::Failed {
                    error: error.clone(),
                    needs_setup,
                };
                (end, StepOutcome::Failed { error })
            }
        };
        if let Err(error) = meetings::end_step(store, id.clone(), Step::Summarize, end).await {
            tracing::error!(%id, "ending the summarize step failed: {error}");
        }
        if outcome == StepOutcome::Done {
            self.post_recording_ready(id).await;
        }
        Ok(outcome)
    }

    /// The saved transcript → title, summary, action items, categories and knowledge, saved with the meeting.
    async fn write_summary(
        &self,
        id: &MeetingId,
        choices: &RunChoices,
        same_transcript: bool,
    ) -> roci_ai::Result<SummarySaved> {
        let store = self.store();
        let lookup = id.clone();
        let (meeting, categories, notes, settings, profile, people) = store
            .read_blocking(move |conn| {
                let meeting = records::get_meeting(conn, &lookup)?;
                let categories = list_categories(conn)?;
                let notes = notes::get_meeting_notes(conn, &lookup)?;
                let transcript = meeting.transcript.as_ref().map_or("", |t| t.text.as_str());
                let people = list_expected_entities(conn, &lookup, transcript)?;
                Ok((
                    meeting,
                    categories,
                    notes,
                    read_setting_values(conn)?,
                    get_self_profile(conn)?,
                    people,
                ))
            })
            .await?;
        let transcript = meeting
            .transcript
            .as_ref()
            .map(|t| t.text.clone())
            .filter(|text| !text.is_empty())
            .ok_or_else(|| roci_ai::Error::InvalidInput("This meeting has no transcript to summarize.".into()))?;
        self.inner.models_dev.ensure_loaded().await;
        let resolved = require_summary_model(store, &self.inner.models, choices.model.as_ref()).await?;
        let runtimes = self.build_runtimes(&resolved).await?;
        let model = create_model(&resolved, &ModelOptions::default(), &runtimes)?;
        let note_lines = notes::list_note_lines(&notes.text);
        let personalization = PromptPersonalization {
            terms: list_terms(&meeting.names),
            ..make_prompt_personalization(&read_personalization(&settings), profile, None)
        };
        let input = AnalysisInput {
            transcript,
            categories: categories.into_iter().map(|c| c.name).collect(),
            meeting_context: read_meeting_context(&meeting),
            people,
            user_notes: note_lines
                .iter()
                .map(|line| UserNote {
                    text: line.clone(),
                    created_at: notes.created_at.unwrap_or(meeting.created_at),
                })
                .collect(),
            change: make_summary_change(choices, same_transcript.then_some(&meeting)),
            personalization,
            context_tokens: self.read_context_tokens(&resolved, &settings),
        };
        let log = UsageLog {
            store: store.clone(),
            models_dev: self.inner.models_dev.clone(),
            category: SUMMARY_USAGE.into(),
            session_id: Some(id.0.clone()),
            provider: resolved.provider.clone(),
            model: resolved.model_id.clone(),
        };
        let analysis = analyze_meeting(&model, &input, Some(&log)).await?;
        let summary = &analysis.summary;
        let data = SummarySections {
            key_discussion_points: summary.key_discussion_points.clone(),
            decisions_made: summary.decisions_made.clone(),
            next_steps: summary.next_steps.clone(),
            // Only the paired notes are written; `enhancedNotes` is read from older rows.
            enhanced_notes: None,
            filled_notes: FilledNote::pair(&note_lines, summary.enhanced_notes.as_deref().unwrap_or_default()),
            // A chapter whose start isn't a transcript time is left out: it could be shown nowhere.
            chapters: summary
                .chapters
                .iter()
                .filter_map(|chapter| {
                    Some(Chapter {
                        title: chapter.title.clone(),
                        summary: chapter.summary.clone(),
                        start_ms: (parse_clock(&chapter.start)? * 1000.0) as i64,
                    })
                })
                .collect(),
        };
        let input = SummarySaveInput {
            meeting_id: id.clone(),
            title: analysis.title.clone(),
            overview: summary.overview.clone(),
            data: data.to_json(),
            categories: analysis.categories.clone(),
            action_items: summary
                .action_items
                .iter()
                .map(|item| ActionItemInput {
                    text: item.text.clone(),
                    owner: item.owner.clone(),
                    due_date: item.due_date.clone(),
                })
                .collect(),
            knowledge: Some(analysis.knowledge),
        };
        Ok(meetings::save_summary(store, input).await?)
    }
}

/// Runs a pipeline step while no voice conversation holds the models: one that starts stops it, and it runs again after.
async fn run_outside_conversations<'a>(
    cancel: &CancelToken,
    step: impl Fn(CancelToken) -> BoxFuture<'a, ApiResult<StepOutcome>>,
) -> ApiResult<StepOutcome> {
    loop {
        tokio::select! {
            () = wait_until_released() => {}
            () = cancel.cancelled() => return Ok(StepOutcome::Cancelled),
        }
        let stop = CancelToken::new();
        let mut running = step(stop.clone());
        let ran = tokio::select! {
            ran = &mut running => return ran,
            () = cancel.cancelled() => {
                stop.cancel();
                return running.await;
            }
            () = wait_until_reserved() => {
                stop.cancel();
                running.await?
            }
        };
        // It may have ended just before it was stopped.
        if ran != StepOutcome::Cancelled {
            return Ok(ran);
        }
    }
}

/// What the user asks of the summary, with the one `written` before, which it is about.
fn make_summary_change(choices: &RunChoices, written: Option<&MeetingDetail>) -> Option<SummaryChange> {
    let note = choices.note.as_deref().map(str::trim).filter(|note| !note.is_empty())?;
    Some(SummaryChange {
        note: note.to_string(),
        previous: written.filter(|meeting| meeting.summary.is_some()).map(|meeting| {
            let headings = NoteHeadings::default();
            let content = read_meeting_content(meeting, &[], &headings);
            export_meeting(&content, &headings, ExportFormat::Markdown, ExportPart::Summary)
        }),
    })
}

/// The calendar event the meeting was recorded for, for action-item owners.
fn read_meeting_context(meeting: &MeetingDetail) -> Option<MeetingContext> {
    let meta = CalendarMeta::read(meeting.calendar_meta.as_deref())?;
    let scheduled_start = meta.scheduled_start.filter(|s| !s.is_empty())?;
    let participants: Vec<Participant> = meta
        .participants
        .iter()
        .map(|p| Participant {
            name: p.name().map(str::to_string),
            email: p.email().map(str::to_string),
        })
        .collect();
    if participants.is_empty() {
        return None;
    }
    let title = meta
        .scheduled_title
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| meeting.title.clone());
    Some(MeetingContext {
        title,
        participants,
        scheduled_start: Some(scheduled_start),
    })
}

impl Backend {
    /// "Recording ready": the meeting's summary is written (Settings › Notifications › Recording ready).
    async fn post_recording_ready(&self, id: &MeetingId) {
        let lookup = id.clone();
        let Ok(meeting) = self
            .store()
            .read_blocking(move |conn| records::get_meeting(conn, &lookup))
            .await
        else {
            return;
        };
        let body = meeting
            .summary
            .as_ref()
            .map(|summary| make_excerpt(&summary.overview, NOTICE_CHARS))
            .filter(|excerpt| !excerpt.is_empty())
            .unwrap_or_else(|| "Its transcript and summary are ready.".into());
        self.inner.notifications.post_notice(&crate::notices::make_notice(
            roci_core::settings::notification_prefs::NotificationKind::RecordingReady,
            format!("recording-ready:{}", id.as_str()),
            meeting.title.clone(),
            body,
            Some(format!("meeting:{}", id.as_str())),
        ));
    }
}

/// To-do reminders, as chat approvals and the app's MCP server schedule them: a system notice, recorded on the to-do.
pub(crate) struct TodoReminders {
    pub(crate) store: roci_core::store::Store,
    pub(crate) notifications: Arc<Notifications>,
}

impl TodoReminders {
    pub(crate) async fn schedule(&self, todo_id: String, at_ms: i64) -> ApiResult<()> {
        let ids = vec![TodoId(todo_id.clone())];
        let todo = self
            .store
            .read_blocking(move |conn| todos::get_todos(conn, &ids))
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| ApiError::new("not_found", format!("no to-do {todo_id}")))?;
        let notice = make_todo_reminder_notice(
            &todo.id,
            &todo.text,
            todo.meeting_title.as_deref(),
            todo.meeting_id.as_ref(),
        );
        let notice_id = notice.id.clone();
        self.notifications.schedule_notice(notice, at_ms);
        // The notice's own id, hashed: the number the old app recorded as the notification's.
        let notification_id = notice_id
            .bytes()
            .fold(0i32, |h, b| h.wrapping_mul(31).wrapping_add(i32::from(b)));
        Ok(meetings::save_todo_reminder(&self.store, TodoId(todo_id), notification_id, at_ms).await?)
    }

    /// Withdraws a to-do's reminder notification and cancels its row; none is fine.
    pub(crate) async fn cancel(&self, todo_id: String) -> ApiResult<()> {
        let id = TodoId(todo_id);
        self.notifications.remove_notices(&[make_todo_reminder_id(&id)]);
        Ok(meetings::cancel_todo_reminder(&self.store, id).await?)
    }

    /// Queues the saved reminders still ahead afresh, so their switch and permission apply to them in this run too.
    async fn restore(&self) -> ApiResult<()> {
        let saved = self.store.read_blocking(reminders::list_scheduled_reminders).await?;
        self.notifications.remove_pending_with_prefix(TODO_REMINDER_PREFIX);
        let now = roci_core::now_ms();
        for reminder in saved.into_iter().filter(|reminder| reminder.fire_at > now) {
            let notice = make_todo_reminder_notice(
                &reminder.todo_id,
                &reminder.todo_text,
                reminder.meeting_title.as_deref(),
                reminder.meeting_id.as_ref(),
            );
            self.notifications.schedule_notice(notice, reminder.fire_at);
        }
        Ok(())
    }

    /// Withdraws what no longer reminds of anything: to-dos done or deleted, by any route.
    async fn withdraw_stale(&self) -> ApiResult<()> {
        self.withdraw_finished().await?;
        self.withdraw_owed().await
    }

    /// Cancels the reminders of to-dos already done, and withdraws their notices.
    async fn withdraw_finished(&self) -> ApiResult<()> {
        let finished = meetings::cancel_finished_reminders(&self.store).await?;
        if !finished.is_empty() {
            let notices: Vec<String> = finished.iter().map(make_todo_reminder_id).collect();
            self.notifications.remove_notices(&notices);
        }
        Ok(())
    }

    /// Withdraws the notices still queued for deleted to-dos, then forgets them.
    async fn withdraw_owed(&self) -> ApiResult<()> {
        let owed = self.store.read_blocking(assets::list_owed_notices).await?;
        if owed.is_empty() {
            return Ok(());
        }
        let notices: Vec<String> = owed.iter().map(|one| make_todo_reminder_id(&one.todo_id)).collect();
        self.notifications.remove_notices(&notices);
        let done: Vec<i64> = owed.iter().map(|one| one.id).collect();
        Ok(self
            .store
            .write_blocking(move |conn| assets::clear_notices(conn, &done))
            .await?)
    }
}

/// Keeps macOS's queue in line with the saved to-do reminders: restored at launch, stale ones withdrawn on each change.
pub(crate) fn follow_todo_reminders(reminders: &Arc<TodoReminders>) {
    let mut events = reminders.store.events().subscribe_events();
    let reminders = Arc::downgrade(reminders);
    tokio::spawn(async move {
        let mut restored = false;
        loop {
            let Some(reminders) = reminders.upgrade() else { return };
            if let Err(error) = reminders.withdraw_stale().await {
                tracing::warn!("done or deleted to-dos' reminders not withdrawn: {error}");
            }
            if !std::mem::replace(&mut restored, true)
                && let Err(error) = reminders.restore().await
            {
                tracing::warn!("saved to-do reminders not queued again: {error}");
            }
            drop(reminders);
            if !wait_for_todo_change(&mut events).await {
                return;
            }
        }
    });
}

/// Waits until to-dos may have been done or deleted; false once the store is gone.
async fn wait_for_todo_change(events: &mut broadcast::Receiver<Event>) -> bool {
    loop {
        match events.recv().await {
            Ok(Event::TodosChanged { .. } | Event::MeetingDeleted { .. }) | Err(RecvError::Lagged(_)) => return true,
            Ok(_) => {}
            Err(RecvError::Closed) => return false,
        }
    }
}

impl ScheduleReminder for TodoReminders {
    fn schedule_reminder<'a>(&'a self, change: &'a TodoChange, todo_id: &'a str) -> BoxFuture<'a, AiResult<()>> {
        Box::pin(async move {
            let Some(at) = change.reminder_date_time.as_deref().and_then(read_local_time) else {
                return Ok(());
            };
            self.schedule(todo_id.to_owned(), at).await.map_err(to_reminder_error)
        })
    }

    fn cancel_reminder<'a>(&'a self, todo_id: &'a str) -> BoxFuture<'a, AiResult<()>> {
        Box::pin(async move { self.cancel(todo_id.to_owned()).await.map_err(to_reminder_error) })
    }
}

fn to_reminder_error(error: ApiError) -> roci_ai::Error {
    roci_ai::Error::Core(roci_core::Error::Internal(error.message))
}

/// A wall-clock `YYYY-MM-DDTHH:MM` on this Mac, as Unix ms.
pub(crate) fn read_local_time(text: &str) -> Option<i64> {
    let civil = jiff::civil::DateTime::strptime("%Y-%m-%dT%H:%M", text).ok()?;
    Some(
        civil
            .to_zoned_datetime(jiff::tz::TimeZone::system())
            .ok()?
            .timestamp()
            .as_millisecond(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use parking_lot::Mutex;
    use roci_core::events::Events;
    use roci_core::integrations::notifications::{Category, Notice, NotificationStatus, Notifier, PermissionAnswer};

    // A deleted to-do, alone or with its meeting, leaves no notice owed to macOS.
    #[tokio::test]
    async fn a_deleted_to_do_has_its_reminder_withdrawn() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        let input = TodoUpsertInput {
            id: TodoId("gone".into()),
            meeting_id: None,
            text: "Call Ana".into(),
            owner: None,
            due_date: None,
            completed: None,
            source: None,
            created_at: None,
        };
        backend.save_todo(input).await.unwrap();
        backend
            .schedule_todo_reminder("gone".into(), 1_900_000_000_000)
            .await
            .unwrap();
        backend.delete_todo("gone".into()).await.unwrap();
        backend.inner.todo_reminders.withdraw_owed().await.unwrap();
        let owed = backend.store().read_blocking(assets::list_owed_notices).await.unwrap();
        assert!(owed.is_empty());
    }

    // A to-do ticked done loses its reminder (nothing left to remind of); removing one takes it away too.
    #[tokio::test]
    async fn a_done_or_removed_to_do_reminder_is_cancelled() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        for id in ["a", "b"] {
            let input = TodoUpsertInput {
                id: TodoId(id.into()),
                meeting_id: None,
                text: format!("Do {id}"),
                owner: None,
                due_date: None,
                completed: None,
                source: None,
                created_at: None,
            };
            backend.save_todo(input).await.unwrap();
            backend
                .schedule_todo_reminder(id.into(), 1_900_000_000_000)
                .await
                .unwrap();
        }
        backend.set_todo_completed("a".into(), true).await.unwrap();
        backend.remove_todo_reminder("b".into()).await.unwrap();
        let ids = [TodoId("a".into()), TodoId("b".into())];
        let todos = backend
            .store()
            .read_blocking(move |conn| todos::get_todos(conn, &ids))
            .await
            .unwrap();
        assert_eq!(todos.len(), 2);
        assert!(todos.iter().all(|todo| todo.reminder.is_none()));
    }

    // An approved change that clears the reminder takes it away; one that doesn't name it leaves it.
    #[tokio::test]
    async fn an_approved_change_clears_a_reminder_only_when_it_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        let input = TodoUpsertInput {
            id: TodoId("a".into()),
            meeting_id: None,
            text: "Call Ana".into(),
            owner: None,
            due_date: None,
            completed: None,
            source: None,
            created_at: None,
        };
        backend.save_todo(input).await.unwrap();
        backend
            .schedule_todo_reminder("a".into(), 1_900_000_000_000)
            .await
            .unwrap();
        for (cleared, is_kept) in [(vec![], true), (vec!["reminder_at"], false)] {
            let change: TodoChange = serde_json::from_value(serde_json::json!({
                "action": "update", "todo_id": "a", "text": "Call Ana", "cleared": cleared,
            }))
            .unwrap();
            let reminders: &dyn ScheduleReminder = &*backend.inner.todo_reminders;
            roci_ai::tools::todo::commit_todo_change(backend.store(), &change, Some(reminders))
                .await
                .unwrap();
            let todo = backend
                .store()
                .read_blocking(|conn| todos::get_todos(conn, &[TodoId("a".into())]))
                .await
                .unwrap()
                .remove(0);
            assert_eq!(todo.reminder.is_some(), is_kept);
        }
    }

    /// Records what is handed to macOS, and which queued notices are cleared.
    #[derive(Default)]
    struct FakeNotifier {
        shown: Mutex<Vec<(Notice, Option<i64>)>>,
        cleared: Mutex<Vec<String>>,
    }

    impl Notifier for FakeNotifier {
        fn get_status(&self) -> roci_core::Result<NotificationStatus> {
            Ok(NotificationStatus::Authorized)
        }
        fn request_permission(&self) -> roci_core::Result<PermissionAnswer> {
            Ok(PermissionAnswer {
                status: NotificationStatus::Authorized,
                error: None,
            })
        }
        fn set_categories(&self, _categories: Vec<Category>) -> roci_core::Result<()> {
            Ok(())
        }
        fn show_notice(&self, notice: Notice, at_ms: Option<i64>) -> roci_core::Result<()> {
            self.shown.lock().push((notice, at_ms));
            Ok(())
        }
        fn remove_notices(&self, _ids: Vec<String>) -> roci_core::Result<()> {
            Ok(())
        }
        fn remove_pending_with_prefix(&self, prefix: String) -> roci_core::Result<()> {
            self.cleared.lock().push(prefix);
            Ok(())
        }
    }

    // A relaunch queues saved reminders afresh (shown in front too), but not one whose to-do was done elsewhere.
    #[tokio::test]
    async fn saved_reminders_are_queued_again_at_launch() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        let at_ms = roci_core::now_ms() + 3_600_000;
        for id in ["open", "done"] {
            let input = TodoUpsertInput {
                id: TodoId(id.into()),
                meeting_id: None,
                text: format!("Do {id}"),
                owner: None,
                due_date: None,
                completed: None,
                source: None,
                created_at: None,
            };
            backend.save_todo(input).await.unwrap();
            backend.schedule_todo_reminder(id.into(), at_ms).await.unwrap();
        }
        // As chat and Apple's Reminders complete one: past the backend's own switch.
        meetings::set_todo_completed(backend.store(), TodoId("done".into()), true)
            .await
            .unwrap();
        let notifier = Arc::new(FakeNotifier::default());
        let relaunched = TodoReminders {
            store: backend.store().clone(),
            notifications: Arc::new(Notifications::new(Some(notifier.clone()), Events::new())),
        };
        relaunched.withdraw_stale().await.unwrap();
        relaunched.restore().await.unwrap();
        assert_eq!(*notifier.cleared.lock(), [TODO_REMINDER_PREFIX]);
        let shown = notifier.shown.lock();
        let [(notice, at)] = shown.as_slice() else {
            panic!("expected one reminder, got {shown:?}");
        };
        assert_eq!((notice.id.as_str(), *at), ("todo-reminder:open", Some(at_ms)));
        assert!(!notice.quiet_in_front);
        assert_eq!(notice.user_info.get("open").map(String::as_str), Some("todo:open"));
    }

    #[tokio::test]
    async fn a_transcript_import_is_a_transcribed_meeting() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        let id = backend
            .import_meeting(ImportInput {
                title: "Call".into(),
                transcript: Some("  Hello there.  ".into()),
                ..ImportInput::default()
            })
            .await
            .unwrap();
        let meeting = backend.get_meeting(id).await.unwrap();
        assert_eq!(meeting.title, "Call");
        assert_eq!(meeting.input_source.as_deref(), Some("transcript-import"));
        assert_eq!(meeting.transcript.unwrap().text, "Hello there.");
    }

    #[tokio::test]
    async fn an_audio_import_copies_the_recording() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        let wav = dir.path().join("call.wav");
        std::fs::write(&wav, roci_core::transcription::audio::encode_wav(&[0.0; 1600]).unwrap()).unwrap();
        let id = backend
            .import_meeting(ImportInput {
                title: "Call".into(),
                audio_path: Some(wav.display().to_string()),
                ..ImportInput::default()
            })
            .await
            .unwrap();
        assert!(dir.path().join(format!("app/assets/{id}.wav")).exists());
        let meeting = backend.get_meeting(id).await.unwrap();
        assert_eq!(meeting.input_source.as_deref(), Some("audio-import"));
        assert_eq!(meeting.recordings.len(), 1);
    }

    #[tokio::test]
    async fn an_import_needs_one_file_or_text() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        let error = backend.import_meeting(ImportInput::default()).await.unwrap_err();
        assert_eq!(error.code, "invalid_input");
    }
}
