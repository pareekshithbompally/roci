//! The tools the agent calls, one file each; a failed call is a result the model reads, never an error.

pub mod apple_calendar;
pub mod apple_notes;
pub mod artifact;
pub mod audio;
pub mod chart;
pub mod held;
pub mod image;
pub mod knowledge;
pub mod memory;
pub mod people;
pub mod routine;
pub mod settings;
pub mod skill;
pub mod todo;
pub mod tool_search;

use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::future::BoxFuture;
use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use rig_core::message::ToolName;
use rig_core::tool::{ContextValue, DynamicTool, ToolErrorKind, ToolExecutionError, ToolOutput};
use roci_core::Error as CoreError;
use roci_core::integrations::calendar::{CalendarEvent, CalendarSource, EventDraft};
use roci_core::knowledge::EntityHit;
use roci_core::library::assets::{ARTIFACT_KIND, AUDIO_KIND, IMAGE_KIND};
use roci_core::meetings::todos::TodoWithReminder;
use roci_core::search::{Indexer, make_passage_key, make_passage_link};
use roci_core::sessions::SessionId;
use roci_core::store::Store;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{Error, Result};

// ── Limits ──

/// Maximum characters in a single tool result before truncation.
pub const MAX_TOOL_RESULT_CHARS: usize = 8_000;
/// Timeout for a single tool execution.
pub const TOOL_TIMEOUT: Duration = Duration::from_secs(30);
/// A search result's snippet, in characters (the model reads it to decide whether to read the whole item).
pub const MAX_SNIPPET_CHARS: usize = 200;
/// A citation's excerpt, in characters (shown on the answer's source card).
pub const MAX_CITATION_EXCERPT_CHARS: usize = 300;
/// Most of one meeting's transcript the model is sent, in characters: about 6k tokens, its opening and end when longer.
pub const MAX_TRANSCRIPT_FOR_LLM: u64 = 24_000;
/// Most of one document a read returns (its first pages); find in documents looks up the rest.
pub const MAX_DOCUMENT_FOR_LLM: usize = 12_000;
/// Most of one read's result: a transcript's budget with room for the meeting's other parts, so its own budgets decide.
pub const MAX_READ_CHARS: usize = MAX_TRANSCRIPT_FOR_LLM as usize + MAX_TOOL_RESULT_CHARS;
/// Most document passages one search cites: the best few.
pub const MAX_DOCUMENT_CITATIONS: usize = 5;

/// How the model shows where a fact from a document is: in the result that gives the links, so nothing else carries it.
pub const LINK_RULE: &str =
    "In your reply, right after each sentence that uses one of these facts, copy its link exactly:";
/// Most messages read reads back from a chat: its newest, about a transcript's budget at most.
pub const MAX_CHAT_MESSAGES_FOR_LLM: usize = 30;
/// The share of the model's window one tool result may take (a quarter), so a long read can't crowd out the reply.
const RESULT_WINDOW_SHARE: usize = 4;
/// Most to-dos find returns.
pub const MAX_TODOS_FOR_LLM: usize = 50;

/// What the model is told a long result was cut at.
const TRUNCATED: &str = "\n\n[Result truncated. Ask for specific sections if you need more detail.]";

// ── Results ──

/// What one tool call returned: the text the model reads, whether it is an error, and what only the app shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ToolResult {
    /// The id of the call this result answers.
    pub call_id: String,
    /// The text the model reads.
    pub content: String,
    /// The content is an error message.
    pub is_error: bool,
    /// For the app only; never sent to the model.
    pub meta: ToolResultMeta,
}

/// What a tool result carries for the app only.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ToolResultMeta {
    pub tool_name: String,
    pub execution_ms: u64,
    pub result_count: Option<usize>,
    /// Citation cards: the meetings a roci_knowledge call drew on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub citations: Vec<MeetingCitation>,
    /// Citation rows: the document passages a roci_knowledge call drew on, each with its page.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub document_citations: Vec<DocumentCitation>,
    /// The earlier chats a roci_knowledge call drew on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chat_citations: Vec<ChatCitation>,
    /// The people, organizations and projects a read was about or a find matched by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entity_citations: Vec<EntityHit>,
    /// The files the tool made (an image, audio), shown in the reply where it ran.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub media: Vec<ToolMedia>,
    /// A chart, figures or table roci_chart drew, shown in the reply where the tool ran.
    pub view: Option<chart::ResultView>,
    /// What an Apple app's tool did, shown as a card or the reply's sources.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apple: Option<AppleResult>,
    /// The write the tool proposed, shown as a card, with what the user made of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposed: Option<Box<ProposedWrite>>,
    /// The meetings a meeting find returned, listed in its row.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub meetings: Vec<MeetingRow>,
    /// The tools `tool_search` found, now sent to the model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub revealed_tools: Vec<String>,
    /// The call never ran: refused as a repeat or past the turn's call limit (not a failure).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub skipped: bool,
}

/// A meeting an answer drew on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MeetingCitation {
    pub meeting_id: String,
    pub meeting_title: String,
    /// When the meeting happened (Unix ms).
    pub meeting_at: i64,
    /// The best-scoring passage of the meeting.
    pub excerpt: String,
    pub score: f64,
}

/// A document passage an answer drew on: the document (by its app path), its page, the words.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct DocumentCitation {
    pub path: String,
    pub name: String,
    /// From 1; none for a text file.
    pub page: Option<i32>,
    pub excerpt: String,
    /// The words drawn on, to show them where they stand; none for a document read from its start, or a picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passage: Option<String>,
    pub score: f64,
}

impl DocumentCitation {
    /// What a link to it names it by.
    pub fn make_key(&self) -> String {
        make_passage_key(&self.path, self.page, self.passage.as_deref())
    }

    /// The link the model puts after a fact it takes from here.
    pub fn make_link(&self) -> String {
        make_passage_link(&self.name, self.page, &self.make_key())
    }

    /// How the model links a fact to this document, read whole: to its page where it has pages.
    pub fn describe_links(&self, page_count: usize) -> String {
        let (link, which) = if page_count > 1 {
            let key = format!("{}.1", self.make_key());
            (
                make_passage_link(&self.name, Some(1), &key),
                ", with that page's number in place of both 1s",
            )
        } else {
            (self.make_link(), "")
        };
        format!("{LINK_RULE} {link}{which}.")
    }
}

/// An earlier chat an answer drew on: the chat, its title, the words that matched.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ChatCitation {
    pub chat_id: String,
    pub chat_title: String,
    pub excerpt: String,
    pub score: f64,
}

