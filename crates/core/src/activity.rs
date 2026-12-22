//! Live work the app shows (activity popover, menu bar): one list kept from core's events, in the old tray's order.

use serde::Serialize;

use crate::events::Event;
use crate::meetings::records::MeetingPhase;
use crate::routines::runs::{Run, RunStatus};
use crate::search::SourceState;

/// Most rows kept; past it the oldest finished row goes first.
const MAX_ROWS: usize = 50;
/// The index owner kind of a Knowledge file (`Event::SourceProgressed`).
const FILE_OWNER: &str = "file";
const INDEX_ID: &str = "index";

/// What a row is about, in the old tray's order (lower first).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityKind {
    Recording,
    Processing,
    Import,
    Download,
    Indexing,
    Routine,
}

/// Where a row's work is, in the old tray's order (lower first).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityStatus {
    Active,
    Waiting,
    Failed,
    Complete,
    Cancelled,
}

impl ActivityStatus {
    /// Finished: Clear Finished takes it away.
    pub fn is_settled(self) -> bool {
        matches!(self, Self::Failed | Self::Complete | Self::Cancelled)
    }
}

/// The step a row's work is at, which the app words ("Transcribing", "Downloading").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityStage {
    Recording,
    Paused,
    Transcribing,
    Summarizing,
    Importing,
    Downloading,
    Indexing,
    Running,
}

/// What a row's buttons do, Stop last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityAction {
    Pause,
    Resume,
    Stop,
    Cancel,
    Retry,
    Open,
}

/// `done` of `total`: chunks, passages, sources or bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Count {
    pub done: u64,
    pub total: u64,
}

impl Count {
    fn percent(self) -> Option<u8> {
        (self.total > 0).then(|| u8::try_from(self.done.min(self.total) * 100 / self.total).unwrap_or(100))
    }
}

/// One row: its work, where it is, how far, and what its buttons do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ActivityItem {
    /// `meeting:<id>`, `model:<id>`, `file:<id>`, `run:<id>` or `index`.
    pub id: String,
    /// The meeting, model, file or run id the actions act on; empty for the index.
    pub subject_id: String,
    pub kind: ActivityKind,
    pub status: ActivityStatus,
    pub stage: ActivityStage,
    /// A meeting's title, a model's name or a file's name; empty for the index (the app names it).
    pub title: String,
    /// Steps through the work: transcription chunks, passages, sources.
    pub step: Option<Count>,
    /// A download's bytes.
    pub bytes: Option<Count>,
    pub percent: Option<u8>,
    /// Why it failed, in the user's words.
    pub failure: Option<String>,
    pub actions: Vec<ActivityAction>,
    #[serde(skip)]
    order: u64,
}

/// The activity button's reading of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct ActivitySummary {
    pub count: u32,
    /// Some row isn't finished: the button spins.
    pub running: bool,
    pub failed: bool,
}

/// The list as the apps read it: its rows in order and its summary, from one moment.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct ActivityView {
    pub items: Vec<ActivityItem>,
    pub summary: ActivitySummary,
}

/// What an event's row is about, so the caller can look up its title before applying it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    Meeting(String),
    Model(String),
    File(String),
    Run(String),
    Index,
}

impl Subject {
    fn row_id(&self) -> String {
        match self {
            Self::Meeting(id) => format!("meeting:{id}"),
            Self::Model(id) => format!("model:{id}"),
            Self::File(id) => format!("file:{id}"),
            Self::Run(id) => format!("run:{id}"),
            Self::Index => INDEX_ID.into(),
        }
    }

    fn id(&self) -> &str {
        match self {
            Self::Meeting(id) | Self::Model(id) | Self::File(id) | Self::Run(id) => id,
            Self::Index => "",
        }
    }
}

/// The live rows.
#[derive(Debug, Default)]
pub struct ActivityList {
    items: Vec<ActivityItem>,
    next_order: u64,
}

