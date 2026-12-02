//! Meetings: their rows, notes, to-dos and reminders, and the pipeline that takes a recording to a summary (the old
//! `meetingPipeline` and `unifiedAIService`): transcribe, then — once that is done — analyse the transcript with the
//! Summary model and save it, each step under the store's guard and cancellable.

use roci_ai::prompts::transcription::{MeetingContext, Participant, UserNote};
use roci_ai::providers::{ModelOptions, create_model};
use roci_ai::structured::{AnalysisInput, UsageLog, analyze_meeting, find_context_tokens};
use roci_core::meetings::categories::{CategoryRow, list_categories};
use roci_core::meetings::notes::{self, NoteRow, NoteUpsertInput};
use roci_core::meetings::records::{self, MeetingDetail, MeetingUpsertInput};
use roci_core::meetings::reminders::{self, ReminderDueItem};
use roci_core::meetings::steps::{Step, StepEnd};
use roci_core::meetings::todos::{self, TodoUpsertInput, TodoWithReminder, TodosListResult};
use roci_core::meetings::transcripts::{ActionItemInput, SummarySaveInput, SummarySaved};
use roci_core::meetings::{self, MeetingId, NoteId, TodoId};
use roci_core::models::registry::read_setting_values;
use roci_core::models::registry::summary::require_summary_model;
use roci_core::transcription::meeting::{StepOutcome, TranscribeFrom, find_next_step};
use roci_core::transcription::pipeline::CancelToken;
use serde_json::{Value, json};

use crate::chat::read_personalization;
use crate::error::describe_failure;
use crate::{ApiResult, Backend};

/// Where a summary's usage rows are filed.
const SUMMARY_USAGE: &str = "summary";

impl Backend {
    /// A meeting with its transcript, summary, recordings, notes and to-dos.
    pub async fn get_meeting(&self, id: String) -> ApiResult<MeetingDetail> {
        let id = MeetingId(id);
        Ok(self
            .store()
            .run_blocking(move |conn| records::get_meeting(conn, &id))
            .await?)
    }

    /// The ids among `ids` that are meetings still kept.
    pub async fn list_existing_meetings(&self, ids: Vec<String>) -> ApiResult<Vec<String>> {
        let ids: Vec<MeetingId> = ids.into_iter().map(MeetingId).collect();
        let kept = self
            .store()
            .run_blocking(move |conn| records::list_existing_meetings(conn, &ids))
            .await?;
        Ok(kept.into_iter().map(|id| id.0).collect())
    }

    /// Saves a meeting's title, source, calendar fields or categories.
    pub async fn save_meeting(&self, input: MeetingUpsertInput) -> ApiResult<()> {
        Ok(meetings::save_meeting(self.store(), input).await?)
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
        Ok(self.store().run_blocking(|conn| list_categories(conn)).await?)
    }
}

// ── Notes, to-dos, reminders ──

impl Backend {
    pub async fn list_notes(&self, meeting_id: String) -> ApiResult<Vec<NoteRow>> {
        let id = MeetingId(meeting_id);
        Ok(self
            .store()
            .run_blocking(move |conn| notes::list_notes(conn, &id))
            .await?)
    }

    pub async fn save_note(&self, input: NoteUpsertInput) -> ApiResult<()> {
        Ok(meetings::save_note(self.store(), input).await?)
    }

    pub async fn delete_note(&self, id: String) -> ApiResult<()> {
        Ok(meetings::delete_note(self.store(), NoteId(id)).await?)
    }

    /// Every to-do (or only done or open ones), with its meeting and reminder, a page at a time.
    pub async fn list_todos(
        &self,
        completed: Option<bool>,
        limit: Option<u32>,
        offset: Option<u32>,
    ) -> ApiResult<TodosListResult> {
        Ok(self
            .store()
            .run_blocking(move |conn| todos::list_todos(conn, completed, limit, offset))
            .await?)
    }

    pub async fn list_meeting_todos(&self, meeting_id: String) -> ApiResult<Vec<TodoWithReminder>> {
        let id = MeetingId(meeting_id);
        Ok(self
            .store()
            .run_blocking(move |conn| todos::list_meeting_todos(conn, &id))
            .await?)
    }

    pub async fn get_todos(&self, ids: Vec<String>) -> ApiResult<Vec<TodoWithReminder>> {
        let ids: Vec<TodoId> = ids.into_iter().map(TodoId).collect();
        Ok(self
            .store()
            .run_blocking(move |conn| todos::get_todos(conn, &ids))
            .await?)
    }

