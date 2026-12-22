//! The activity list (the popover, the menu bar's rows) and the menu bar's menu.

use roci_ai::mcp::server;
use roci_api::types as api;

use super::{ModelRef, convert_all};

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ActivityKind {
    Recording,
    Processing,
    Import,
    Download,
    Indexing,
    Routine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ActivityStatus {
    Active,
    Waiting,
    Failed,
    Complete,
    Cancelled,
}

/// The step a row's work is at, which the app words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ActivityAction {
    Pause,
    Resume,
    Stop,
    Cancel,
    Retry,
    Open,
}

/// `done` of `total`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ActivityCount {
    pub done: u64,
    pub total: u64,
}

/// One live task.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ActivityItem {
    pub id: String,
    /// The meeting, model or file id the actions act on; empty for the index.
    pub subject_id: String,
    pub kind: ActivityKind,
    pub status: ActivityStatus,
    pub stage: ActivityStage,
    /// A meeting's title, a model's or a file's name; empty for the index.
    pub title: String,
    pub step: Option<ActivityCount>,
    pub bytes: Option<ActivityCount>,
    pub percent: Option<u8>,
    pub failure: Option<String>,
    pub actions: Vec<ActivityAction>,
}

/// The activity button's reading of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ActivitySummary {
    pub count: u32,
    pub running: bool,
    pub failed: bool,
}

/// The list as the app reads it: rows in order and their summary, from one moment.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ActivityView {
    pub items: Vec<ActivityItem>,
    pub summary: ActivitySummary,
}

/// The app's MCP server at a glance (the menu bar's dot).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum HostLevel {
    Unavailable,
    Starting,
    Available,
}

/// One menu bar item: what it is and the data it shows; the app words it.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum MenuItem {
    RecordMeeting,
    PauseRecording,
    ResumeRecording,
    StopRecording {
        paused: bool,
    },
    StartDictation,
    StopDictation,
    UpcomingMeetings,
    UpcomingMeeting {
        occurrence: String,
        title: String,
        start_at: i64,
        end_at: i64,
        provider: Option<String>,
        attendees: u32,
    },
    Activity {
        item: ActivityItem,
    },
    McpServer {
        level: HostLevel,
    },
    Agent {
        name: String,
        title: String,
    },
    ManageAgents,
    SpeechModel,
    SpeechChoice {
        model: ModelRef,
        name: String,
        selected: bool,
    },
    NoSpeechModels,
    ManageModels,
    NewChat,
    Search,
    RecentMeetings,
    RecentMeeting {
        id: String,
        title: String,
    },
    RecentDictations,
    RecentDictation {
        id: String,
        title: String,
        text: String,
    },
    Open,
    Settings,
    Updates,
    Quit,
}

/// A row, with the items its submenu opens.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MenuRow {
    pub item: MenuItem,
    pub children: Vec<MenuItem>,
}

/// One section of the menu, divided from the next.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MenuSection {
    pub rows: Vec<MenuRow>,
}

/// The menu, top to bottom.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MenuModel {
    pub sections: Vec<MenuSection>,
}

impl From<api::ActivityKind> for ActivityKind {
    fn from(kind: api::ActivityKind) -> Self {
        match kind {
            api::ActivityKind::Recording => Self::Recording,
            api::ActivityKind::Processing => Self::Processing,
            api::ActivityKind::Import => Self::Import,
            api::ActivityKind::Download => Self::Download,
            api::ActivityKind::Indexing => Self::Indexing,
            api::ActivityKind::Routine => Self::Routine,
        }
    }
}

impl From<api::ActivityStatus> for ActivityStatus {
    fn from(status: api::ActivityStatus) -> Self {
        match status {
            api::ActivityStatus::Active => Self::Active,
            api::ActivityStatus::Waiting => Self::Waiting,
            api::ActivityStatus::Failed => Self::Failed,
            api::ActivityStatus::Complete => Self::Complete,
            api::ActivityStatus::Cancelled => Self::Cancelled,
        }
    }
}

impl From<api::ActivityStage> for ActivityStage {
    fn from(stage: api::ActivityStage) -> Self {
        match stage {
            api::ActivityStage::Recording => Self::Recording,
            api::ActivityStage::Paused => Self::Paused,
            api::ActivityStage::Transcribing => Self::Transcribing,
            api::ActivityStage::Summarizing => Self::Summarizing,
            api::ActivityStage::Importing => Self::Importing,
            api::ActivityStage::Downloading => Self::Downloading,
            api::ActivityStage::Indexing => Self::Indexing,
            api::ActivityStage::Running => Self::Running,
        }
    }
}

