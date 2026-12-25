//! Routines: list, save, run and delete them, with each one's status worked out here.

pub(crate) mod needs;
pub(crate) mod worker;

use futures::future::BoxFuture;
use roci_core::events::Event;
use roci_core::models::registry::spine::ModelJob;
use roci_core::routines::runs::{self, Occasion, Run, RunEnd, RunStatus, RunsSummary};
use roci_core::routines::{self, Routine, RoutineContents, RoutineDraft, RoutineId, RunId, write_routines};
use roci_core::sessions::items::ItemCursor;
use roci_core::settings::read_settings;
use roci_core::settings::routines::{RoutineSettings, RoutineSettingsChange, read_routine_settings};

use crate::{ApiError, ApiResult, Backend};
use needs::Missing;
use roci_ai::tools::routine::{
    Checked, ROUTINE_TOOL, RoutineAccess, RoutineAction, RoutineChange, RoutineModelChoice, commit_routine_change,
};

/// A routine's one state: the first of these that is true.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoutineStatus {
    /// A run is working or queued.
    Running,
    /// On, and something it needs is missing.
    CantRun,
    /// Something in any of its results waits for the user, even while it is off.
    NeedsApproval,
    /// On, and its last run failed.
    Failed,
    /// On, while all routines are paused.
    Paused,
    On,
    Off,
}

/// Where a routine sits in the list, in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoutineSection {
    /// Can't run, needs approval or failed.
    NeedsYou,
    On,
    Off,
}

/// The list's Show filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RoutinesShow {
    #[default]
    All,
    NeedsYou,
    On,
    Off,
}

/// A routine as its row and page show it.
#[derive(Debug, Clone, PartialEq)]
pub struct RoutineRow {
    pub routine: Routine,
    pub status: RoutineStatus,
    pub section: RoutineSection,
    pub missing: Vec<Missing>,
    pub last_run: Option<Run>,
}

/// A page of routines, and the id the next page starts after.
#[derive(Debug, Clone, PartialEq)]
pub struct RoutinePage {
    pub rows: Vec<RoutineRow>,
    pub next: Option<String>,
}

/// The routine that runs next by itself, and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NextRoutineRun {
    pub name: String,
    pub at: i64,
}

/// A page of a routine's runs, and where the next resumes.
#[derive(Debug, Clone)]
pub struct RunPage {
    pub runs: Vec<Run>,
    pub next: Option<ItemCursor>,
    pub total: u32,
}

fn find_status(routine: &Routine, missing: &[Missing], runs: &RunsSummary, is_paused: bool) -> RoutineStatus {
    let has_failed = runs.last.as_ref().is_some_and(|run| run.status == RunStatus::Failed);
    let is_on = routine.enabled;
    let states = [
        (runs.is_live, RoutineStatus::Running),
        (is_on && !missing.is_empty(), RoutineStatus::CantRun),
        (runs.waiting > 0, RoutineStatus::NeedsApproval),
        (is_on && has_failed, RoutineStatus::Failed),
        (is_on && is_paused, RoutineStatus::Paused),
        (is_on, RoutineStatus::On),
    ];
    let found = states.into_iter().find(|(holds, _)| *holds);
    found.map_or(RoutineStatus::Off, |(_, status)| status)
}

fn find_section(status: RoutineStatus, is_on: bool) -> RoutineSection {
    match status {
        RoutineStatus::CantRun | RoutineStatus::NeedsApproval | RoutineStatus::Failed => RoutineSection::NeedsYou,
        _ if is_on => RoutineSection::On,
        _ => RoutineSection::Off,
    }
}

fn is_shown(row: &RoutineRow, show: RoutinesShow) -> bool {
    match show {
        RoutinesShow::All => true,
        RoutinesShow::NeedsYou => row.section == RoutineSection::NeedsYou,
        RoutinesShow::On => row.routine.enabled,
        RoutinesShow::Off => !row.routine.enabled,
    }
}

/// Whether every word of `query` is in the routine's name, skill or request.
fn matches_words(routine: &Routine, query: &str) -> bool {
    let request = routine.request.as_deref().unwrap_or_default();
    let skill = routine.skill.as_ref().map_or("", |skill| &skill.name);
    let text = format!("{}\n{skill}\n{request}", routine.name).to_lowercase();
    query.to_lowercase().split_whitespace().all(|word| text.contains(word))
}

fn take_page(rows: Vec<RoutineRow>, after: Option<&str>, limit: u32) -> RoutinePage {
    let is_cursor = |row: &RoutineRow| after == Some(row.routine.id.as_str());
    // A cursor whose routine was deleted starts the list again rather than ending it.
    let start = rows.iter().position(is_cursor).map_or(0, |at| at + 1);
    let mut rows: Vec<RoutineRow> = rows.into_iter().skip(start).collect();
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    let has_more = rows.len() > limit;
    rows.truncate(limit);
    RoutinePage {
        next: rows.last().filter(|_| has_more).map(|row| row.routine.id.to_string()),
        rows,
    }
}

