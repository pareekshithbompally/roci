//! A chat's messages as the chat shows them: typed parts, tool calls in their states.

use serde::{Deserialize, Serialize};

use crate::{
    ApiError, CalendarEvent, EntityHit, ModelRef, ProposedWrite, RoutineRun, ShownReference, TokenUsage, WebSource,
};

/// A chat's header: its row and the model it keeps (its messages: `get_chat_messages`).
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct ChatThread {
    pub id: String,
    pub title: String,
    pub meeting_id: Option<String>,
    pub last_message_at: i64,
    /// The model the chat keeps; None until a reply has gone through.
    pub model: Option<ModelRef>,
    /// The routine's run whose result this chat is.
    pub run: Option<RoutineRun>,
}

/// A stretch of a chat's messages, oldest first, and where older ones resume.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct ChatMessagePage {
    pub messages: Vec<ChatMessageView>,
    /// The first message's `seq`, the next older page's `before_seq`; None when the page is empty.
    pub oldest_seq: Option<i64>,
    pub has_older: bool,
}

/// A message as the chat shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ChatMessageView {
    pub id: String,
    /// `user` or `model`.
    pub role: String,
    /// What a routine's run was asked, not words of the user's.
    pub is_run_task: bool,
    /// The voice conversation it was said in; none for one typed or read.
    pub voice: Option<String>,
    /// The words, without thinking or tool calls.
    pub text: String,
    pub parts: Vec<MessagePart>,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub created_at: i64,
    /// The failure a reply ended with, as it was raised; its parts are what it did before.
    pub error: Option<ApiError>,
    pub suggestions: Vec<String>,
    pub usage: Option<TokenUsage>,
    /// What the reply cost, in USD, as priced when it was written; none when its price is unknown.
    pub cost: Option<f64>,
    /// How fast the model wrote the reply, output tokens a second.
    pub tokens_per_second: Option<f64>,
    /// How long the reply ran, from asking the model to its end.
    pub duration_ms: Option<u64>,
    /// The reply spent its turn's tool calls: the chat offers to continue.
    pub call_limit_reached: bool,
    /// The reply stopped at the model's output limit: the chat offers to continue.
    pub length_limit_reached: bool,
    /// What the reply drew on, one entry each, grouped by kind.
    pub sources: Vec<ReplySource>,
}

/// A source a reply drew on: a meeting, a person, organization or project, a document, an earlier chat, an Apple note or a web page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
pub enum ReplySource {
    Meeting {
        id: String,
        title: String,
        /// When it happened (Unix ms).
        at: i64,
        excerpt: String,
    },
    Entity {
        entity: EntityHit,
    },
    Document {
        path: String,
        name: String,
        passages: Vec<SourcePassage>,
    },
    Chat {
        id: String,
        title: String,
        excerpt: String,
    },
    Note {
        id: String,
        title: String,
        excerpt: String,
    },
    Web {
        url: String,
        title: Option<String>,
    },
}

/// A place in a document a reply drew on: its page, and the words to find there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct SourcePassage {
    pub page: Option<i32>,
    pub quote: Option<String>,
    pub excerpt: String,
}

/// One piece of a message, in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
// A UniFFI enum's fields can't be boxed; parts are few per message.
#[allow(clippy::large_enum_variant)]
pub enum MessagePart {
    Text {
        text: String,
    },
    Reasoning {
        text: String,
    },
    Tool {
        call: ToolCallPart,
    },
    Source {
        source: WebSource,
    },
    /// A file sent with a question (its app path).
    File {
        path: String,
        filename: String,
        media_type: String,
    },
    /// What a question names, in its text or beside it.
    References {
        references: Vec<ShownReference>,
    },
}

/// A tool call as the chat shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ToolCallPart {
    pub id: String,
    pub name: String,
    /// What it did and on what, for its title.
    pub activity: ToolActivity,
    /// Its arguments as its row lists them.
    pub arguments: Vec<ToolArgument>,
    pub state: ToolState,
    /// What it returned: absent while it runs and when it was stopped.
    pub output: Option<ToolOutput>,
}

/// What a tool call did (`find.meetings`, `read.document`, `web_search`, `mcp`, …) and what it worked on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ToolActivity {
    pub key: String,
    pub subject: Option<String>,
}

/// One argument of a tool call, as text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ToolArgument {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ToolState {
    Running,
    Done,
    Failed,
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ToolOutput {
    /// What the model read (the failure's text for a failed call).
    pub content: String,
    pub meta: Option<ToolResultMeta>,
}

/// What a tool's result carries for the app only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ToolResultMeta {
    pub tool_name: String,
    pub execution_ms: u64,
    pub result_count: Option<u64>,
    pub citations: Vec<MeetingCitation>,
    pub document_citations: Vec<DocumentCitation>,
    /// The files it made (an image, audio), shown where it ran.
    pub media: Vec<ToolMedia>,
    pub view: Option<ResultView>,
    /// What it did in an Apple app, shown as a card.
    pub apple: Option<AppleResult>,
    /// The write it proposed, shown as a card.
    pub proposed: Option<ProposedWrite>,
    pub meetings: Vec<FoundMeeting>,
    pub revealed_tools: Vec<String>,
    /// The call never ran: refused as a repeat or past the turn's call limit.
    pub skipped: bool,
}

/// An Apple app a tool works in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum AppleApp {
    Notes,
    Calendar,
}

/// What a tool did in an Apple app, shown as a card.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
pub enum AppleResult {
    NoteSaved {
        id: String,
        title: String,
    },
    /// The user edited the note since it was written: it was left as it is.
    NoteEdited {
        id: String,
        title: String,
    },
    /// The events between two times (Unix ms).
    Events {
        start_at: i64,
        end_at: i64,
        events: Vec<CalendarEvent>,
    },
    /// macOS doesn't let Roci use the app.
    AccessOff {
        app: AppleApp,
    },
}

/// A meeting an answer drew on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct MeetingCitation {
    pub meeting_id: String,
    pub meeting_title: String,
    /// When the meeting happened (Unix ms).
    pub meeting_at: i64,
    pub excerpt: String,
    pub score: f64,
}

/// A document passage an answer drew on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct DocumentCitation {
    pub path: String,
    pub name: String,
    pub page: Option<i32>,
    pub excerpt: String,
    pub score: f64,
}

/// What kind of file a tool made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum MediaKind {
    Image,
    Audio,
    Artifact,
}

/// A file a tool made, kept in the app's files (its app path is its asset's key).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ToolMedia {
    pub kind: MediaKind,
    /// Its app path (`assets/…`).
    pub path: String,
    pub media_type: String,
    pub alt: String,
    pub duration_seconds: Option<f64>,
    /// Its file is gone (Storage's keep period took it) though the chat remains.
    pub removed: bool,
}

/// A meeting a find returned.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct FoundMeeting {
    pub id: String,
    pub title: String,
    pub date: String,
    pub snippet: Option<String>,
}

/// A chart, figures or a table a tool drew.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
pub enum ResultView {
    Chart {
        title: String,
        source: ViewSource,
        chart_type: String,
        labels: Vec<String>,
        series: Vec<ChartSeries>,
        unit: Option<String>,
    },
    Stats {
        title: String,
        source: ViewSource,
        stats: Vec<ViewStat>,
        as_of: Option<String>,
    },
    Table {
        title: String,
        source: ViewSource,
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ViewSource {
    pub name: String,
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ChartSeries {
    pub name: String,
    pub values: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ViewStat {
    pub label: String,
    pub value: String,
    pub change: Option<String>,
}
