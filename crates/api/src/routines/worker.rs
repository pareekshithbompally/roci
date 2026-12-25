//! The routines' one worker: queues what is due, carries out one run at a time, and sleeps until the next deadline.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, Weak};
use std::time::Duration;

use jiff::tz::TimeZone;
use parking_lot::Mutex;
use roci_ai::prompts::attached::ReferenceKind;
use roci_ai::prompts::format_moment;
use roci_ai::prompts::routines::make_run_task;
use roci_core::events::Event;
use roci_core::integrations::calendar::read_local_days;
use roci_core::meetings::MeetingId;
use roci_core::meetings::records::get_meeting;
use roci_core::meetings::reminder_schedule::CalendarMeeting;
use roci_core::models::registry::keys::parse_model_key;
use roci_core::models::reservation::{follow_reservation, is_reserved};
use roci_core::routines::runs::{self, Occasion, Run, RunEnd};
use roci_core::routines::triggers::Trigger;
use roci_core::routines::{self, Routine, RoutineId, RunId};
use roci_core::skills::get_skill;
use roci_core::transcription::pipeline::CancelToken;
use tokio::sync::Notify;
use tokio::sync::broadcast::error::RecvError;

use crate::chat::{ChatEvent, ChatInput, ChatStream, RunReply};
use crate::events::ApiEvent;
use crate::notices::make_run_notice;
use crate::references::SentReference;
use crate::{ApiError, ApiResult, Backend, Inner};

/// How old a meeting may be for its first summary to start a routine: importing old ones starts none.
const SUMMARY_AGE_MS: i64 = 24 * 60 * 60 * 1_000;
/// How long a run waits for a connected app that is still connecting.
const CONNECT_WAIT: Duration = Duration::from_secs(30);

/// The run at work.
struct Working {
    run: RunId,
    routine: RoutineId,
    stop: CancelToken,
}

/// What the worker is told, and the run it is on.
#[derive(Default)]
pub(crate) struct RoutineWorker {
    /// Holds a permit when woken mid-run, so no change is missed.
    pub(crate) wake: Arc<Notify>,
    /// Told when a run ends.
    ended: Notify,
    working: Mutex<Option<Working>>,
    is_recording: AtomicBool,
    /// The app is quitting: the run at work stays `running`, and goes on at the next launch.
    is_closing: AtomicBool,
}

impl RoutineWorker {
    pub(crate) fn wake(&self) {
        self.wake.notify_one();
    }

    pub(crate) fn close(&self) {
        self.is_closing.store(true, Ordering::Relaxed);
        if let Some(working) = &*self.working.lock() {
            working.stop.cancel();
        }
        self.wake();
    }

    fn is_closing(&self) -> bool {
        self.is_closing.load(Ordering::Relaxed)
    }

    /// Stops the run when it is the one at work. Whether it was.
    pub(crate) fn stop_run(&self, id: &RunId) -> bool {
        let working = self.working.lock();
        let found = working.as_ref().filter(|working| working.run == *id);
        if let Some(working) = found {
            working.stop.cancel();
        }
        found.is_some()
    }

    /// Stops the routine's run at work, and waits for it to end.
    pub(crate) async fn stop_routine(&self, id: &RoutineId) {
        loop {
            let ended = self.ended.notified();
            tokio::pin!(ended);
            // Listening before the check, so an end between the two isn't missed.
            ended.as_mut().enable();
            match &*self.working.lock() {
                Some(working) if working.routine == *id => working.stop.cancel(),
                _ => return,
            }
            ended.await;
        }
    }

    fn set_recording(&self, recording: bool) {
        self.is_recording.store(recording, Ordering::Relaxed);
        if !recording {
            self.wake();
        }
    }
}

/// Puts back what the last launch left at work, then follows what starts routines.
pub(crate) async fn start_routines(backend: &Backend) -> ApiResult<()> {
    backend
        .store()
        .write_blocking(|conn| runs::recover_runs(conn, roci_core::now_ms()))
        .await?;
    follow_changes(backend);
    tokio::spawn(run_worker(Arc::downgrade(&backend.inner)));
    Ok(())
}