/// One meeting a find returned, as its row lists it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MeetingRow {
    pub id: String,
    pub title: String,
    /// When it was, as the model read it.
    pub date: String,
    /// The passage that matched, for a search.
    pub snippet: Option<String>,
}

/// An Apple app a tool works in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppleApp {
    Notes,
    Calendar,
}

/// What a tool did in an Apple app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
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
    NotesFound {
        notes: Vec<FoundNote>,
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

/// A note an answer drew on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct FoundNote {
    pub id: String,
    pub title: String,
    pub excerpt: String,
}

/// What kind of file a tool made: an image, audio or an artifact, each kept as an asset of its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Image,
    Audio,
    Artifact,
}

impl MediaKind {
    /// Its asset kind, the row's `kind`.
    pub fn asset_kind(self) -> &'static str {
        match self {
            MediaKind::Image => IMAGE_KIND,
            MediaKind::Audio => AUDIO_KIND,
            MediaKind::Artifact => ARTIFACT_KIND,
        }
    }
}

/// A file a tool made, kept in the app's files (its app path is its asset's key) and shown where the tool ran.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ToolMedia {
    pub kind: MediaKind,
    /// Its app path (`assets/…`).
    pub path: String,
    pub media_type: String,
    /// What it shows or says, for VoiceOver and its tooltip.
    pub alt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_seconds: Option<f64>,
    /// Its file is gone (Storage's keep period took it) though the chat remains; set when the chat is read, never stored.
    #[serde(default, skip_serializing)]
    pub removed: bool,
}

impl ToolResultMeta {
    /// A stored result's meta; one saved before `media` carried its one `image` gets it as its media.
    pub fn read_stored(meta: &Value) -> Option<Self> {
        let mut read: Self = serde_json::from_value(meta.clone()).ok()?;
        if read.media.is_empty()
            && let Some(image) = meta.get("image").filter(|image| image.is_object())
        {
            let text = |key: &str| image.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
            read.media.push(ToolMedia {
                kind: MediaKind::Image,
                path: text("path"),
                media_type: text("media_type"),
                alt: text("alt"),
                duration_seconds: None,
                removed: false,
            });
        }
        Some(read)
    }
}

/// A successful result; the bridge fills in the call id, the tool's name and timing.
pub fn ok(content: impl Into<String>, meta: ToolResultMeta) -> ToolResult {
    ToolResult {
        content: content.into(),
        meta,
        ..ToolResult::default()
    }
}

/// A successful result with only a count for the app.
pub fn ok_counted(content: impl Into<String>, result_count: usize) -> ToolResult {
    ok(
        content,
        ToolResultMeta {
            result_count: Some(result_count),
            ..ToolResultMeta::default()
        },
    )
}

/// A failure the model should act on: say what was wrong and what to call instead.
pub fn fail(content: impl Into<String>) -> ToolResult {
    ToolResult {
        content: content.into(),
        is_error: true,
        ..ToolResult::default()
    }
}

/// A result with what an Apple app's tool did.
pub(crate) fn ok_apple(content: impl Into<String>, apple: AppleResult) -> ToolResult {
    ok(
        content,
        ToolResultMeta {
            apple: Some(apple),
            ..ToolResultMeta::default()
        },
    )
}

/// A failure an Apple app's card explains.
pub(crate) fn fail_apple(content: impl Into<String>, apple: AppleResult) -> ToolResult {
    ToolResult {
        is_error: true,
        ..ok_apple(content, apple)
    }
}

/// The failure when macOS doesn't let Roci use `app`; its card opens System Settings.
pub(crate) fn access_off(app: AppleApp) -> ToolResult {
    fail_apple(
        "macOS doesn't allow this yet, so nothing was read or changed. The chat shows the user a button to allow it in System Settings; say only that access is off.",
        AppleResult::AccessOff { app },
    )
}

// ── Approval ──

/// What a write a tool proposes asks for: a to-do, memory, calendar or settings change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Proposal {
    Todo(todo::TodoChange),
    Memory(memory::MemoryChange),
    Entity(Box<people::change::EntityChange>),
    /// Several changes to People, approved together.
    Entities {
        changes: Vec<people::change::EntityChange>,
    },
    Event(EventDraft),
    Settings(settings::SettingsChange),
    Skill(skill::SkillChange),
    Routine(Box<routine::RoutineChange>),
    /// A call a routine's run may not make by itself.
    Call(held::HeldCall),
}

impl Proposal {
    /// The change in one line, as the model reads it.
    fn describe(&self) -> String {
        match self {
            Self::Todo(change) => todo::describe_todo_change(change),
            Self::Memory(change) => format!("{} memory \"{}\"", change.action.as_str(), change.text),
            Self::Entity(change) => people::change::describe_entity_change(change),
            Self::Entities { changes } => people::change::describe_entity_changes(changes),
            Self::Event(draft) => apple_calendar::describe_event_draft(draft),
            Self::Settings(change) => settings::describe_settings_change(change),
            Self::Skill(change) => skill::describe_skill_change(change),
            Self::Routine(change) => routine::describe_routine_change(change),
            Self::Call(call) => held::describe_held_call(call),
        }
    }

    /// The same change with the words the user gave it.
    #[must_use]
    pub fn with_text(mut self, words: String) -> Self {
        match &mut self {
            Self::Todo(change) => change.text = words,
            Self::Memory(change) => change.text = words,
            Self::Event(draft) => draft.title = words,
            Self::Entity(_)
            | Self::Entities { .. }
            | Self::Settings(_)
            | Self::Skill(_)
            | Self::Routine(_)
            | Self::Call(_) => {}
        }
        self
    }
}

/// A write a tool proposed and what became of it, kept in its call's result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ProposedWrite {
    pub proposal: Proposal,
    pub decision: Decision,
}

impl ProposedWrite {
    /// What the model reads of it.
    pub fn describe(&self) -> String {
        let change = self.proposal.describe();
        match self.decision {
            Decision::Proposed => {
                format!("Proposed: {change}.\nThe user decides on its card in the chat; it is not saved until they do.")
            }
            Decision::Committed => format!("Done: {change}."),
            Decision::Declined => format!("Declined: {change}. The user said no."),
            Decision::Undone => format!("Undone by the user after it was saved: {change}."),
        }
    }
}

/// What became of a proposed write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    /// Shown to the user, who decides later (chat's card); nothing is saved until they approve.
    Proposed,
    /// Saved.
    Committed,
    /// The user said no.
    Declined,
    /// Saved, then put back by the user.
    Undone,
}