impl ActivityList {
    /// The row an event touches; None for events that aren't activity. `MeetingUpdated` goes through `apply_meeting`.
    pub fn subject(event: &Event) -> Option<Subject> {
        match event {
            Event::RecordingStarted { meeting_id }
            | Event::RecordingStopped { meeting_id }
            | Event::RecordingPauseChanged { meeting_id, .. }
            | Event::TranscriptionProgressed { meeting_id, .. }
            | Event::MeetingUpdated { meeting_id } => Some(Subject::Meeting(meeting_id.clone())),
            Event::ModelDownloadProgressed { model_id, .. } | Event::ModelDownloadFinished { model_id, .. } => {
                Some(Subject::Model(model_id.clone()))
            }
            Event::SourceProgressed {
                owner_kind, owner_id, ..
            }
            | Event::SourceIndexed {
                owner_kind, owner_id, ..
            } if owner_kind == FILE_OWNER => Some(Subject::File(owner_id.clone())),
            Event::IndexProgressed { .. } | Event::IndexRebuilt => Some(Subject::Index),
            _ => None,
        }
    }

    /// The subject whose title applying `event` needs: one the event starts a row for that isn't shown yet.
    pub fn untitled(&self, event: &Event) -> Option<Subject> {
        let starts = matches!(
            event,
            Event::RecordingStarted { .. }
                | Event::TranscriptionProgressed { .. }
                | Event::ModelDownloadProgressed { .. }
                | Event::SourceProgressed { .. }
        );
        let subject = Self::subject(event)?;
        (starts && self.find(&subject).is_none()).then_some(subject)
    }

    /// Applies one event; `title` names a row the event starts. Whether the list changed.
    pub fn apply(&mut self, event: &Event, title: &str) -> bool {
        let Some(subject) = Self::subject(event) else {
            return false;
        };
        match event {
            Event::RecordingStarted { .. } => self.put(
                &subject,
                title,
                ActivityKind::Recording,
                ActivityStatus::Active,
                ActivityStage::Recording,
            ),
            Event::RecordingPauseChanged { paused, .. } => {
                let stage = if *paused {
                    ActivityStage::Paused
                } else {
                    ActivityStage::Recording
                };
                self.update(&subject, |item| {
                    if item.kind == ActivityKind::Recording {
                        item.stage = stage;
                    }
                })
            }
            // The pipeline's phases take over (`apply_meeting`); a meeting left captured shows nothing.
            Event::RecordingStopped { .. } => self.remove_if(&subject, |item| item.kind == ActivityKind::Recording),
            Event::TranscriptionProgressed { current, total, .. } => {
                if self
                    .find(&subject)
                    .is_some_and(|item| item.kind == ActivityKind::Recording)
                {
                    return false;
                }
                self.put(
                    &subject,
                    title,
                    ActivityKind::Processing,
                    ActivityStatus::Active,
                    ActivityStage::Transcribing,
                );
                self.update(&subject, |item| {
                    item.step = Some(Count {
                        done: *current,
                        total: *total,
                    })
                })
            }
            Event::ModelDownloadProgressed {
                downloaded_bytes,
                total_bytes,
                ..
            } => {
                self.put(
                    &subject,
                    title,
                    ActivityKind::Download,
                    ActivityStatus::Active,
                    ActivityStage::Downloading,
                );
                self.update(&subject, |item| {
                    item.bytes = Some(Count {
                        done: *downloaded_bytes,
                        total: *total_bytes,
                    });
                })
            }
            Event::ModelDownloadFinished { error, cancelled, .. } => self.update(&subject, |item| {
                item.status = match (cancelled, error) {
                    (true, _) => ActivityStatus::Cancelled,
                    (false, Some(_)) => ActivityStatus::Failed,
                    (false, None) => ActivityStatus::Complete,
                };
                item.failure = error.clone().filter(|_| !cancelled);
            }),
            Event::SourceProgressed { done, total, .. } => {
                self.put(
                    &subject,
                    title,
                    ActivityKind::Import,
                    ActivityStatus::Active,
                    ActivityStage::Importing,
                );
                self.update(&subject, |item| {
                    item.step = Some(Count {
                        done: *done,
                        total: *total,
                    })
                })
            }
            Event::SourceIndexed { state, .. } => self.update(&subject, |item| {
                if state == SourceState::Ready.as_str() {
                    item.status = ActivityStatus::Complete;
                } else if state == SourceState::Failed.as_str() {
                    item.status = ActivityStatus::Failed;
                }
            }),
            Event::IndexProgressed { done, total } if done < total => {
                self.put(
                    &subject,
                    "",
                    ActivityKind::Indexing,
                    ActivityStatus::Active,
                    ActivityStage::Indexing,
                );
                self.update(&subject, |item| {
                    item.step = Some(Count {
                        done: *done,
                        total: *total,
                    })
                })
            }
            Event::IndexProgressed { .. } | Event::IndexRebuilt => self.remove_if(&subject, |_| true),
            _ => false,
        }
    }