async fn run_worker(weak: Weak<Inner>) {
    loop {
        let Some(backend) = Backend::upgrade(&weak) else { return };
        let worker = &backend.inner.routines;
        if worker.is_closing() {
            return;
        }
        let next = match backend.queue_due_runs().await {
            Ok(next) => next,
            Err(error) => {
                tracing::error!("routines: what is due wasn't read: {}", error.message);
                None
            }
        };
        if !worker.is_recording.load(Ordering::Relaxed) && !is_reserved() {
            match backend.claim_run().await {
                Ok(Some(run)) => {
                    backend.carry_out_run(run).await;
                    continue;
                }
                Ok(None) => {}
                Err(error) => tracing::error!("routines: the queue wasn't read: {}", error.message),
            }
        }
        let wake = worker.wake.clone();
        // Not holding the backend while asleep, so the worker ends with it.
        drop(backend);
        match next.map(|at| u64::try_from(at - roci_core::now_ms()).unwrap_or(0)) {
            Some(ms) => {
                let _ = tokio::time::timeout(Duration::from_millis(ms), wake.notified()).await;
            }
            None => wake.notified().await,
        }
    }
}

/// Recording and voice conversations starting and stopping, first summaries, and the calendar, clock or wake changes the Mac app reports.
fn follow_changes(backend: &Backend) {
    let mut core = backend.store().events().subscribe_events();
    let mut own = backend.inner.own_events.subscribe_events();
    let mut reservation = follow_reservation();
    let weak = Arc::downgrade(&backend.inner);
    tokio::spawn(async move {
        loop {
            let event = tokio::select! {
                Ok(()) = reservation.changed() => {
                    let Some(backend) = Backend::upgrade(&weak) else { return };
                    backend.inner.routines.wake();
                    continue;
                }
                event = core.recv() => event.map(|event| ApiEvent::Core { event }),
                event = own.recv() => event,
            };
            let Some(backend) = Backend::upgrade(&weak) else { return };
            let worker = &backend.inner.routines;
            match event {
                Ok(ApiEvent::Core {
                    event: Event::RecordingStarted { .. },
                }) => worker.set_recording(true),
                Ok(ApiEvent::Core {
                    event: Event::RecordingStopped { .. },
                }) => worker.set_recording(false),
                Ok(ApiEvent::Core {
                    event: Event::SummaryReady { meeting_id },
                }) => {
                    if let Err(error) = backend.queue_summary_runs(meeting_id).await {
                        tracing::error!("routines: a summary's runs weren't queued: {}", error.message);
                    }
                }
                Ok(ApiEvent::CalendarChanged) | Err(RecvError::Lagged(_)) => worker.wake(),
                Ok(_) => {}
                Err(RecvError::Closed) => return,
            }
        }
    });
}

impl Backend {
    /// Queues every run due now and gives the next deadline; while paused, what comes due is let go.
    async fn queue_due_runs(&self) -> ApiResult<Option<i64>> {
        if self.get_routine_settings().await?.paused {
            self.store()
                .write_blocking(|conn| routines::skip_due_schedules(conn))
                .await?;
            return Ok(None);
        }
        let now = roci_core::now_ms();
        let (queued, next, routines) = self
            .store()
            .write_blocking(move |conn| {
                let queued = routines::queue_due_schedules(conn, now, &TimeZone::system())?;
                Ok((queued, routines::find_next_due(conn)?, routines::list_routines(conn)?))
            })
            .await?;
        if queued {
            self.store().events().send_event(Event::RoutinesChanged);
        }
        let lead = self.queue_meeting_runs(&routines, now).await?;
        Ok([next, lead].into_iter().flatten().min())
    }