    pub async fn save_todo(&self, input: TodoUpsertInput) -> ApiResult<()> {
        Ok(meetings::save_todo(self.store(), input).await?)
    }

    pub async fn set_todo_completed(&self, id: String, completed: bool) -> ApiResult<()> {
        Ok(meetings::set_todo_completed(self.store(), TodoId(id), completed).await?)
    }

    pub async fn delete_todo(&self, id: String) -> ApiResult<()> {
        Ok(meetings::delete_todo(self.store(), TodoId(id)).await?)
    }

    /// Records a to-do's scheduled reminder (the notification the Mac app scheduled), replacing the one it had.
    pub async fn save_reminder(&self, todo_id: String, notification_id: i32, fire_at: i64) -> ApiResult<()> {
        let id = TodoId(todo_id);
        Ok(self
            .store()
            .run_blocking(move |conn| reminders::save_reminder(conn, &id, notification_id, fire_at))
            .await?)
    }

    pub async fn set_reminder_status(&self, todo_id: String, status: String) -> ApiResult<()> {
        let id = TodoId(todo_id);
        Ok(self
            .store()
            .run_blocking(move |conn| reminders::set_reminder_status(conn, &id, &status))
            .await?)
    }

    /// Reminders whose time has come.
    pub async fn list_due_reminders(&self) -> ApiResult<Vec<ReminderDueItem>> {
        Ok(self
            .store()
            .run_blocking(|conn| reminders::list_due_reminders(conn))
            .await?)
    }
}

// ── The pipeline ──

impl Backend {
    /// Runs a meeting from where its status says to ready: transcribe (from the recording), then summarize (Transcribe,
    /// Retry, Re-transcribe). Returns once it has run; nothing to run is fine.
    pub async fn run_meeting(&self, id: String) -> ApiResult<()> {
        let id = MeetingId(id);
        let lookup = id.clone();
        let meeting = self
            .store()
            .run_blocking(move |conn| records::find_meeting(conn, &lookup))
            .await?;
        let Some(step) = meeting.and_then(|m| find_next_step(&m.status)) else {
            return Ok(());
        };
        self.run_meeting_from(id, step, TranscribeFrom::Recording).await
    }

    /// Runs only the summarize step: the saved transcript analysed by the Summary model, and saved.
    pub async fn summarize_meeting(&self, id: String) -> ApiResult<StepOutcome> {
        let id = MeetingId(id);
        let cancel = self.begin_running(&id);
        let outcome = self.run_summarize_step(&id, &cancel).await;
        self.end_running(&id);
        outcome
    }

    /// Stops a meeting's running step; what was saved stays, and the meeting waits for that step again.
    pub fn cancel_meeting(&self, id: String) {
        if let Some(cancel) = self.inner.running.lock().get(&id) {
            cancel.cancel();
        }
    }

    /// Transcribe (with `from`'s transcript), then summarize once the transcript is saved.
    pub(crate) async fn run_meeting_from(&self, id: MeetingId, first: Step, from: TranscribeFrom) -> ApiResult<()> {
        let cancel = self.begin_running(&id);
        let ran = self.run_steps(&id, first, from, &cancel).await;
        self.end_running(&id);
        ran
    }

    async fn run_steps(
        &self,
        id: &MeetingId,
        first: Step,
        from: TranscribeFrom,
        cancel: &CancelToken,
    ) -> ApiResult<()> {
        if first == Step::Transcribe && self.run_transcribe_step(id, from, cancel).await? != StepOutcome::Done {
            return Ok(());
        }
        self.run_summarize_step(id, cancel).await?;
        Ok(())
    }

    /// The meeting's cancel token for the run starting now.
    pub(crate) fn begin_running(&self, id: &MeetingId) -> CancelToken {
        let cancel = CancelToken::new();
        self.inner.running.lock().insert(id.0.clone(), cancel.clone());
        cancel
    }

    pub(crate) fn end_running(&self, id: &MeetingId) {
        self.inner.running.lock().remove(id.as_str());
    }