/// Who confirms a write a tool proposes.
pub trait Approval: Send + Sync {
    fn ask<'a>(&'a self, proposal: &'a Proposal) -> BoxFuture<'a, Result<Decision>>;

    /// The memory this reply suggested already, if any (at most one per reply).
    fn suggested_memory(&self) -> Option<String> {
        None
    }

    /// Whether the user declined this memory already (compared without case).
    fn declined_memory(&self, _text: &str) -> bool {
        false
    }
}

/// Hands a change to whoever confirms it: proposed on a card in chat, saved at once for an MCP agent.
pub(crate) async fn submit_proposal(proposal: Proposal, context: &ToolContext) -> Result<ToolResult> {
    let decision = context.approval.ask(&proposal).await?;
    let write = ProposedWrite { proposal, decision };
    Ok(ok(
        write.describe(),
        ToolResultMeta {
            proposed: Some(Box::new(write)),
            ..ToolResultMeta::default()
        },
    ))
}

/// Schedules a to-do's reminder: the app's notifications. Without one, a committed to-do keeps no reminder.
pub trait ScheduleReminder: Send + Sync {
    fn schedule_reminder<'a>(&'a self, change: &'a todo::TodoChange, todo_id: &'a str) -> BoxFuture<'a, Result<()>>;
    /// Takes a to-do's reminder away; none is fine.
    fn cancel_reminder<'a>(&'a self, todo_id: &'a str) -> BoxFuture<'a, Result<()>>;
}

/// Saves a proposed write.
pub async fn commit_proposal(
    proposal: &Proposal,
    store: &Store,
    reminders: Option<&dyn ScheduleReminder>,
    calendar: Option<&Arc<dyn CalendarSource>>,
) -> Result<()> {
    match proposal {
        Proposal::Todo(change) => todo::commit_todo_change(store, change, reminders).await,
        Proposal::Memory(change) => memory::commit_memory_change(store, change).await,
        Proposal::Entity(change) => people::change::commit_entity_change(store, change).await,
        Proposal::Event(draft) => {
            let calendar = calendar.ok_or_else(|| roci_core::Error::Unavailable("no calendar here".into()))?;
            apple_calendar::commit_event(calendar, draft).await
        }
        Proposal::Skill(change) => match skill::commit_skill_change(store, change).await? {
            Some(problem) => Err(roci_core::Error::InvalidInput(problem).into()),
            None => Ok(()),
        },
        Proposal::Entities { .. } | Proposal::Settings(_) | Proposal::Routine(_) | Proposal::Call(_) => {
            Err(roci_core::Error::Unavailable("this is carried out in the app".into()).into())
        }
    }
}

/// Commits every proposal at once, through the same writes the chat's cards use: for an MCP agent.
#[derive(Clone)]
pub struct CommitAtOnce {
    pub store: Store,
    pub reminders: Option<Arc<dyn ScheduleReminder>>,
}

impl Approval for CommitAtOnce {
    fn ask<'a>(&'a self, proposal: &'a Proposal) -> BoxFuture<'a, Result<Decision>> {
        Box::pin(async move {
            // apple_calendar is chat only, so there is no calendar to save to.
            commit_proposal(proposal, &self.store, self.reminders.as_deref(), None).await?;
            Ok(Decision::Committed)
        })
    }
}

// ── Context ──

/// The meeting being recorded now: its transcript so far (the live store's).
pub trait LiveTranscript: Send + Sync {
    /// The transcript so far of `meeting_id`, when it is the one recording; none otherwise.
    fn running_transcript(&self, meeting_id: &str) -> Option<String>;
}

/// What the tools read: the database as it is now (never a copy the chat was handed), and its search index.
#[derive(Clone)]
pub struct ToolData {
    pub store: Store,
    pub indexer: Indexer,
    /// The meeting being recorded now, when one is.
    pub live: Option<Arc<dyn LiveTranscript>>,
    /// The app's display name, from the identity values (docs/adr/0012): some tool texts name the app.
    pub app_name: String,
}

/// Passed to every call: who confirms a write, and the chat the call is part of (none for an MCP agent's call).
#[derive(Clone)]
pub struct ToolContext {
    pub approval: Arc<dyn Approval>,
    pub session_id: Option<SessionId>,
    /// The calling model's window, when known: a result takes at most a share of it.
    pub context_tokens: Option<u64>,
}

// ── Tools ──

/// One tool the model can call.
pub trait AgentTool: Send + Sync {
    /// Unique, snake_case: what the model calls.
    fn name(&self) -> &str;
    /// What the model reads to pick the tool.
    fn description(&self) -> String;
    /// JSON Schema of the arguments, as the model is shown it.
    fn parameters(&self) -> Value;
    /// Runs the call. An `Err` is turned into an error result by the bridge.
    fn execute<'a>(&'a self, args: Value, context: &'a ToolContext) -> BoxFuture<'a, Result<ToolResult>>;
    /// The bridge's timeout; none when the tool bounds itself (MCP tools).
    fn timeout(&self) -> Option<Duration> {
        Some(TOOL_TIMEOUT)
    }
    /// The bridge's cut of long results; none when the tool bounds itself.
    fn max_result_chars(&self) -> Option<usize> {
        Some(MAX_TOOL_RESULT_CHARS)
    }
    /// The MCP server it came from; none for built-ins.
    fn source(&self) -> Option<&str> {
        None
    }
    /// Changes the user's data: agents using the MCP server are told so (they ask before calling it).
    fn writes(&self) -> bool {
        false
    }
    /// Sent to the model only once `tool_search` finds it (docs/adr/0014).
    fn deferred(&self) -> bool {
        false
    }
}

/// A collection of tools by unique name.
#[derive(Clone, Default)]
pub struct ToolRegistry {
    tools: Vec<Arc<dyn AgentTool>>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a tool; a second tool with a name already taken is refused.
    pub fn register_tool(&mut self, tool: Arc<dyn AgentTool>) -> Result<()> {
        if self.tools.iter().any(|t| t.name() == tool.name()) {
            return Err(Error::InvalidInput(format!("Duplicate tool name: \"{}\"", tool.name())));
        }
        self.tools.push(tool);
        Ok(())
    }

    /// Every registered tool, in the order registered.
    pub fn list_tools(&self) -> &[Arc<dyn AgentTool>] {
        &self.tools
    }

    /// Every registered tool's name.
    pub fn list_tool_names(&self) -> Vec<String> {
        self.tools.iter().map(|t| t.name().to_owned()).collect()
    }

