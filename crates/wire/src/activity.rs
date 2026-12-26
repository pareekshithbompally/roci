//! The activity list (the popover, the menu bar's rows) and the menu bar's menu.

use serde::{Deserialize, Serialize};

use crate::ModelRef;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ActivityKind {
    Recording,
    Processing,
    Import,
    Download,
    Indexing,
    Routine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ActivityStatus {
    Active,
    Waiting,
    Failed,
    Complete,
    Cancelled,
}

/// The step a row's work is at, which the app words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ActivityAction {
    Pause,
    Resume,
    Stop,
    Cancel,
    Retry,
    Open,
}

/// `done` of `total`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ActivityCount {
    pub done: u64,
    pub total: u64,
}

/// One live task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ActivitySummary {
    pub count: u32,
    pub running: bool,
    pub failed: bool,
}

/// The list as the app reads it: rows in order and their summary, from one moment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ActivityView {
    pub items: Vec<ActivityItem>,
    pub summary: ActivitySummary,
}

/// The app's MCP server at a glance (the menu bar's dot).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum HostLevel {
    Unavailable,
    Starting,
    Available,
}

/// One menu bar item: what it is and the data it shows; the app words it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct MenuRow {
    pub item: MenuItem,
    pub children: Vec<MenuItem>,
}

/// One section of the menu, divided from the next.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct MenuSection {
    pub rows: Vec<MenuRow>,
}

/// The menu, top to bottom.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct MenuModel {
    pub sections: Vec<MenuSection>,
}