impl Backend {
    /// The routines `show` picks by section, in each the one that ran last first, `limit` at a time after the id `after`.
    pub async fn list_routines(&self, show: RoutinesShow, after: Option<String>, limit: u32) -> ApiResult<RoutinePage> {
        self.search_routines(String::new(), show, after, limit).await
    }

    /// `list_routines`, only those that hold every word of `query`.
    pub async fn search_routines(
        &self,
        query: String,
        show: RoutinesShow,
        after: Option<String>,
        limit: u32,
    ) -> ApiResult<RoutinePage> {
        let mut rows = self.read_routine_rows().await?;
        rows.retain(|row| is_shown(row, show) && matches_words(&row.routine, &query));
        rows.sort_by_key(|row| row.section);
        Ok(take_page(rows, after.as_deref(), limit))
    }

    pub async fn count_routines(&self, show: RoutinesShow) -> ApiResult<u32> {
        let rows = self.read_routine_rows().await?;
        let count = rows.iter().filter(|row| is_shown(row, show)).count();
        Ok(u32::try_from(count).unwrap_or(u32::MAX))
    }

    /// The next routine due, by its schedule or before a coming meeting; None while all are paused.
    pub async fn get_next_routine_run(&self) -> ApiResult<Option<NextRoutineRun>> {
        if self.get_routine_settings().await?.paused {
            return Ok(None);
        }
        let now = roci_core::now_ms();
        let routines = self.store().read_blocking(routines::list_routines).await?;
        let schedules = routines
            .iter()
            .filter(|routine| routine.enabled)
            .filter_map(|routine| Some((routine, routine.next_run_at?)));
        let leads = self.list_meeting_leads(&routines, now);
        let next = schedules
            .chain(leads.iter().map(|(routine, _, at)| (*routine, *at)))
            .filter(|(_, at)| *at > now)
            .min_by_key(|(_, at)| *at);
        Ok(next.map(|(routine, at)| NextRoutineRun {
            name: routine.name.clone(),
            at,
        }))
    }

    pub async fn get_routine(&self, id: String) -> ApiResult<RoutineRow> {
        let rows = self.read_routine_rows().await?;
        rows.into_iter()
            .find(|row| row.routine.id.as_str() == id)
            .ok_or_else(|| ApiError::new("not_found", "That routine was deleted"))
    }

    /// Every routine with its status.
    async fn read_routine_rows(&self) -> ApiResult<Vec<RoutineRow>> {
        let tools = self.list_routine_tools().await?;
        let is_paused = self.get_routine_settings().await?.paused;
        let (routines, mut summaries) = self
            .store()
            .read_blocking(|conn| Ok((routines::list_routines(conn)?, runs::summarize_runs(conn)?)))
            .await?;
        let rows = routines.into_iter().map(|routine| {
            let missing = tools.list_missing(&routine);
            let summary = summaries.remove(&routine.id).unwrap_or_default();
            let status = find_status(&routine, &missing, &summary, is_paused);
            RoutineRow {
                status,
                section: find_section(status, routine.enabled),
                missing,
                last_run: summary.last,
                routine,
            }
        });
        Ok(rows.collect())
    }

    /// Saves a new routine or a routine's changes; returns its id.
    pub async fn save_routine(&self, draft: RoutineDraft) -> ApiResult<String> {
        let saved = write_routines(self.store(), move |conn| {
            routines::save_routine(conn, draft, roci_core::now_ms())
        });
        let id = saved.await?;
        self.inner.routines.wake();
        Ok(id.to_string())
    }

    /// Saves a change drafted in chat, once what it uses is there; returns the routine's id.
    pub(crate) async fn commit_routine(&self, change: &RoutineChange) -> ApiResult<RoutineId> {
        if change.action == RoutineAction::Delete {
            if let Some(id) = &change.routine.id {
                self.inner.routines.stop_routine(id).await;
            }
        } else {
            let tools = self.list_routine_tools().await?;
            let missing = tools.list_missing_tools(change.routine.tools.keys().map(String::as_str));
            if let Some(missing) = missing.first() {
                return Err(ApiError::new("missing", missing.describe()));
            }
        }
        let saved = commit_routine_change(self.store(), change).await?;
        self.inner.routines.wake();
        saved.map_err(|problem| ApiError::new("invalid_input", problem))
    }