    /// A meeting's phase: a running step shows a row; other phases only change a shown row, so idle meetings never appear.
    pub fn apply_meeting(&mut self, meeting_id: &str, title: &str, phase: &MeetingPhase) -> bool {
        let subject = Subject::Meeting(meeting_id.into());
        let shown = self.find(&subject).map(|item| (item.kind, item.stage, item.status));
        if shown.is_some_and(|(kind, ..)| kind == ActivityKind::Recording) {
            return false;
        }
        match phase {
            MeetingPhase::Transcribing | MeetingPhase::Summarizing => {
                let stage = if *phase == MeetingPhase::Transcribing {
                    ActivityStage::Transcribing
                } else {
                    ActivityStage::Summarizing
                };
                if shown == Some((ActivityKind::Processing, stage, ActivityStatus::Active)) {
                    return false;
                }
                self.put(&subject, title, ActivityKind::Processing, ActivityStatus::Active, stage);
                self.update(&subject, |item| {
                    item.stage = stage;
                    item.status = ActivityStatus::Active;
                    if stage == ActivityStage::Summarizing {
                        item.step = None;
                    }
                })
            }
            MeetingPhase::Captured | MeetingPhase::Transcribed => {
                let stage = if *phase == MeetingPhase::Captured {
                    ActivityStage::Transcribing
                } else {
                    ActivityStage::Summarizing
                };
                self.update(&subject, |item| {
                    item.status = ActivityStatus::Waiting;
                    item.stage = stage;
                    item.step = None;
                })
            }
            MeetingPhase::Ready => self.update(&subject, |item| {
                item.status = ActivityStatus::Complete;
                item.step = None;
            }),
            MeetingPhase::Failed { error, .. } => self.update(&subject, |item| {
                item.status = ActivityStatus::Failed;
                item.failure = Some(error.clone()).filter(|error| !error.is_empty());
            }),
            MeetingPhase::Recording => false,
        }
    }

    /// A run shows only while it works: its end is the Agenda's to tell.
    pub fn apply_run(&mut self, run: &Run) -> bool {
        let subject = Subject::Run(run.id.to_string());
        if run.status != RunStatus::Running {
            return self.remove_if(&subject, |_| true);
        }
        self.put(
            &subject,
            &run.routine_name,
            ActivityKind::Routine,
            ActivityStatus::Active,
            ActivityStage::Running,
        )
    }

    /// Takes away every finished row. Whether any went.
    pub fn clear_finished(&mut self) -> bool {
        let before = self.items.len();
        self.items.retain(|item| !item.status.is_settled());
        self.items.len() != before
    }

    /// The rows in the old tray's order: by kind, then status, then first shown.
    pub fn list(&self) -> Vec<ActivityItem> {
        let mut items = self.items.clone();
        items.sort_by_key(|item| (item.kind, item.status, item.order));
        items
    }

    /// The rows and their summary together.
    pub fn view(&self) -> ActivityView {
        ActivityView {
            items: self.list(),
            summary: self.summary(),
        }
    }

    pub fn summary(&self) -> ActivitySummary {
        ActivitySummary {
            count: u32::try_from(self.items.len()).unwrap_or(u32::MAX),
            running: self.items.iter().any(|item| !item.status.is_settled()),
            failed: self.items.iter().any(|item| item.status == ActivityStatus::Failed),
        }
    }

    fn find(&self, subject: &Subject) -> Option<&ActivityItem> {
        let id = subject.row_id();
        self.items.iter().find(|item| item.id == id)
    }

    /// Makes the subject's row this kind and status, adding it (titled `title`) when missing.
    fn put(
        &mut self,
        subject: &Subject,
        title: &str,
        kind: ActivityKind,
        status: ActivityStatus,
        stage: ActivityStage,
    ) -> bool {
        let id = subject.row_id();
        if let Some(item) = self.items.iter_mut().find(|item| item.id == id) {
            let changed = (item.kind, item.status) != (kind, status);
            if changed {
                item.kind = kind;
                item.status = status;
                item.stage = stage;
                item.failure = None;
                refresh(item);
            }
            return changed;
        }
        let mut item = ActivityItem {
            id,
            subject_id: subject.id().into(),
            kind,
            status,
            stage,
            title: title.into(),
            step: None,
            bytes: None,
            percent: None,
            failure: None,
            actions: Vec::new(),
            order: self.next_order,
        };
        self.next_order += 1;
        refresh(&mut item);
        self.items.push(item);
        self.trim();
        true
    }

