//! A chat's messages as the chat shows them: typed parts, tool calls in their states.

use roci_ai::tools as ai_tools;
use roci_ai::tools::chart as ai_chart;

use super::{
    CalendarEvent, EntityHit, ModelRef, ProposedWrite, RoutineRun, ShownReference, TokenUsage, WebSource, convert_all,
};
use crate::ApiError;

/// A chat's header: its row and the model it keeps (its messages: `get_chat_messages`).
#[derive(Debug, Clone, uniffi::Record)]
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

impl From<roci_api::ChatThread> for ChatThread {
    fn from(chat: roci_api::ChatThread) -> Self {
        Self {
            id: chat.id,
            title: chat.title,
            meeting_id: chat.meeting_id,
            last_message_at: chat.last_message_at,
            model: chat.model.map(Into::into),
            run: chat.run.map(Into::into),
        }
    }
}

/// A stretch of a chat's messages, oldest first, and where older ones resume.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ChatMessagePage {
    pub messages: Vec<ChatMessageView>,
    /// The first message's `seq`, the next older page's `before_seq`; None when the page is empty.
    pub oldest_seq: Option<i64>,
    pub has_older: bool,
}

impl From<roci_api::ChatMessagePage> for ChatMessagePage {
    fn from(page: roci_api::ChatMessagePage) -> Self {
        Self {
            messages: convert_all(page.messages),
            oldest_seq: page.oldest_seq,
            has_older: page.has_older,
        }
    }
}

/// A message as the chat shows it.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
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
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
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
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct SourcePassage {
    pub page: Option<i32>,
    pub quote: Option<String>,
    pub excerpt: String,
}

impl From<roci_api::chat_parts::SourcePassage> for SourcePassage {
    fn from(passage: roci_api::chat_parts::SourcePassage) -> Self {
        Self {
            page: passage.page,
            quote: passage.quote,
            excerpt: passage.excerpt,
        }
    }
}

impl From<roci_api::chat_parts::ReplySource> for ReplySource {
    fn from(source: roci_api::chat_parts::ReplySource) -> Self {
        use roci_api::chat_parts::ReplySource as Api;
        match source {
            Api::Meeting { id, title, at, excerpt } => Self::Meeting { id, title, at, excerpt },
            Api::Entity { entity } => Self::Entity { entity: entity.into() },
            Api::Document { path, name, passages } => Self::Document {
                path,
                name,
                passages: convert_all(passages),
            },
            Api::Chat { id, title, excerpt } => Self::Chat { id, title, excerpt },
            Api::Note { id, title, excerpt } => Self::Note { id, title, excerpt },
            Api::Web { url, title } => Self::Web { url, title },
        }
    }
}

impl From<roci_api::ChatMessageView> for ChatMessageView {
    fn from(message: roci_api::ChatMessageView) -> Self {
        Self {
            id: message.id,
            role: message.role,
            is_run_task: message.is_run_task,
            voice: message.voice,
            text: message.text,
            parts: convert_all(message.parts),
            provider: message.provider,
            model: message.model,
            created_at: message.created_at,
            error: message.error.map(Into::into),
            suggestions: message.suggestions,
            usage: message.usage.map(Into::into),
            cost: message.cost,
            tokens_per_second: message.tokens_per_second,
            duration_ms: message.duration_ms,
            call_limit_reached: message.call_limit_reached,
            length_limit_reached: message.length_limit_reached,
            sources: convert_all(message.sources),
        }
    }
}

/// One piece of a message, in order.
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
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

impl From<roci_api::MessagePart> for MessagePart {
    fn from(part: roci_api::MessagePart) -> Self {
        use roci_api::MessagePart as Api;
        match part {
            Api::Text { text } => Self::Text { text },
            Api::Reasoning { text } => Self::Reasoning { text },
            Api::Tool { call } => Self::Tool { call: (*call).into() },
            Api::Source { source } => Self::Source { source: source.into() },
            Api::File {
                path,
                filename,
                media_type,
            } => Self::File {
                path,
                filename,
                media_type,
            },
            Api::References { references } => Self::References {
                references: convert_all(references),
            },
        }
    }
}