    /// The tool called `name`.
    pub fn get_tool(&self, name: &str) -> Option<&Arc<dyn AgentTool>> {
        self.tools.iter().find(|t| t.name() == name)
    }

    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }
}

/// The built-in tools the MCP server publishes: roci_knowledge and roci_todo. The rest are chat only and built per chat.
pub fn build_builtin_registry(data: &ToolData) -> Result<ToolRegistry> {
    let mut registry = build_lookup_registry(data)?;
    registry.register_tool(Arc::new(todo::TodoTool::new(data.clone())))?;
    Ok(registry)
}

/// roci_knowledge: what looks things up in the app.
pub fn build_lookup_registry(data: &ToolData) -> Result<ToolRegistry> {
    let mut registry = ToolRegistry::new();
    registry.register_tool(Arc::new(knowledge::KnowledgeTool::new(data.clone())))?;
    Ok(registry)
}

// ── The bridge ──

/// The first `max` characters of `text`.
pub(crate) fn take_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

fn truncate(mut result: ToolResult, max_chars: Option<usize>) -> ToolResult {
    let Some(max) = max_chars else { return result };
    if result.content.chars().count() <= max {
        return result;
    }
    result.content = format!("{}{TRUNCATED}", take_chars(&result.content, max));
    result
}

/// The tool's own limit, lowered to a share of the model's window when that is smaller.
fn fit_result_limit(max: Option<usize>, context_tokens: Option<u64>) -> Option<usize> {
    let share = context_tokens
        .and_then(|tokens| usize::try_from(tokens).ok())
        .filter(|tokens| *tokens > 0)
        .map(|tokens| tokens * crate::agent::context_fit::CHARS_PER_TOKEN / RESULT_WINDOW_SHARE);
    match (max, share) {
        (Some(max), Some(share)) => Some(max.min(share)),
        (max, share) => max.or(share),
    }
}

/// Runs one tool with its limits; never fails. Chat and the MCP server share it.
pub async fn run_tool(tool: &dyn AgentTool, args: Value, context: &ToolContext, call_id: &str) -> ToolResult {
    let start = Instant::now();
    let name = tool.name().to_owned();
    let work = tool.execute(args, context);
    let outcome = match tool.timeout() {
        None => work.await,
        Some(limit) => match tokio::time::timeout(limit, work).await {
            Ok(outcome) => outcome,
            Err(_) => Err(Error::Tool {
                tool: name.clone(),
                message: format!("Tool \"{name}\" timed out after {}s", limit.as_secs_f64()),
            }),
        },
    };
    let execution_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
    match outcome {
        Ok(raw) => {
            let mut result = truncate(raw, fit_result_limit(tool.max_result_chars(), context.context_tokens));
            result.call_id = call_id.to_owned();
            result.meta.tool_name = name;
            result.meta.execution_ms = execution_ms;
            result
        }
        Err(error) => {
            let message = match &error {
                Error::Tool { message, .. } => message.clone(),
                other => other.to_string(),
            };
            tracing::error!("{name} failed: {error}");
            ToolResult {
                call_id: call_id.to_owned(),
                content: format!("Error executing {name}: {message}"),
                is_error: true,
                meta: ToolResultMeta {
                    tool_name: name,
                    execution_ms,
                    ..ToolResultMeta::default()
                },
            }
        }
    }
}

/// A call's whole result, published with it for the agent hook (the model reads only its text).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallRecord(pub ToolResult);

impl ContextValue for ToolCallRecord {
    const KEY: &'static str = "tool_result";
}

fn call_tool<'a>(
    tool: Arc<dyn AgentTool>,
    context: ToolContext,
    rig_context: &'a mut rig_core::tool::ToolContext,
    args: Value,
) -> rig_core::wasm_compat::WasmBoxedFuture<'a, std::result::Result<ToolOutput, ToolExecutionError>> {
    Box::pin(async move {
        let result = run_tool(tool.as_ref(), args, &context, "").await;
        let content = result.content.clone();
        let is_error = result.is_error;
        if let Err(error) = rig_context.insert_result(ToolCallRecord(result)) {
            tracing::warn!("tool result not published: {error}");
        }
        // A failed call goes back as an error, so providers that mark one (Anthropic's is_error) do.
        if is_error {
            Err(ToolExecutionError::new(ToolErrorKind::Other, content))
        } else {
            Ok(ToolOutput::text(content))
        }
    })
}

/// The tool as Rig runs it: the bridge's limits, the whole result published for the hook, the model given only its text.
pub fn to_rig_tool(tool: Arc<dyn AgentTool>, context: ToolContext) -> Result<DynamicTool> {
    let name = ToolName::new(tool.name()).map_err(|_| Error::InvalidInput("A tool needs a name".into()))?;
    let description = tool.description();
    let parameters = tool.parameters();
    Ok(DynamicTool::new_with_context(
        name,
        description,
        parameters,
        move |rig_context: &mut rig_core::tool::ToolContext, args: Value| {
            call_tool(Arc::clone(&tool), context.clone(), rig_context, args)
        },
    ))
}

/// Tokens `tool` takes in each request, estimated: its name, description and argument schema, as the model is sent them.
pub fn estimate_tool_tokens(tool: &dyn AgentTool) -> usize {
    estimate_schema_tokens(tool.name(), &tool.description(), &tool.parameters())
}

/// Tokens a tool's name, description and argument schema take, estimated.
pub fn estimate_schema_tokens(name: &str, description: &str, parameters: &Value) -> usize {
    let chars = name.chars().count() + description.chars().count() + parameters.to_string().chars().count();
    chars.div_ceil(crate::agent::context_fit::CHARS_PER_TOKEN)
}

// ── Arguments ──

/// A call's arguments as a tool reads them: models often send null or "" for an argument they mean to leave out.
pub struct Args {
    values: Map<String, Value>,
    problems: Vec<String>,
}

impl Args {
    pub fn new(raw: Value) -> Self {
        let values = match raw {
            Value::Object(map) => map
                .into_iter()
                .filter(|(_, v)| !v.is_null() && v.as_str() != Some(""))
                .collect(),
            _ => Map::new(),
        };
        Self {
            values,
            problems: Vec::new(),
        }
    }

    /// Notes what is wrong with `field`.
    pub fn add_problem(&mut self, field: &str, message: impl Into<String>) {
        let message = message.into();
        self.problems.push(if field.is_empty() {
            format!("✖ {message}")
        } else {
            format!("✖ {message}\n  → at {field}")
        });
    }