    /// Try It on a drafted routine's card: saves it turned off and runs it once; the card stays, to turn it on.
    pub async fn try_routine(&self, message_id: String, call_id: String) -> ApiResult<String> {
        let mut change = self.read_proposed_routine(&message_id, &call_id).await?;
        if change.action != RoutineAction::Create {
            return Err(ApiError::new("invalid_input", "only a new routine is tried"));
        }
        let id = match change.routine.id.clone() {
            Some(id) => id,
            None => {
                change.routine.enabled = false;
                let id = self.commit_routine(&change).await?;
                self.keep_tried_routine(&message_id, &call_id, &id).await?;
                id
            }
        };
        self.run_routine(id.to_string()).await
    }

    pub async fn set_routine_enabled(&self, id: String, enabled: bool) -> ApiResult<()> {
        let id = RoutineId(id);
        write_routines(self.store(), move |conn| {
            routines::set_routine_enabled(conn, &id, enabled, roci_core::now_ms())
        })
        .await?;
        self.inner.routines.wake();
        Ok(())
    }

    /// What goes with a routine, for its confirmation.
    pub async fn count_routine_contents(&self, id: String) -> ApiResult<RoutineContents> {
        let id = RoutineId(id);
        Ok(self
            .store()
            .read_blocking(move |conn| routines::count_routine_contents(conn, &id))
            .await?)
    }

    /// Deletes a routine with its runs and results; its run at work stops first.
    pub async fn delete_routine(&self, id: String) -> ApiResult<()> {
        let id = RoutineId(id);
        self.inner.routines.stop_routine(&id).await;
        Ok(routines::delete_routine(self.store(), id).await?)
    }

    /// Runs a routine now, even one that is off; returns its run, or the one it already has working or queued.
    pub async fn run_routine(&self, id: String) -> ApiResult<String> {
        let row = self.get_routine(id).await?;
        if row.status == RoutineStatus::Running
            && let Some(run) = &row.last_run
        {
            return Ok(run.id.to_string());
        }
        if let Some(missing) = row.missing.first() {
            return Err(ApiError::new("missing", missing.describe()));
        }
        let run = self
            .queue_run(row.routine.id, Occasion::Manual(roci_core::new_id()))
            .await?;
        run.map(|id| id.to_string())
            .ok_or_else(|| ApiError::new("conflict", "This routine is already running"))
    }

    /// Queues a run and wakes the worker; None when the routine already ran for that occasion.
    pub(crate) async fn queue_run(&self, routine: RoutineId, occasion: Occasion) -> ApiResult<Option<RunId>> {
        let queued = self
            .store()
            .write_blocking(move |conn| runs::queue_run(conn, &routine, &occasion, roci_core::now_ms()))
            .await?;
        if let Some(id) = &queued {
            self.announce_run(id).await;
            self.inner.routines.wake();
        }
        Ok(queued)
    }

    /// One page of a routine's runs, newest first.
    pub async fn list_runs(&self, routine: String, cursor: Option<ItemCursor>, limit: u32) -> ApiResult<RunPage> {
        let id = RoutineId(routine);
        let (runs, total) = self
            .store()
            .read_blocking(move |conn| {
                let page = runs::list_runs(conn, &id, cursor.as_ref(), limit)?;
                Ok((page, runs::count_runs(conn, &id)?))
            })
            .await?;
        let is_full = runs.len() >= usize::try_from(limit).unwrap_or(usize::MAX);
        let next = runs.last().filter(|_| is_full).map(|run| ItemCursor {
            at: run.created_at,
            id: run.id.to_string(),
        });
        Ok(RunPage { runs, next, total })
    }

    pub async fn get_run(&self, id: String) -> ApiResult<Run> {
        let id = RunId(id);
        Ok(self.store().read_blocking(move |conn| runs::get_run(conn, &id)).await?)
    }

    /// Stops a run that works or waits.
    pub async fn stop_run(&self, id: String) -> ApiResult<()> {
        let id = RunId(id);
        if !self.inner.routines.stop_run(&id) {
            self.finish_run(&id, RunEnd::Stopped).await?;
        }
        Ok(())
    }

    /// Runs a failed or stopped run again, in the chat it has.
    pub async fn retry_run(&self, id: String) -> ApiResult<()> {
        let id = RunId(id);
        let target = id.clone();
        self.store()
            .write_blocking(move |conn| runs::requeue_run(conn, &target))
            .await?;
        self.announce_run(&id).await;
        self.inner.routines.wake();
        Ok(())
    }

    /// The user opened a run's result.
    pub async fn mark_run_seen(&self, id: String) -> ApiResult<()> {
        let id = RunId(id);
        let target = id.clone();
        let changed = self
            .store()
            .write_blocking(move |conn| runs::mark_run_seen(conn, &target, roci_core::now_ms()))
            .await?;
        if changed {
            self.announce_run(&id).await;
        }
        Ok(())
    }

    pub async fn get_routine_settings(&self) -> ApiResult<RoutineSettings> {
        Ok(read_routine_settings(&read_settings(self.store()).await?))
    }