    /// Queues the routines whose time before a coming meeting has come; gives the next such time.
    async fn queue_meeting_runs(&self, routines: &[Routine], now: i64) -> ApiResult<Option<i64>> {
        let mut next: Option<i64> = None;
        for (routine, meeting, at) in self.list_meeting_leads(routines, now) {
            if at <= now {
                self.queue_run(routine.id.clone(), Occasion::Event(meeting.occurrence()))
                    .await?;
            } else {
                next = Some(next.map_or(at, |soonest| soonest.min(at)));
            }
        }
        Ok(next)
    }

    /// Each routine that is on and starts before a meeting, with every coming meeting and when it is due for it.
    pub(super) fn list_meeting_leads<'a>(
        &self,
        routines: &'a [Routine],
        now: i64,
    ) -> Vec<(&'a Routine, CalendarMeeting, i64)> {
        let mut leads = Vec::new();
        for meeting in self.list_coming_meetings(now) {
            for routine in routines.iter().filter(|routine| routine.enabled) {
                if let Some(at) = routine.trigger.as_ref().and_then(|t| t.find_lead(meeting.start_at)) {
                    leads.push((routine, meeting.clone(), at));
                }
            }
        }
        leads
    }

    fn list_coming_meetings(&self, now: i64) -> Vec<CalendarMeeting> {
        let reminders = self.inner.meeting_reminders.as_ref();
        reminders
            .map(|reminders| reminders.list_coming_meetings(now))
            .unwrap_or_default()
    }

    /// Queues the routines that follow a meeting, for its first summary.
    async fn queue_summary_runs(&self, meeting_id: String) -> ApiResult<()> {
        if self.get_routine_settings().await?.paused {
            return Ok(());
        }
        let id = MeetingId(meeting_id);
        let target = id.clone();
        let (meeting, routines) = self
            .store()
            .read_blocking(move |conn| Ok((get_meeting(conn, &target)?, routines::list_routines(conn)?)))
            .await?;
        if roci_core::now_ms() - meeting.created_at > SUMMARY_AGE_MS {
            return Ok(());
        }
        let follows = |routine: &Routine| routine.enabled && routine.trigger == Some(Trigger::SummaryReady);
        for routine in routines.into_iter().filter(follows) {
            self.queue_run(routine.id, Occasion::Meeting(id.clone())).await?;
        }
        Ok(())
    }

    async fn claim_run(&self) -> ApiResult<Option<Run>> {
        Ok(self
            .store()
            .write_blocking(|conn| runs::claim_run(conn, roci_core::now_ms()))
            .await?)
    }

    /// Carries out one run to its end, records it and tells the user, as its routine says to.
    async fn carry_out_run(&self, run: Run) {
        let worker = &self.inner.routines;
        let stop = CancelToken::new();
        *worker.working.lock() = Some(Working {
            run: run.id.clone(),
            routine: run.routine_id.clone(),
            stop: stop.clone(),
        });
        self.announce_run(&run.id).await;
        let end = self.answer_run(&run, &stop).await.unwrap_or_else(|error| {
            tracing::error!("routines: a run failed: {}", error.message);
            RunEnd::Failed(error.code)
        });
        if !worker.is_closing() {
            if let Err(error) = self.finish_run(&run.id, end).await {
                tracing::error!("routines: a run's end wasn't saved: {}", error.message);
            }
            self.tell_run_end(&run.id).await;
        }
        *worker.working.lock() = None;
        worker.ended.notify_waiters();
    }

    /// Posts the run's notice; a run or routine deleted meanwhile has none.
    async fn tell_run_end(&self, id: &RunId) {
        let id = id.clone();
        let read = self
            .store()
            .read_blocking(move |conn| {
                let run = runs::get_run(conn, &id)?;
                let notify = routines::get_routine(conn, &run.routine_id)?.notify;
                Ok((run, notify))
            })
            .await;
        if let Ok((run, notify)) = read
            && let Some(notice) = make_run_notice(&run, notify)
        {
            self.inner.notifications.post_notice(&notice);
        }
    }

    /// Asks the model for the run's result, in the run's chat.
    async fn answer_run(&self, run: &Run, stop: &CancelToken) -> ApiResult<RunEnd> {
        let asked = run.clone();
        let (routine, skill, last) = self
            .store()
            .read_blocking(move |conn| {
                let routine = routines::get_routine(conn, &asked.routine_id)?;
                let skill = routine.skill.as_ref().map(|skill| get_skill(conn, &skill.id));
                let skill = skill.transpose()?;
                // A help, not a need: the run goes on without it.
                let last = runs::find_last_result(conn, &asked).unwrap_or_else(|error| {
                    tracing::warn!("routines: the last result wasn't read: {error}");
                    None
                });
                Ok((routine, skill, last))
            })
            .await?;
        let missing = tokio::select! {
            missing = self.wait_for_needs(&routine) => missing?,
            () = stop.cancelled() => return Ok(RunEnd::Stopped),
        };
        let started_by = match self.describe_occasion(run).await? {
            Started::Told(text) => text,
            Started::TooLate => return Ok(RunEnd::Failed("too_late".into())),
        };
        let limits = self.get_routine_settings().await?;
        let headline = Arc::new(OnceLock::new());
        let reply = RunReply {
            id: run.id.clone(),
            name: routine.name.clone(),
            model: routine.model.as_deref().and_then(parse_model_key),
            tools: routine.tools.clone().unwrap_or_default(),
            max_tool_calls: usize::try_from(limits.max_tool_calls).unwrap_or(usize::MAX),
            refusal: missing.map(|words| ApiError::new("missing", words)),
            is_over_cost: self.read_cost_today().await? >= f64::from(limits.daily_cost),
            headline: headline.clone(),
        };
        let input = ChatInput {
            session_id: run.chat_id.as_ref().map(ToString::to_string),
            text: make_run_task(
                skill.as_ref().map(|skill| skill.body.as_str()),
                routine.request.as_deref(),
                last.as_ref(),
                started_by.as_deref(),
                &TimeZone::system(),
            ),
            meeting_id: run.meeting_id.as_ref().map(ToString::to_string),
            references: run
                .meeting_id
                .iter()
                .map(|id| SentReference::beside_text(ReferenceKind::Meeting, id.as_str()))
                .collect(),
            ..ChatInput::default()
        };
        let stream = self.stream_run(input, reply).await?;
        let limit = Duration::from_secs(u64::from(limits.max_minutes) * 60);
        let ended = self.follow_run(run, stream, stop, limit).await;
        Ok(match ended {
            RunEnd::Done(_) => RunEnd::Done(headline.get().cloned()),
            other => other,
        })
    }

    /// Reads a run's stream to its end; its time running out or the user's Stop ends it early.
    async fn follow_run(&self, run: &Run, mut stream: ChatStream, stop: &CancelToken, limit: Duration) -> RunEnd {
        let deadline = tokio::time::sleep(limit);
        tokio::pin!(deadline);
        let (mut is_late, mut is_stopped) = (false, false);
        loop {
            let event = tokio::select! {
                event = stream.next_event() => event,
                () = &mut deadline, if !is_late => {
                    is_late = true;
                    stream.cancel();
                    continue;
                }
                () = stop.cancelled(), if !is_stopped => {
                    is_stopped = true;
                    stream.cancel();
                    continue;
                }
            };
            match event {
                // Its result, open now, reads its steps again.
                Some(ChatEvent::ToolCall { .. }) => self.send_run_changed(run),
                Some(ChatEvent::Finished { .. }) => return RunEnd::Done(None),
                Some(ChatEvent::Stopped { .. }) if is_late && !is_stopped => {
                    return RunEnd::Failed("time_limit".into());
                }
                Some(ChatEvent::Stopped { .. }) => return RunEnd::Stopped,
                Some(ChatEvent::Failed { error, .. }) => return RunEnd::Failed(error.code),
                Some(_) => {}
                None => return RunEnd::Failed("internal".into()),
            }
        }
    }

    /// What the routine still lacks once its connected apps had time to connect; None when it can run.
    async fn wait_for_needs(&self, routine: &Routine) -> ApiResult<Option<String>> {
        let mut events = self.store().events().subscribe_events();
        let give_up = tokio::time::sleep(CONNECT_WAIT);
        tokio::pin!(give_up);
        let mut has_waited = false;
        loop {
            let tools = self.list_routine_tools().await?;
            if let Some(missing) = tools.list_missing(routine).first() {
                return Ok(Some(missing.describe()));
            }
            if !tools.is_waiting_for(routine) {
                return Ok(None);
            }
            if has_waited {
                return Ok(Some("A connected app it uses didn't connect.".into()));
            }
            loop {
                tokio::select! {
                    event = events.recv() => match event {
                        Ok(Event::McpServerUpdated { .. }) | Err(RecvError::Lagged(_)) => break,
                        Ok(_) => {}
                        Err(RecvError::Closed) => return Ok(None),
                    },
                    () = &mut give_up => {
                        has_waited = true;
                        break;
                    }
                }
            }
        }
    }

    /// What set the run off, in words for the model.
    async fn describe_occasion(&self, run: &Run) -> ApiResult<Started> {
        let zone = TimeZone::system();
        Ok(match Occasion::from_key(&run.occasion) {
            Some(Occasion::Event(occurrence)) => {
                let coming = self.list_coming_meetings(roci_core::now_ms());
                let Some(meeting) = coming.into_iter().find(|meeting| meeting.occurrence() == occurrence) else {
                    return Ok(Started::TooLate);
                };
                Started::Told(Some(format!(
                    "A calendar meeting that starts {}: \"{}\", with {}.",
                    format_moment(meeting.start_at, &zone),
                    meeting.display_title(),
                    if meeting.attendees.is_empty() {
                        "nobody else listed".to_owned()
                    } else {
                        meeting.attendees.join(", ")
                    }
                )))
            }
            Some(Occasion::Meeting(_)) => Started::Told(run.meeting_title.as_ref().map(|title| {
                format!("The summary of the meeting \"{title}\" is ready; it is attached. Work on that meeting.")
            })),
            _ => Started::Told(None),
        })
    }

    async fn read_cost_today(&self) -> ApiResult<f64> {
        let today = read_local_days(1)?.today;
        Ok(self
            .store()
            .read_blocking(move |conn| runs::sum_run_cost(conn, today))
            .await?)
    }
}

