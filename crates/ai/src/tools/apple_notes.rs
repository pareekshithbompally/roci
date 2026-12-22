//! apple_notes: finds, reads, creates and updates notes in Apple Notes.

use std::time::Duration;

use futures::future::BoxFuture;
use roci_core::integrations::apple_notes::{NoteWrite, NotesWriter};
use roci_core::meetings::MeetingId;
use roci_core::meetings::records::find_meeting;
use roci_core::store::Store;
use serde_json::{Value, json};

use super::knowledge::find::take_passage;
use super::{
    AgentTool, AppleApp, AppleResult, Args, FoundNote, MAX_CITATION_EXCERPT_CHARS, ToolContext, ToolResult, access_off,
    core_error, fail, fail_apple, list_query_words, meeting_not_found, ok_apple, rank_by_words, take_chars,
};
use crate::Result;

pub const APPLE_NOTES_TOOL: &str = "apple_notes";

const ACTIONS: [&str; 4] = ["find", "read", "create", "update"];
/// Most notes a find returns.
const MAX_FOUND: usize = 8;
/// The first call can wait for the user to answer macOS's permission prompt.
pub(super) const PERMISSION_TIMEOUT: Duration = Duration::from_secs(120);

const DESCRIPTION: &str = "Apple Notes on the user's Mac. create: when the user asks to write, save or send something to Notes; give `title` and the whole note as Markdown in `markdown` (headings, lists, tables, bold, links), or only `meeting_id` for a meeting's full note (summary and transcript). update: replace a note you created, with its full new content. find: search their notes by words. read: one note in full. It is saved at once, and the chat shows the saved note: confirm in a few words, don't repeat it. Not for notes taken in a meeting: those are read with the meeting.";

/// Whether a call would change a note.
pub fn is_note_write(args: &Value) -> bool {
    !matches!(args["action"].as_str(), Some("find" | "read"))
}

/// The tool for one chat.
pub struct AppleNotesTool {
    notes: NotesWriter,
    store: Store,
}

impl AppleNotesTool {
    pub fn new(notes: NotesWriter, store: Store) -> Self {
        Self { notes, store }
    }
}

/// The call, checked.
struct Input {
    query: Option<String>,
    note_id: Option<String>,
    title: Option<String>,
    markdown: Option<String>,
    meeting_id: Option<String>,
    new_note: bool,
}

impl AgentTool for AppleNotesTool {
    fn name(&self) -> &str {
        APPLE_NOTES_TOOL
    }

    fn description(&self) -> String {
        DESCRIPTION.into()
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "action": { "type": "string", "enum": ACTIONS },
                "query": { "type": "string", "minLength": 1, "description": "find: words to look for." },
                "note_id": { "type": "string", "minLength": 1, "description": "read / update: copied exactly from an earlier result." },
                "title": { "type": "string", "minLength": 1, "description": "create / update: a short title. Don't repeat it in markdown." },
                "markdown": { "type": "string", "minLength": 1, "description": "create / update: the whole note." },
                "meeting_id": { "type": "string", "minLength": 1, "description": "create: save this meeting's note instead of markdown. Copied exactly from roci_knowledge find in meetings." },
                "new_note": { "type": "boolean", "description": "create with meeting_id: true only when the user wants another note beside the one they edited." }
            },
            "required": ["action"]
        })
    }

    fn writes(&self) -> bool {
        true
    }

    fn timeout(&self) -> Option<Duration> {
        Some(PERMISSION_TIMEOUT)
    }

    fn deferred(&self) -> bool {
        true
    }

    fn execute<'a>(&'a self, args: Value, _context: &'a ToolContext) -> BoxFuture<'a, Result<ToolResult>> {
        Box::pin(async move {
            let mut args = Args::new(args);
            let action = args.require_choice("action", &ACTIONS);
            let input = Input {
                query: args.read_text("query", action == Some("find")),
                note_id: args.read_text("note_id", matches!(action, Some("read" | "update"))),
                title: args.read_text("title", false),
                markdown: args.read_text("markdown", action == Some("update")),
                meeting_id: args.read_id("meeting_id"),
                new_note: args.read_bool("new_note").unwrap_or(false),
            };
            if let Some(bad) = args.finish_args(APPLE_NOTES_TOOL) {
                return Ok(bad);
            }
            self.run(action.unwrap_or_default(), input)
                .await
                .map_err(|e| core_error(APPLE_NOTES_TOOL, e))
        })
    }
}