    /// The summarize step under the store's guard: done, cancelled, or failed with why (recorded on the meeting).
    async fn run_summarize_step(&self, id: &MeetingId, cancel: &CancelToken) -> ApiResult<StepOutcome> {
        let store = self.store();
        if !meetings::begin_step(store, id.clone(), Step::Summarize).await? {
            return Ok(StepOutcome::Refused);
        }
        let written = tokio::select! {
            written = self.write_summary(id) => Some(written),
            () = cancel.cancelled() => None,
        };
        let (end, outcome) = match written {
            None => (StepEnd::Cancelled, StepOutcome::Cancelled),
            Some(Ok(_)) => (StepEnd::Done, StepOutcome::Done),
            Some(Err(error)) => {
                tracing::error!(%id, "summarize step failed: {error}");
                let error = describe_failure(&error);
                (StepEnd::Failed { error: error.clone() }, StepOutcome::Failed { error })
            }
        };
        if let Err(error) = meetings::end_step(store, id.clone(), Step::Summarize, end).await {
            tracing::error!(%id, "ending the summarize step failed: {error}");
        }
        Ok(outcome)
    }

    /// The saved transcript → title, summary, action items, categories and knowledge, saved with the meeting.
    async fn write_summary(&self, id: &MeetingId) -> roci_ai::Result<SummarySaved> {
        let store = self.store();
        let lookup = id.clone();
        let (meeting, categories, mut notes, settings) = store
            .run_blocking(move |conn| {
                let meeting = records::get_meeting(conn, &lookup)?;
                let categories = list_categories(conn)?;
                let notes = notes::list_notes(conn, &lookup)?;
                Ok((meeting, categories, notes, read_setting_values(conn)?))
            })
            .await?;
        let transcript = meeting
            .transcript
            .as_ref()
            .map(|t| t.text.clone())
            .filter(|text| !text.is_empty())
            .ok_or_else(|| roci_ai::Error::InvalidInput("This meeting has no transcript to summarize.".into()))?;
        self.inner.models_dev.ensure_loaded().await;
        let resolved = require_summary_model(store, &self.inner.models).await?;
        let runtimes = self.build_runtimes(&resolved).await?;
        let model = create_model(&resolved, &ModelOptions::default(), &runtimes)?;
        notes.sort_by_key(|note| note.created_at);
        let input = AnalysisInput {
            transcript,
            categories: categories.into_iter().map(|c| c.name).collect(),
            meeting_context: read_meeting_context(&meeting),
            user_notes: notes
                .into_iter()
                .map(|note| UserNote {
                    text: note.text,
                    created_at: note.created_at,
                })
                .collect(),
            personalization: read_personalization(&settings, None),
            context_tokens: find_context_tokens(
                &resolved,
                &self.inner.models_dev.get_catalog(),
                self.inner.apple_on_device.as_deref(),
                None,
            ),
        };
        let log = UsageLog {
            store: store.clone(),
            models_dev: self.inner.models_dev.clone(),
            category: SUMMARY_USAGE.into(),
            session_id: Some(id.0.clone()),
        };
        let analysis = analyze_meeting(&resolved, &model, &input, Some(&log)).await?;
        let summary = &analysis.summary;
        // The stored summary keeps the old app's camelCase sections (docs/adr/0015); the overview has its own column.
        let mut data = json!({
            "keyDiscussionPoints": summary.key_discussion_points,
            "decisionsMade": summary.decisions_made,
            "actionItems": summary.action_items,
            "nextSteps": summary.next_steps,
        });
        if let Some(enhanced) = &summary.enhanced_notes {
            data["enhancedNotes"] = json!(enhanced);
        }
        let input = SummarySaveInput {
            meeting_id: id.clone(),
            title: analysis.title.clone(),
            overview: summary.overview.clone(),
            data: data.to_string(),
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

/// The calendar event the meeting was recorded for, for action-item owners: only with a scheduled start and
/// participants, as the old pipeline gave it.
fn read_meeting_context(meeting: &MeetingDetail) -> Option<MeetingContext> {
    let meta: Value = serde_json::from_str(meeting.calendar_meta.as_deref()?).ok()?;
    let scheduled_start = meta["scheduledStart"].as_str().filter(|s| !s.is_empty())?;
    let participants: Vec<Participant> = meta["participants"]
        .as_array()?
        .iter()
        .map(|p| Participant {
            name: p["name"].as_str().map(str::to_string),
            email: p["email"].as_str().map(str::to_string),
        })
        .collect();
    if participants.is_empty() {
        return None;
    }
    let title = meta["scheduledTitle"]
        .as_str()
        .filter(|t| !t.is_empty())
        .unwrap_or(&meeting.title);
    Some(MeetingContext {
        title: title.to_string(),
        participants,
        scheduled_start: Some(scheduled_start.to_string()),
    })
}