impl From<api::ActivityAction> for ActivityAction {
    fn from(action: api::ActivityAction) -> Self {
        match action {
            api::ActivityAction::Pause => Self::Pause,
            api::ActivityAction::Resume => Self::Resume,
            api::ActivityAction::Stop => Self::Stop,
            api::ActivityAction::Cancel => Self::Cancel,
            api::ActivityAction::Retry => Self::Retry,
            api::ActivityAction::Open => Self::Open,
        }
    }
}

impl From<api::Count> for ActivityCount {
    fn from(count: api::Count) -> Self {
        Self {
            done: count.done,
            total: count.total,
        }
    }
}

impl From<api::ActivityItem> for ActivityItem {
    fn from(item: api::ActivityItem) -> Self {
        Self {
            id: item.id,
            subject_id: item.subject_id,
            kind: item.kind.into(),
            status: item.status.into(),
            stage: item.stage.into(),
            title: item.title,
            step: item.step.map(Into::into),
            bytes: item.bytes.map(Into::into),
            percent: item.percent,
            failure: item.failure,
            actions: convert_all(item.actions),
        }
    }
}

impl From<api::ActivitySummary> for ActivitySummary {
    fn from(summary: api::ActivitySummary) -> Self {
        Self {
            count: summary.count,
            running: summary.running,
            failed: summary.failed,
        }
    }
}

impl From<api::ActivityView> for ActivityView {
    fn from(view: api::ActivityView) -> Self {
        Self {
            items: convert_all(view.items),
            summary: view.summary.into(),
        }
    }
}

impl From<server::HostLevel> for HostLevel {
    fn from(level: server::HostLevel) -> Self {
        match level {
            server::HostLevel::Unavailable => Self::Unavailable,
            server::HostLevel::Starting => Self::Starting,
            server::HostLevel::Available => Self::Available,
        }
    }
}

impl From<roci_api::MenuItem> for MenuItem {
    fn from(item: roci_api::MenuItem) -> Self {
        use roci_api::MenuItem as Api;
        match item {
            Api::RecordMeeting => Self::RecordMeeting,
            Api::PauseRecording => Self::PauseRecording,
            Api::ResumeRecording => Self::ResumeRecording,
            Api::StopRecording { paused } => Self::StopRecording { paused },
            Api::StartDictation => Self::StartDictation,
            Api::StopDictation => Self::StopDictation,
            Api::UpcomingMeetings => Self::UpcomingMeetings,
            Api::UpcomingMeeting {
                occurrence,
                title,
                start_at,
                end_at,
                provider,
                attendees,
            } => Self::UpcomingMeeting {
                occurrence,
                title,
                start_at,
                end_at,
                provider,
                attendees,
            },
            Api::Activity { item } => Self::Activity { item: item.into() },
            Api::McpServer { level } => Self::McpServer { level: level.into() },
            Api::Agent { name, title } => Self::Agent { name, title },
            Api::ManageAgents => Self::ManageAgents,
            Api::SpeechModel => Self::SpeechModel,
            Api::SpeechChoice { model, name, selected } => Self::SpeechChoice {
                model: model.into(),
                name,
                selected,
            },
            Api::NoSpeechModels => Self::NoSpeechModels,
            Api::ManageModels => Self::ManageModels,
            Api::NewChat => Self::NewChat,
            Api::Search => Self::Search,
            Api::RecentMeetings => Self::RecentMeetings,
            Api::RecentMeeting { id, title } => Self::RecentMeeting { id, title },
            Api::RecentDictations => Self::RecentDictations,
            Api::RecentDictation { id, title, text } => Self::RecentDictation { id, title, text },
            Api::Open => Self::Open,
            Api::Settings => Self::Settings,
            Api::Updates => Self::Updates,
            Api::Quit => Self::Quit,
        }
    }
}

impl From<roci_api::MenuRow> for MenuRow {
    fn from(row: roci_api::MenuRow) -> Self {
        Self {
            item: row.item.into(),
            children: convert_all(row.children),
        }
    }
}

impl From<roci_api::MenuModel> for MenuModel {
    fn from(model: roci_api::MenuModel) -> Self {
        Self {
            sections: model
                .sections
                .into_iter()
                .map(|rows| MenuSection {
                    rows: convert_all(rows),
                })
                .collect(),
        }
    }
}