impl AppleNotesTool {
    async fn run(&self, action: &str, input: Input) -> roci_core::Result<ToolResult> {
        if !self.notes.request_access().await? {
            return Ok(access_off(AppleApp::Notes));
        }
        match action {
            "find" => self.find(&input.query.unwrap_or_default()).await,
            "read" => self.read(input.note_id.unwrap_or_default()).await,
            "update" => self.update(input).await,
            _ => self.create(input).await,
        }
    }

    async fn find(&self, query: &str) -> roci_core::Result<ToolResult> {
        let found = self.notes.list_notes().await?;
        let texts = found
            .into_iter()
            .map(|note| (format!("{}\n{}", note.title, note.text), note));
        let mut ranked = rank_by_words(texts.collect(), query, |(text, _)| text);
        ranked.truncate(MAX_FOUND);
        let mut lines = vec![format!("Found {} note(s).", ranked.len())];
        let mut notes = Vec::new();
        let words = list_query_words(query);
        for (text, note) in ranked {
            let passage = take_passage(&note.text, query);
            lines.push(format!("\n\"{}\"\nNote ID: {}\n{passage}", note.title, note.id));
            // The reply's sources show only the truly relevant notes, as for meetings.
            let text = text.to_lowercase();
            if words.iter().all(|word| text.contains(word.as_str())) {
                notes.push(FoundNote {
                    id: note.id,
                    title: note.title,
                    excerpt: take_chars(&passage, MAX_CITATION_EXCERPT_CHARS),
                });
            }
        }
        Ok(ok_apple(lines.join("\n"), AppleResult::NotesFound { notes }))
    }

    async fn read(&self, id: String) -> roci_core::Result<ToolResult> {
        let Some(note) = self.notes.read_note(id.clone()).await? else {
            return Ok(note_not_found(&id));
        };
        let content = format!("\"{}\"\n\n{}", note.title, note.text);
        let notes = vec![FoundNote {
            id: note.id,
            title: note.title,
            excerpt: take_chars(&note.text, MAX_CITATION_EXCERPT_CHARS),
        }];
        Ok(ok_apple(content, AppleResult::NotesFound { notes }))
    }

    async fn create(&self, input: Input) -> roci_core::Result<ToolResult> {
        if let Some(id) = input.meeting_id {
            return self.save_meeting(id, input.new_note).await;
        }
        let (Some(title), Some(markdown)) = (input.title, input.markdown) else {
            return Ok(fail("create needs title and markdown, or meeting_id."));
        };
        let written = self.notes.create_note(&title, &markdown).await?;
        Ok(describe_write(written, title))
    }

    async fn save_meeting(&self, id: String, new_note: bool) -> roci_core::Result<ToolResult> {
        let wanted = MeetingId(id.clone());
        let found = self
            .store
            .read_blocking(move |conn| find_meeting(conn, &wanted))
            .await?;
        let Some(meeting) = found else {
            return Ok(meeting_not_found(&id));
        };
        let written = self.notes.save_meeting(&meeting, new_note).await?;
        Ok(describe_write(written, meeting.title))
    }

    async fn update(&self, input: Input) -> roci_core::Result<ToolResult> {
        let id = input.note_id.unwrap_or_default();
        let title = match input.title {
            Some(title) => title,
            None => match self.notes.read_note(id.clone()).await? {
                Some(note) => note.title,
                None => return Ok(note_not_found(&id)),
            },
        };
        let markdown = input.markdown.unwrap_or_default();
        Ok(match self.notes.update_note(&id, &title, &markdown).await? {
            Some(written) => describe_write(written, title),
            None => fail("Only notes you created can be updated; this one is the user's. Offer to create a new note."),
        })
    }
}

/// What the model is told of a write, with its card.
fn describe_write(written: NoteWrite, title: String) -> ToolResult {
    match written {
        NoteWrite::Saved { id } => ok_apple(
            format!("Saved to Apple Notes: \"{title}\". Note ID: {id}"),
            AppleResult::NoteSaved { id, title },
        ),
        NoteWrite::Edited { id } => fail_apple(
            format!(
                "Not saved: the user has edited \"{title}\" since, so it was left as it is. The chat offers them a new note; if they ask for it, use create (with new_note for a meeting)."
            ),
            AppleResult::NoteEdited { id, title },
        ),
        NoteWrite::Deleted => fail("Not saved: the user deleted that note. Use create to make a new one."),
    }
}

fn note_not_found(id: &str) -> ToolResult {
    fail(format!(
        "No note can be read with the ID \"{id}\" (deleted or locked?). Get note IDs from find."
    ))
}