/// A tool call as the chat shows it.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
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

impl From<roci_api::ToolCallPart> for ToolCallPart {
    fn from(call: roci_api::ToolCallPart) -> Self {
        Self {
            id: call.id,
            name: call.name,
            activity: call.activity.into(),
            arguments: convert_all(call.arguments),
            state: call.state.into(),
            output: call.output.map(Into::into),
        }
    }
}

/// What a tool call did (`find.meetings`, `read.document`, `web_search`, `mcp`, …) and what it worked on.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ToolActivity {
    pub key: String,
    pub subject: Option<String>,
}

impl From<roci_api::ToolActivity> for ToolActivity {
    fn from(activity: roci_api::ToolActivity) -> Self {
        Self {
            key: activity.key,
            subject: activity.subject,
        }
    }
}

/// One argument of a tool call, as text.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ToolArgument {
    pub name: String,
    pub value: String,
}

impl From<roci_api::ToolArgument> for ToolArgument {
    fn from(argument: roci_api::ToolArgument) -> Self {
        Self {
            name: argument.name,
            value: argument.value,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ToolState {
    Running,
    Done,
    Failed,
    Stopped,
}

impl From<roci_api::ToolState> for ToolState {
    fn from(state: roci_api::ToolState) -> Self {
        use roci_api::ToolState as Api;
        match state {
            Api::Running => Self::Running,
            Api::Done => Self::Done,
            Api::Failed => Self::Failed,
            Api::Stopped => Self::Stopped,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ToolOutput {
    /// What the model read (the failure's text for a failed call).
    pub content: String,
    pub meta: Option<ToolResultMeta>,
}

impl From<roci_api::ToolOutput> for ToolOutput {
    fn from(output: roci_api::ToolOutput) -> Self {
        Self {
            content: output.content,
            meta: output.meta.map(Into::into),
        }
    }
}

/// What a tool's result carries for the app only.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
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

impl From<ai_tools::ToolResultMeta> for ToolResultMeta {
    fn from(meta: ai_tools::ToolResultMeta) -> Self {
        Self {
            tool_name: meta.tool_name,
            execution_ms: meta.execution_ms,
            result_count: meta.result_count.map(|count| count as u64),
            citations: convert_all(meta.citations),
            document_citations: convert_all(meta.document_citations),
            media: convert_all(meta.media),
            view: meta.view.map(Into::into),
            apple: meta.apple.and_then(AppleResult::new),
            proposed: meta.proposed.map(|write| (*write).into()),
            meetings: convert_all(meta.meetings),
            revealed_tools: meta.revealed_tools,
            skipped: meta.skipped,
        }
    }
}

/// An Apple app a tool works in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum AppleApp {
    Notes,
    Calendar,
}

/// What a tool did in an Apple app, shown as a card.
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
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

impl AppleResult {
    /// None for notes found: the reply's sources show them.
    fn new(result: ai_tools::AppleResult) -> Option<Self> {
        use ai_tools::AppleResult as Ai;
        Some(match result {
            Ai::NoteSaved { id, title } => Self::NoteSaved { id, title },
            Ai::NoteEdited { id, title } => Self::NoteEdited { id, title },
            Ai::NotesFound { .. } => return None,
            Ai::Events {
                start_at,
                end_at,
                events,
            } => Self::Events {
                start_at,
                end_at,
                events: convert_all(events),
            },
            Ai::AccessOff { app } => Self::AccessOff {
                app: match app {
                    ai_tools::AppleApp::Notes => AppleApp::Notes,
                    ai_tools::AppleApp::Calendar => AppleApp::Calendar,
                },
            },
        })
    }
}

/// A meeting an answer drew on.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MeetingCitation {
    pub meeting_id: String,
    pub meeting_title: String,
    /// When the meeting happened (Unix ms).
    pub meeting_at: i64,
    pub excerpt: String,
    pub score: f64,
}

impl From<ai_tools::MeetingCitation> for MeetingCitation {
    fn from(citation: ai_tools::MeetingCitation) -> Self {
        Self {
            meeting_id: citation.meeting_id,
            meeting_title: citation.meeting_title,
            meeting_at: citation.meeting_at,
            excerpt: citation.excerpt,
            score: citation.score,
        }
    }
}

/// A document passage an answer drew on.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct DocumentCitation {
    pub path: String,
    pub name: String,
    pub page: Option<i32>,
    pub excerpt: String,
    pub score: f64,
}

impl From<ai_tools::DocumentCitation> for DocumentCitation {
    fn from(citation: ai_tools::DocumentCitation) -> Self {
        Self {
            path: citation.path,
            name: citation.name,
            page: citation.page,
            excerpt: citation.excerpt,
            score: citation.score,
        }
    }
}

/// What kind of file a tool made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MediaKind {
    Image,
    Audio,
    Artifact,
}

impl From<ai_tools::MediaKind> for MediaKind {
    fn from(kind: ai_tools::MediaKind) -> Self {
        match kind {
            ai_tools::MediaKind::Image => Self::Image,
            ai_tools::MediaKind::Audio => Self::Audio,
            ai_tools::MediaKind::Artifact => Self::Artifact,
        }
    }
}

/// A file a tool made, kept in the app's files (its app path is its asset's key).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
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

impl From<ai_tools::ToolMedia> for ToolMedia {
    fn from(media: ai_tools::ToolMedia) -> Self {
        Self {
            kind: media.kind.into(),
            path: media.path,
            media_type: media.media_type,
            alt: media.alt,
            duration_seconds: media.duration_seconds,
            removed: media.removed,
        }
    }
}

/// A meeting a find returned.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FoundMeeting {
    pub id: String,
    pub title: String,
    pub date: String,
    pub snippet: Option<String>,
}

impl From<ai_tools::MeetingRow> for FoundMeeting {
    fn from(row: ai_tools::MeetingRow) -> Self {
        Self {
            id: row.id,
            title: row.title,
            date: row.date,
            snippet: row.snippet,
        }
    }
}

/// A chart, figures or a table a tool drew.
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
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

impl From<ai_chart::ResultView> for ResultView {
    fn from(view: ai_chart::ResultView) -> Self {
        use ai_chart::ResultView as Ai;
        match view {
            Ai::Chart {
                title,
                source,
                chart_type,
                labels,
                series,
                unit,
            } => Self::Chart {
                title,
                source: source.into(),
                chart_type,
                labels,
                series: convert_all(series),
                unit,
            },
            Ai::Stats {
                title,
                source,
                stats,
                as_of,
            } => Self::Stats {
                title,
                source: source.into(),
                stats: convert_all(stats),
                as_of,
            },
            Ai::Table {
                title,
                source,
                columns,
                rows,
            } => Self::Table {
                title,
                source: source.into(),
                columns,
                rows,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ViewSource {
    pub name: String,
    pub url: Option<String>,
}

impl From<ai_chart::ViewSource> for ViewSource {
    fn from(source: ai_chart::ViewSource) -> Self {
        Self {
            name: source.name,
            url: source.url,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ChartSeries {
    pub name: String,
    pub values: Vec<f64>,
}

impl From<ai_chart::Series> for ChartSeries {
    fn from(series: ai_chart::Series) -> Self {
        Self {
            name: series.name,
            values: series.values,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ViewStat {
    pub label: String,
    pub value: String,
    pub change: Option<String>,
}

impl From<ai_chart::Stat> for ViewStat {
    fn from(stat: ai_chart::Stat) -> Self {
        Self {
            label: stat.label,
            value: stat.value,
            change: stat.change,
        }
    }
}