/// What set a run off.
enum Started {
    /// In words; None when there is nothing to add to the task.
    Told(Option<String>),
    /// The meeting it prepares for has started or was cancelled.
    TooLate,
}

#[cfg(test)]
mod tests {
    use super::*;
    use roci_core::routines::runs::RunStatus;

    /// Waits until `holds`, or fails.
    async fn wait_until(holds: impl AsyncFn() -> bool) {
        let waiting = async {
            while !holds().await {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(20), waiting).await.unwrap();
    }

    // T1: a routine starts a model while a meeting is being recorded, or never starts once it ends.
    #[tokio::test]
    async fn a_run_waits_for_the_recording_to_end() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        let worker = &backend.inner.routines;
        let events = backend.store().events();
        events.send_event(Event::RecordingStarted { meeting_id: "m".into() });
        wait_until(async || worker.is_recording.load(Ordering::Relaxed)).await;

        let routines = backend.store().read_blocking(routines::list_routines).await.unwrap();
        let occasion = Occasion::Manual("test".into());
        let run = backend
            .queue_run(routines[0].id.clone(), occasion)
            .await
            .unwrap()
            .unwrap();
        let read = async || backend.get_run(run.to_string()).await.unwrap().status;
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(read().await, RunStatus::Queued);

        events.send_event(Event::RecordingStopped { meeting_id: "m".into() });
        wait_until(async || !read().await.is_live()).await;
    }
}