    /// Takes over what was wrong with `part`, the arguments nested at `field`.
    pub fn add_problems_of(&mut self, field: &str, part: Self) {
        let problems = part.problems.into_iter().map(|problem| format!("{field}: {problem}"));
        self.problems.extend(problems);
    }

    /// The raw value of `field`, when given.
    pub fn get_value(&self, field: &str) -> Option<&Value> {
        self.values.get(field)
    }

    /// Free text: trimmed, at least one character.
    pub fn read_text(&mut self, field: &str, required: bool) -> Option<String> {
        match self.values.get(field).cloned() {
            None if required => {
                self.add_problem(field, "Invalid input: expected string, received undefined");
                None
            }
            None => None,
            Some(Value::String(s)) => {
                let trimmed = s.trim().to_owned();
                if trimmed.is_empty() {
                    self.add_problem(field, "Too small: expected string to have >=1 characters");
                    None
                } else {
                    Some(trimmed)
                }
            }
            Some(_) => {
                self.add_problem(field, "Invalid input: expected string");
                None
            }
        }
    }

    /// Free text of at most `max` characters.
    pub fn read_text_max(&mut self, field: &str, max: usize) -> Option<String> {
        let text = self.read_text(field, false)?;
        if text.chars().count() > max {
            self.add_problem(field, format!("Too big: expected string to have <={max} characters"));
            return None;
        }
        Some(text)
    }

    /// One of `options`, else `default`.
    pub fn read_choice(
        &mut self,
        field: &str,
        options: &[&'static str],
        default: Option<&'static str>,
    ) -> Option<&'static str> {
        let Some(value) = self.values.get(field).cloned() else {
            return default;
        };
        let found = value.as_str().and_then(|s| options.iter().find(|o| **o == s).copied());
        if found.is_none() {
            let listed = options.iter().map(|o| format!("\"{o}\"")).collect::<Vec<_>>().join("|");
            self.add_problem(field, format!("Invalid option: expected one of {listed}"));
        }
        found
    }

    /// Any of `options`, as a list; empty when not given.
    pub fn read_choices(&mut self, field: &str, options: &[&'static str]) -> Vec<&'static str> {
        let Some(value) = self.values.get(field).cloned() else {
            return Vec::new();
        };
        let find = |v: &Value| options.iter().find(|o| v.as_str() == Some(**o)).copied();
        let found: Option<Vec<_>> = value.as_array().and_then(|list| list.iter().map(find).collect());
        found.unwrap_or_else(|| {
            self.add_problem(field, format!("Give a list of any of: {}", options.join(", ")));
            Vec::new()
        })
    }

    /// One of `options`, which the call must give.
    pub fn require_choice(&mut self, field: &str, options: &[&'static str]) -> Option<&'static str> {
        if !self.values.contains_key(field) {
            let listed = options.iter().map(|o| format!("\"{o}\"")).collect::<Vec<_>>().join("|");
            self.add_problem(field, format!("Invalid option: expected one of {listed}"));
            return None;
        }
        self.read_choice(field, options, None)
    }

    /// A calendar day, `2026-04-15`.
    pub fn read_day(&mut self, field: &str) -> Option<String> {
        let value = self.values.get(field)?.clone();
        match value.as_str().filter(|v| parse_day(v).is_some()) {
            Some(v) => Some(v.to_owned()),
            None => {
                self.add_problem(field, "Use a date like 2026-04-15 (YYYY-MM-DD).");
                None
            }
        }
    }

    /// A wall-clock time on this device, `2026-04-15T09:00`, no time zone.
    pub fn read_local_date_time(&mut self, field: &str) -> Option<String> {
        let value = self.values.get(field)?.clone();
        match value.as_str().filter(|v| parse_local_date_time(v).is_some()) {
            Some(v) => Some(v.to_owned()),
            None => {
                self.add_problem(
                    field,
                    "Use a local date and time like 2026-04-15T09:00 (YYYY-MM-DDTHH:MM), without a time zone.",
                );
                None
            }
        }
    }

    /// A whole number in `min..=max`, sent as a number or as text.
    pub fn read_int(&mut self, field: &str, min: i64, max: i64) -> Option<i64> {
        let value = self.values.get(field)?.clone();
        let number = match &value {
            Value::Number(n) => n.as_f64(),
            Value::String(s) => s.trim().parse::<f64>().ok(),
            _ => None,
        };
        let Some(number) = number else {
            self.add_problem(field, "Invalid input: expected number");
            return None;
        };
        if number.fract() != 0.0 {
            self.add_problem(field, "Invalid input: expected int, received number");
            return None;
        }
        // A whole f64 within these bounds converts exactly.
        #[allow(clippy::cast_possible_truncation)]
        let whole = number as i64;
        if whole < min {
            self.add_problem(field, format!("Too small: expected number to be >={min}"));
            return None;
        }
        if whole > max {
            self.add_problem(field, format!("Too big: expected number to be <={max}"));
            return None;
        }
        Some(whole)
    }

    pub fn read_bool(&mut self, field: &str) -> Option<bool> {
        let value = self.values.get(field)?.clone();
        match value {
            Value::Bool(b) => Some(b),
            _ => {
                self.add_problem(field, "Invalid input: expected boolean");
                None
            }
        }
    }

    /// An id the model copies from another tool's result: trimmed, not empty.
    pub fn read_id(&mut self, field: &str) -> Option<String> {
        self.read_text(field, false)
    }

    /// Whether every read so far was right.
    pub fn has_problems(&self) -> bool {
        !self.problems.is_empty()
    }

    /// The error result for a bad call to `tool`, or none when every argument was right.
    pub fn finish_args(self, tool: &str) -> Option<ToolResult> {
        if self.problems.is_empty() {
            return None;
        }
        Some(fail(format!(
            "Invalid arguments for {tool}:\n{}\nFix them and call {tool} again.",
            self.problems.join("\n")
        )))
    }
}

// ── Dates ──

/// `YYYY-MM-DD` as a real calendar day.
pub fn parse_day(text: &str) -> Option<Date> {
    let b = text.as_bytes();
    let shape = b.len() == 10
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            _ => c.is_ascii_digit(),
        });
    if !shape {
        return None;
    }
    text.parse::<Date>().ok()
}

/// `YYYY-MM-DDTHH:MM` (or `:SS`) as a real wall-clock time, no zone.
pub fn parse_local_date_time(text: &str) -> Option<DateTime> {
    let b = text.as_bytes();
    let shape = (b.len() == 16 || b.len() == 19)
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b'T',
            13 | 16 => *c == b':',
            _ => c.is_ascii_digit(),
        });
    if !shape {
        return None;
    }
    text.parse::<DateTime>().ok()
}