    /// Changes the subject's row, when shown. Whether it changed.
    fn update(&mut self, subject: &Subject, change: impl FnOnce(&mut ActivityItem)) -> bool {
        let id = subject.row_id();
        let Some(item) = self.items.iter_mut().find(|item| item.id == id) else {
            return false;
        };
        let before = item.clone();
        change(item);
        refresh(item);
        *item != before
    }

    fn remove_if(&mut self, subject: &Subject, matches: impl Fn(&ActivityItem) -> bool) -> bool {
        let id = subject.row_id();
        let before = self.items.len();
        self.items.retain(|item| item.id != id || !matches(item));
        self.items.len() != before
    }

    /// Past `MAX_ROWS`, the oldest finished rows go.
    fn trim(&mut self) {
        while self.items.len() > MAX_ROWS {
            let oldest = self
                .items
                .iter()
                .enumerate()
                .filter(|(_, item)| item.status.is_settled())
                .min_by_key(|(_, item)| item.order)
                .map(|(index, _)| index);
            let Some(index) = oldest else { return };
            self.items.remove(index);
        }
    }
}

/// A row's percent and buttons, from what it is now.
fn refresh(item: &mut ActivityItem) {
    item.percent = if item.status == ActivityStatus::Active {
        item.bytes.or(item.step).and_then(Count::percent)
    } else {
        None
    };
    item.actions = match (item.kind, item.status) {
        (ActivityKind::Recording, _) if item.stage == ActivityStage::Paused => {
            vec![ActivityAction::Resume, ActivityAction::Stop]
        }
        (ActivityKind::Recording, _) => vec![ActivityAction::Pause, ActivityAction::Stop],
        (ActivityKind::Processing, _) => vec![ActivityAction::Open],
        (ActivityKind::Routine, _) => vec![ActivityAction::Stop],
        (ActivityKind::Download, ActivityStatus::Active | ActivityStatus::Waiting) => vec![ActivityAction::Cancel],
        (ActivityKind::Download, ActivityStatus::Failed | ActivityStatus::Cancelled) => vec![ActivityAction::Retry],
        (ActivityKind::Import, ActivityStatus::Complete) => vec![ActivityAction::Open],
        _ => Vec::new(),
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(list: &ActivityList) -> Vec<(ActivityKind, ActivityStatus)> {
        list.list().iter().map(|item| (item.kind, item.status)).collect()
    }

    fn download(list: &mut ActivityList, id: &str, done: u64) {
        let event = Event::ModelDownloadProgressed {
            model_id: id.into(),
            downloaded_bytes: done,
            total_bytes: 200,
        };
        list.apply(&event, id);
    }

    #[test]
    fn orders_by_kind_then_status_then_first_shown() {
        let mut list = ActivityList::default();
        download(&mut list, "a", 10);
        download(&mut list, "b", 10);
        list.apply(
            &Event::ModelDownloadFinished {
                model_id: "a".into(),
                error: None,
                cancelled: false,
            },
            "",
        );
        list.apply(&Event::RecordingStarted { meeting_id: "m".into() }, "Weekly");
        assert_eq!(
            kinds(&list),
            [
                (ActivityKind::Recording, ActivityStatus::Active),
                (ActivityKind::Download, ActivityStatus::Active),
                (ActivityKind::Download, ActivityStatus::Complete),
            ]
        );
        assert_eq!(list.list()[1].title, "b");
    }

    #[test]
    fn a_download_shows_its_percent_and_cancel_then_retry_once_cancelled() {
        let mut list = ActivityList::default();
        download(&mut list, "a", 80);
        let row = &list.list()[0];
        assert_eq!(
            (row.percent, row.actions.as_slice()),
            (Some(40), [ActivityAction::Cancel].as_slice())
        );
        list.apply(
            &Event::ModelDownloadFinished {
                model_id: "a".into(),
                error: None,
                cancelled: true,
            },
            "",
        );
        let row = &list.list()[0];
        assert_eq!(
            (row.status, row.percent, row.failure.as_deref()),
            (ActivityStatus::Cancelled, None, None)
        );
        assert_eq!(row.actions, [ActivityAction::Retry]);
    }

    #[test]
    fn a_failed_download_keeps_its_reason() {
        let mut list = ActivityList::default();
        download(&mut list, "a", 10);
        let failed = Event::ModelDownloadFinished {
            model_id: "a".into(),
            error: Some("Disk full".into()),
            cancelled: false,
        };
        list.apply(&failed, "");
        assert_eq!(list.list()[0].failure.as_deref(), Some("Disk full"));
        assert!(list.summary().failed && !list.summary().running);
    }

    #[test]
    fn a_recording_pauses_then_hands_over_to_its_pipeline() {
        let mut list = ActivityList::default();
        list.apply(&Event::RecordingStarted { meeting_id: "m".into() }, "Weekly");
        list.apply(
            &Event::RecordingPauseChanged {
                meeting_id: "m".into(),
                paused: true,
            },
            "",
        );
        assert_eq!(list.list()[0].actions, [ActivityAction::Resume, ActivityAction::Stop]);
        // Live chunks while recording don't turn it into processing.
        let chunk = Event::TranscriptionProgressed {
            meeting_id: "m".into(),
            current: 1,
            total: 3,
        };
        assert!(!list.apply(&chunk, ""));
        list.apply(&Event::RecordingStopped { meeting_id: "m".into() }, "");
        assert!(list.list().is_empty());
        list.apply_meeting("m", "Weekly", &MeetingPhase::Transcribing);
        list.apply(
            &Event::TranscriptionProgressed {
                meeting_id: "m".into(),
                current: 2,
                total: 4,
            },
            "Weekly",
        );
        let row = &list.list()[0];
        assert_eq!(
            (row.kind, row.stage, row.percent),
            (ActivityKind::Processing, ActivityStage::Transcribing, Some(50))
        );
        list.apply_meeting("m", "Weekly", &MeetingPhase::Summarizing);
        assert_eq!(
            (list.list()[0].stage, list.list()[0].step),
            (ActivityStage::Summarizing, None)
        );
        list.apply_meeting("m", "Weekly", &MeetingPhase::Ready);
        assert_eq!(list.list()[0].status, ActivityStatus::Complete);
    }

    #[test]
    fn a_meeting_at_rest_never_appears() {
        let mut list = ActivityList::default();
        assert!(!list.apply_meeting("m", "Old", &MeetingPhase::Transcribed));
        assert!(!list.apply_meeting("m", "Old", &MeetingPhase::Ready));
        assert!(list.list().is_empty());
    }

    #[test]
    fn indexing_shows_until_done_and_only_files_import() {
        let mut list = ActivityList::default();
        list.apply(&Event::IndexProgressed { done: 1, total: 4 }, "");
        assert_eq!(list.list()[0].percent, Some(25));
        list.apply(&Event::IndexProgressed { done: 4, total: 4 }, "");
        assert!(list.list().is_empty());
        let chat = Event::SourceProgressed {
            owner_kind: "chat".into(),
            owner_id: "c".into(),
            done: 1,
            total: 2,
        };
        assert!(!list.apply(&chat, ""));
        let file = Event::SourceProgressed {
            owner_kind: "file".into(),
            owner_id: "f".into(),
            done: 1,
            total: 2,
        };
        list.apply(&file, "Q3.pdf");
        let ready = Event::SourceIndexed {
            owner_kind: "file".into(),
            owner_id: "f".into(),
            state: "ready".into(),
        };
        list.apply(&ready, "");
        assert_eq!(
            (list.list()[0].status, list.list()[0].actions.as_slice()),
            (ActivityStatus::Complete, [ActivityAction::Open].as_slice())
        );
    }

    #[test]
    fn clear_finished_keeps_live_rows_and_the_list_stays_bounded() {
        let mut list = ActivityList::default();
        for n in 0..MAX_ROWS + 5 {
            let id = n.to_string();
            download(&mut list, &id, 10);
            list.apply(
                &Event::ModelDownloadFinished {
                    model_id: id,
                    error: None,
                    cancelled: false,
                },
                "",
            );
        }
        download(&mut list, "live", 10);
        assert_eq!(list.list().len(), MAX_ROWS);
        assert!(list.clear_finished());
        assert_eq!(kinds(&list), [(ActivityKind::Download, ActivityStatus::Active)]);
        assert_eq!(
            list.summary(),
            ActivitySummary {
                count: 1,
                running: true,
                failed: false
            }
        );
    }
}