    /// Changes a limit, or pauses every routine: what comes due meanwhile is let go.
    pub async fn update_routine_settings(&self, change: RoutineSettingsChange) -> ApiResult<()> {
        roci_core::settings::update_routine_settings(self.store(), change).await?;
        if matches!(change, RoutineSettingsChange::SetPaused(_)) {
            write_routines(self.store(), |conn| routines::skip_due_schedules(conn)).await?;
            self.inner.routines.wake();
        }
        Ok(())
    }

    pub(crate) async fn finish_run(&self, id: &RunId, end: RunEnd) -> ApiResult<()> {
        let target = id.clone();
        self.store()
            .write_blocking(move |conn| runs::finish_run(conn, &target, &end, roci_core::now_ms()))
            .await?;
        self.announce_run(id).await;
        Ok(())
    }

    /// Tells the screens a run changed; one deleted meanwhile needs no telling.
    pub(crate) async fn announce_run(&self, id: &RunId) {
        if let Ok(run) = self.get_run(id.to_string()).await {
            self.send_run_changed(&run);
        }
    }

    fn send_run_changed(&self, run: &Run) {
        self.store().events().send_event(Event::RunChanged {
            run_id: run.id.to_string(),
            routine_id: run.routine_id.to_string(),
        });
    }

    /// A proposal in message `id` was answered: when it is in a run's result, less waits there now.
    pub(crate) async fn announce_message_run(&self, id: &str) {
        let id = id.to_owned();
        match self
            .store()
            .read_blocking(move |conn| runs::find_message_run(conn, &id))
            .await
        {
            Ok(Some(run)) => self.send_run_changed(&run),
            Ok(None) => {}
            Err(error) => tracing::warn!("routines: a message's run not read: {error}"),
        }
    }
}

/// What `roci_routine` asks of the backend.
pub(crate) struct RoutineBridge(pub(crate) Backend);

impl RoutineAccess for RoutineBridge {
    fn list_models(&self) -> BoxFuture<'_, roci_ai::Result<Vec<RoutineModelChoice>>> {
        Box::pin(async move {
            let offered = self.0.list_model_choices(ModelJob::Chat).await;
            let offered = offered.map_err(|error| roci_ai::Error::Tool {
                tool: ROUTINE_TOOL.into(),
                message: error.message,
            })?;
            let ready = offered.groups.into_iter().flat_map(|group| group.choices);
            Ok(ready
                .map(|choice| RoutineModelChoice {
                    key: choice.value,
                    label: choice.label,
                })
                .collect())
        })
    }

    fn run_routine<'a>(&'a self, id: &'a RoutineId) -> BoxFuture<'a, roci_ai::Result<Checked<()>>> {
        Box::pin(async move {
            let run = self.0.run_routine(id.to_string()).await;
            Ok(run.map(|_| ()).map_err(|error| error.message))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // R2: a routine that needs the user is filed under On or Off, where it is missed.
    #[test]
    fn what_needs_the_user_comes_before_on_and_off() {
        use RoutineStatus::*;
        for status in [CantRun, NeedsApproval, Failed] {
            assert_eq!(find_section(status, true), RoutineSection::NeedsYou);
            assert_eq!(find_section(status, false), RoutineSection::NeedsYou);
        }
        for (status, is_on, section) in [
            (Running, true, RoutineSection::On),
            (Running, false, RoutineSection::Off),
            (Paused, true, RoutineSection::On),
            (On, true, RoutineSection::On),
            (Off, false, RoutineSection::Off),
        ] {
            assert_eq!(find_section(status, is_on), section);
        }
    }

    // R1: a routine is skipped or shown twice, or a section comes back, as the list is read a page at a time.
    #[tokio::test]
    async fn pages_keep_the_sections_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let backend = crate::testing::start_test_backend(dir.path()).await;
        let all = backend
            .list_routines(RoutinesShow::All, None, u32::MAX)
            .await
            .unwrap()
            .rows;
        assert!(all.len() > 1);
        let last = &all[all.len() - 1].routine;
        backend
            .set_routine_enabled(last.id.to_string(), !last.enabled)
            .await
            .unwrap();

        let (mut read, mut after) = (Vec::new(), None);
        loop {
            let page = backend.list_routines(RoutinesShow::All, after, 1).await.unwrap();
            read.extend(page.rows);
            after = page.next;
            if after.is_none() {
                break;
            }
        }
        let ids: std::collections::HashSet<_> = read.iter().map(|row| row.routine.id.to_string()).collect();
        assert_eq!((ids.len(), read.len()), (all.len(), all.len()));
        assert!(read.is_sorted_by_key(|row| row.section));
        assert_ne!(read[0].section, read[read.len() - 1].section);
    }
}