/// Unix ms of a local wall-clock time here.
pub fn local_ms(at: DateTime) -> Option<i64> {
    at.to_zoned_datetime(TimeZone::system())
        .ok()
        .map(|z| z.timestamp().as_millisecond())
}

/// Whether a local date and time (as `read_local_date_time` takes it) is already past here.
pub fn is_past(local: &str) -> bool {
    parse_local_date_time(local)
        .and_then(local_ms)
        .is_some_and(|at| at <= roci_core::now_ms())
}

/// `Wed, Nov 18, 2026`: unambiguous for models, with the weekday for "last Tuesday".
pub fn format_tool_date(ms: i64) -> String {
    jiff::Timestamp::from_millisecond(ms)
        .map(|t| {
            t.to_zoned_datetime(TimeZone::system())
                .strftime("%a, %b %-d, %Y")
                .to_string()
        })
        .unwrap_or_default()
}

/// `2026-11-18T09:00`, the time `ms` reads here: the same form the tools take.
pub fn format_local_date_time(ms: i64) -> String {
    jiff::Timestamp::from_millisecond(ms)
        .map(|t| {
            t.to_zoned_datetime(TimeZone::system())
                .strftime("%Y-%m-%dT%H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

/// Local midnight of a `YYYY-MM-DD` day, `days` later (Unix ms).
pub fn start_of_day_ms(day: &str, days: i64) -> Option<i64> {
    let date = parse_day(day)?.checked_add(jiff::Span::new().days(days)).ok()?;
    date.to_zoned_datetime(TimeZone::system())
        .ok()
        .map(|z| z.timestamp().as_millisecond())
}

// ── What the tools read ──

/// Words under this many letters match almost anything; they count only in a query made of nothing longer.
const MIN_QUERY_WORD_CHARS: usize = 3;

/// `query`'s words, lower-cased: its short words left out when it has longer ones.
fn list_query_words(query: &str) -> Vec<String> {
    let words = roci_core::search::split_query_words(query);
    let long: Vec<String> = words
        .iter()
        .filter(|w| w.chars().count() >= MIN_QUERY_WORD_CHARS)
        .cloned()
        .collect();
    if long.is_empty() { words } else { long }
}

/// The items whose text has at least one of `query`'s words, any case, those with the most first.
pub fn rank_by_words<T>(items: Vec<T>, query: &str, text_of: impl Fn(&T) -> &str) -> Vec<T> {
    let words = list_query_words(query);
    let mut scored: Vec<(usize, T)> = items
        .into_iter()
        .filter_map(|item| {
            let text = text_of(&item).to_lowercase();
            let score = words.iter().filter(|w| text.contains(w.as_str())).count();
            (score > 0).then_some((score, item))
        })
        .collect();
    scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    scored.into_iter().map(|(_, item)| item).collect()
}

pub fn meeting_not_found(id: &str) -> ToolResult {
    fail(format!(
        "No meeting has the ID \"{id}\". Get meeting IDs from roci_knowledge find in meetings."
    ))
}

pub fn todo_not_found(id: &str) -> ToolResult {
    fail(format!(
        "No to-do has the id \"{id}\". Get to-do ids from roci_knowledge find in todos."
    ))
}

/// `- [ ] Book flights — id: …`: the id roci_todo takes, and dates in the form it takes them.
pub fn format_todo_line(todo: &TodoWithReminder) -> String {
    let mut details = Vec::new();
    if let Some(due) = todo.due_date.as_deref().filter(|d| !d.is_empty()) {
        details.push(format!("due {}", take_chars(due, 10)));
    }
    if let Some(owner) = todo.owner.as_deref().filter(|o| !o.is_empty()) {
        details.push(format!("owner {owner}"));
    }
    if let Some(reminder) = &todo.reminder {
        details.push(format!("reminder {}", format_local_date_time(reminder.fire_at)));
    }
    let detail = if details.is_empty() {
        String::new()
    } else {
        format!(" ({})", details.join(", "))
    };
    let mark = if todo.completed { "x" } else { " " };
    format!("- [{mark}] {}{detail} — id: {}", todo.text, todo.id.as_str())
}

/// A document as a tool reads it: its name, its first pages within the budget, and whether anything was left out.
#[derive(Debug, Clone, PartialEq)]
pub struct DocumentReading {
    pub name: String,
    pub page_count: usize,
    pub text: String,
    pub cut: bool,
}

/// The pages that fit in `budget` characters, in order, the last one cut short when it alone runs over.
pub fn fit_pages(pages: &[String], budget: usize) -> (String, bool) {
    let mut sections: Vec<String> = Vec::new();
    let mut left = budget;
    for (i, page) in pages.iter().enumerate() {
        let section = if pages.len() > 1 {
            format!("### Page {}\n{}", i + 1, page.trim())
        } else {
            page.trim().to_owned()
        };
        let size = section.chars().count();
        if size > left {
            if sections.is_empty() {
                sections.push(take_chars(&section, left));
            }
            return (sections.join("\n\n"), true);
        }
        left -= size;
        sections.push(section);
    }
    (sections.join("\n\n"), false)
}

/// The document at `path` read for a tool (PDFKit's text for a PDF); none when it is gone or can't be read.
pub async fn read_document(indexer: &Indexer, path: &str) -> Option<DocumentReading> {
    match indexer.get_document_pages(path.to_owned()).await {
        Ok(document) => {
            let (text, cut) = fit_pages(&document.pages, MAX_DOCUMENT_FOR_LLM);
            Some(DocumentReading {
                name: document.name,
                page_count: document.pages.len(),
                text,
                cut,
            })
        }
        Err(error) => {
            tracing::warn!("Document not read: {path}: {error}");
            None
        }
    }
}

/// What a model is told when a document was read only in part.
pub fn more_of(path: &str) -> String {
    format!(
        "(Not all of it is shown: look things up in the rest with roci_knowledge find in documents, document \"{path}\".)"
    )
}

/// A core error as the model reads it.
pub(crate) fn core_error(tool: &str, error: CoreError) -> Error {
    Error::Tool {
        tool: tool.to_owned(),
        message: error.to_string(),
    }
}

#[cfg(test)]
pub(crate) mod testing {
    //! An in-memory store and an indexer over it with no embedding model (search matches words only).

    use std::path::PathBuf;
    use std::sync::Arc;

    use roci_core::events::Events;
    use roci_core::models::gpu::Priority;
    use roci_core::search::{Embedder, Indexer};
    use roci_core::secrets::Secrets;
    use roci_core::store::Store;

    use super::{Approval, Decision, Proposal, ToolContext, ToolData};
    use crate::Result;
    use futures::future::BoxFuture;
    use parking_lot::Mutex;
    use roci_core::sessions::SessionId;

    /// A tool as a connected app (MCP server) gives it: sent only once `tool_search` finds it.
    pub(crate) struct AppTool;

    impl AppTool {
        pub(crate) const NAME: &'static str = "linear_create_issue";
    }

    impl super::AgentTool for AppTool {
        fn name(&self) -> &str {
            Self::NAME
        }
        fn description(&self) -> String {
            "Create an issue in Linear from a title.".into()
        }
        fn parameters(&self) -> serde_json::Value {
            serde_json::json!({"type": "object", "properties": {"title": {"type": "string"}}, "required": ["title"]})
        }
        fn execute<'a>(
            &'a self,
            _args: serde_json::Value,
            _context: &'a ToolContext,
        ) -> BoxFuture<'a, Result<super::ToolResult>> {
            Box::pin(async { Ok(super::ok("Created.", super::ToolResultMeta::default())) })
        }
        fn source(&self) -> Option<&str> {
            Some("linear")
        }
        fn deferred(&self) -> bool {
            true
        }
    }

    struct NoEmbedder;

    impl Embedder for NoEmbedder {
        fn embed_passages(&self, _texts: &[String], _priority: Priority) -> roci_core::Result<Vec<Vec<f32>>> {
            Err(roci_core::Error::Unavailable("no embedding model in tests".into()))
        }

        fn is_installed(&self) -> bool {
            false
        }
    }

    pub(crate) fn open_test_data() -> ToolData {
        let app_data = std::env::temp_dir().join("ai-tools-tests");
        let paths = roci_core::Paths {
            database: app_data.join("test.db"),
            resources: app_data.join("resources"),
            logs: app_data.join("logs"),
            downloads: app_data.join("downloads"),
            llama_server: None,
            app_data: PathBuf::from(&app_data),
        };
        let events = Events::new();
        let receiver = events.subscribe_events();
        let store = Store::open_memory_store(paths, events, Secrets::from_key([7; 32])).unwrap();
        let indexer = Indexer::start_indexer(store.clone(), receiver, Arc::new(NoEmbedder), None, None);
        ToolData {
            store,
            indexer,
            live: None,
            app_name: "TestApp".to_string(),
        }
    }

    /// Records what it is asked and answers `decision`.
    pub(crate) struct RecordingApproval {
        pub decision: Decision,
        pub asked: Mutex<Vec<Proposal>>,
    }

    impl Approval for RecordingApproval {
        fn ask<'a>(&'a self, proposal: &'a Proposal) -> BoxFuture<'a, Result<Decision>> {
            self.asked.lock().push(proposal.clone());
            Box::pin(async move { Ok(self.decision) })
        }
    }

    pub(crate) fn chat_context() -> (ToolContext, Arc<RecordingApproval>) {
        let approval = Arc::new(RecordingApproval {
            decision: Decision::Proposed,
            asked: Mutex::new(Vec::new()),
        });
        let context = ToolContext {
            approval: approval.clone(),
            session_id: Some(SessionId("c1".into())),
            context_tokens: None,
        };
        (context, approval)
    }

    pub(crate) fn insert_meeting(store: &Store, id: &str, title: &str, created_at: i64) {
        let input = roci_core::meetings::records::MeetingCreateInput {
            id: roci_core::meetings::MeetingId(id.into()),
            title: title.into(),
            status: "ready".into(),
            input_source: None,
            recording_filename: None,
            calendar_event_id: None,
            calendar_meta: None,
            created_at: Some(created_at),
            transcript: None,
        };
        store
            .write_now(|conn| roci_core::meetings::records::create_meeting(conn, &input))
            .unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Probe;

    impl AgentTool for Probe {
        fn name(&self) -> &str {
            "probe"
        }
        fn description(&self) -> String {
            "test".into()
        }
        fn parameters(&self) -> Value {
            json!({"type": "object", "properties": {}})
        }
        fn execute<'a>(&'a self, args: Value, _context: &'a ToolContext) -> BoxFuture<'a, Result<ToolResult>> {
            Box::pin(async move {
                let mut args = Args::new(args);
                let text = args.read_text("text", true);
                let limit = args.read_int("limit", 1, 20).unwrap_or(5);
                args.read_day("due_date");
                args.read_local_date_time("reminder_at");
                if let Some(bad) = args.finish_args("probe") {
                    return Ok(bad);
                }
                match text.as_deref() {
                    Some("boom") => Err(Error::Provider("down".into())),
                    Some("slow") => {
                        tokio::time::sleep(Duration::from_secs(60)).await;
                        Ok(ok("late", ToolResultMeta::default()))
                    }
                    Some("long") => Ok(ok("x".repeat(9_000), ToolResultMeta::default())),
                    _ => Ok(ok(
                        json!({"text": text, "limit": limit}).to_string(),
                        ToolResultMeta::default(),
                    )),
                }
            })
        }
    }

    fn context() -> ToolContext {
        testing::chat_context().0
    }

    #[test]
    fn a_small_window_lowers_a_results_limit() {
        assert_eq!(fit_result_limit(Some(32_000), Some(8_000)), Some(6_000));
        assert_eq!(fit_result_limit(Some(8_000), Some(200_000)), Some(8_000));
        assert_eq!(fit_result_limit(Some(8_000), None), Some(8_000));
        assert_eq!(fit_result_limit(None, Some(8_000)), Some(6_000));
    }

    #[tokio::test]
    async fn parses_before_running_defaults_trimming_numbers_sent_as_text() {
        let out = run_tool(&Probe, json!({"text": "  Ship it ", "limit": "7"}), &context(), "c1").await;
        assert_eq!(out.content, r#"{"text":"Ship it","limit":7}"#);
        assert_eq!(out.call_id, "c1");
        assert_eq!(out.meta.tool_name, "probe");
        let out = run_tool(&Probe, json!({"text": "x"}), &context(), "c1").await;
        assert_eq!(out.content, r#"{"text":"x","limit":5}"#);
    }

    #[tokio::test]
    async fn treats_null_and_empty_as_left_out() {
        let out = run_tool(
            &Probe,
            json!({"text": "x", "due_date": "", "reminder_at": null}),
            &context(),
            "c",
        )
        .await;
        assert!(!out.is_error);
    }

    #[tokio::test]
    async fn answers_a_bad_call_with_what_to_fix_without_running() {
        let out = run_tool(&Probe, json!({"limit": 99, "due_date": "Friday"}), &context(), "c").await;
        assert!(out.is_error);
        assert!(out.content.starts_with("Invalid arguments for probe"));
        assert!(out.content.contains("text"));
        assert!(out.content.contains("YYYY-MM-DD"));
        assert!(out.content.ends_with("Fix them and call probe again."));
    }

    #[tokio::test]
    async fn never_fails_an_error_is_a_result() {
        let out = run_tool(&Probe, json!({"text": "boom"}), &context(), "c").await;
        assert!(out.is_error);
        assert_eq!(out.content, "Error executing probe: provider: down");
    }

    #[tokio::test(start_paused = true)]
    async fn times_out_after_thirty_seconds() {
        let out = run_tool(&Probe, json!({"text": "slow"}), &context(), "c").await;
        assert!(out.is_error);
        assert_eq!(out.content, "Error executing probe: Tool \"probe\" timed out after 30s");
    }

    #[tokio::test]
    async fn cuts_long_results_at_eight_thousand_characters() {
        let out = run_tool(&Probe, json!({"text": "long"}), &context(), "c").await;
        assert_eq!(out.content.len(), 8_000 + TRUNCATED.len());
        assert!(
            out.content
                .ends_with("Ask for specific sections if you need more detail.]")
        );
    }

    #[test]
    fn the_registry_refuses_a_duplicate_name() {
        let mut registry = ToolRegistry::new();
        registry.register_tool(Arc::new(Probe)).unwrap();
        assert!(registry.register_tool(Arc::new(Probe)).is_err());
        assert_eq!(registry.list_tool_names(), vec!["probe"]);
    }

    #[test]
    fn a_several_word_query_ranks_the_closest_entry_first() {
        let items = vec![
            "Book flights",
            "Send the Q3 report to finance",
            "Report the outage",
            "Plan offsite",
        ];
        let ranked = rank_by_words(items, "send q3 finance report", |t| t);
        assert_eq!(ranked, vec!["Send the Q3 report to finance", "Report the outage"]);
        // Short words count only when the query has nothing longer.
        assert!(rank_by_words(vec!["Book flights"], "to the finance", |t| t).is_empty());
        assert_eq!(rank_by_words(vec!["Q3 plan"], "q3", |t| t), vec!["Q3 plan"]);
    }

    #[tokio::test]
    async fn registers_in_order_and_each_registry_is_its_own() {
        let mut first = ToolRegistry::new();
        let mut second = ToolRegistry::new();
        let data = testing::open_test_data();
        first.register_tool(Arc::new(chart::ChartTool)).unwrap();
        first.register_tool(Arc::new(Probe)).unwrap();
        second
            .register_tool(Arc::new(knowledge::KnowledgeTool::new(data)))
            .unwrap();
        assert_eq!(first.list_tool_names(), vec![chart::CHART_TOOL, "probe"]);
        assert_eq!(second.list_tool_names(), vec![knowledge::KNOWLEDGE_TOOL]);
        assert!(ToolRegistry::new().list_tool_names().is_empty());
    }

    #[tokio::test]
    async fn tool_descriptions_work_together() {
        let registry = build_builtin_registry(&testing::open_test_data()).unwrap();
        let description = |name: &str| registry.get_tool(name).map(|t| t.description()).unwrap_or_default();
        let deferred = |name: &str| registry.get_tool(name).is_some_and(|t| t.deferred());
        // Every built-in tool is always sent; only connected apps' tools load through tool_search.
        assert!(registry.list_tools().iter().all(|t| !deferred(t.name())));
        assert!(description(todo::TODO_TOOL).contains("task"));
        // Every to-do change is confirmed the same way, scoped to chat (MCP agents read these too).
        assert!(
            description(todo::TODO_TOOL).contains(&crate::prompts::tool_results::make_confirmed_on_a_card("TestApp"))
        );
        assert!(description(todo::TODO_TOOL).contains("In TestApp's chat"));
        // find, then read only when the find did not answer.
        let knowledge = description(knowledge::KNOWLEDGE_TOOL);
        assert!(knowledge.contains("read one only when the snippets do not answer"));
        assert!(knowledge.contains("by the id find returned"));
        // It is for the user's own things, people and projects included; roci_todo names no tool it may not have.
        assert!(knowledge.contains("not for facts about the world"));
        assert!(knowledge.contains("people and projects"));
        assert!(!description(todo::TODO_TOOL).contains(memory::MEMORY_TOOL));
    }

    #[test]
    fn day_takes_real_calendar_days_only() {
        assert!(parse_day("2026-04-15").is_some());
        assert!(parse_day("2026-02-30").is_none());
        assert!(parse_day("2026-04-15T09:00").is_none());
    }

    #[test]
    fn local_date_time_takes_wall_clock_time_without_a_zone() {
        assert!(parse_local_date_time("2026-04-15T09:00").is_some());
        assert!(parse_local_date_time("2026-04-15T09:00:30").is_some());
        assert!(parse_local_date_time("2026-04-15T09:00Z").is_none());
        assert!(parse_local_date_time("2026-04-15").is_none());
    }

    #[test]
    fn is_past_compares_in_local_time() {
        assert!(is_past("2000-01-01T00:00"));
        assert!(!is_past("2999-01-01T00:00"));
    }

    #[test]
    fn dates_read_as_the_tools_take_them() {
        let ms = start_of_day_ms("2026-11-18", 0).unwrap();
        assert_eq!(format_tool_date(ms), "Wed, Nov 18, 2026");
        assert_eq!(format_local_date_time(ms + 9 * 3_600_000), "2026-11-18T09:00");
        assert_eq!(start_of_day_ms("2026-11-18", 1).unwrap() - ms, 86_400_000);
    }

    #[test]
    fn pages_fit_the_budget_the_first_cut_when_alone_too_long() {
        let pages = vec!["one".to_owned(), "two".to_owned()];
        assert_eq!(
            fit_pages(&pages, 100),
            ("### Page 1\none\n\n### Page 2\ntwo".to_owned(), false)
        );
        assert_eq!(fit_pages(&pages, 15), ("### Page 1\none".to_owned(), true));
        assert_eq!(fit_pages(&["abcdef".to_owned()], 3), ("abc".to_owned(), true));
    }

    #[test]
    fn tool_tokens_are_its_text_over_three() {
        let tokens = estimate_tool_tokens(&Probe);
        let chars = "probe".len() + "test".len() + json!({"type": "object", "properties": {}}).to_string().len();
        assert_eq!(tokens, chars.div_ceil(3));
    }
}
