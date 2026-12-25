//! roci_knowledge's find: the user's own meetings, chats, documents, to-dos, memories, or people and projects.

use crate::prompts::tool_results::{make_find_scopes, make_memory_off, make_unsearchable_document};
use std::collections::HashMap;

use roci_core::knowledge::{EntityHit, HeardName, find_entities, list_heard_names, list_meeting_entities};
use roci_core::library::assets::list_assets;
use roci_core::meetings::MeetingId;
use roci_core::meetings::records::find_meeting;
use roci_core::meetings::todos::{TodoWithReminder, list_meeting_todos, list_todos};
use roci_core::memories::{get_memory_graph, is_memory_on};
use roci_core::search::{
    FileHit, MatchReport, MatchStrength, SCORE_HIGH, SCORE_MEDIUM, SearchHit, assess_match, strip_header,
};
use roci_core::sessions::items::{Item, ItemFilter, ItemKind, list_items};
use serde_json::{Map, Value, json};

use super::KNOWLEDGE_TOOL;
use crate::Result;
use crate::tools::{
    Args, ChatCitation, DocumentCitation, LINK_RULE, MAX_CITATION_EXCERPT_CHARS, MAX_DOCUMENT_CITATIONS,
    MAX_SNIPPET_CHARS, MAX_TODOS_FOR_LLM, MeetingCitation, MeetingRow, ToolData, ToolResult, ToolResultMeta,
    core_error, format_todo_line, format_tool_date, meeting_not_found, more_of, ok, ok_counted, rank_by_words,
    read_document, start_of_day_ms, take_chars,
};

const SCOPES: [&str; 7] = [
    "meetings",
    "chats",
    "documents",
    "todos",
    "memories",
    "people_and_projects",
    "names_in_meetings",
];
const STATUSES: [&str; 3] = ["open", "done", "all"];

/// Default and most results: a search returns the best few, a list the newest.
const SEARCH_COUNT: (i64, i64) = (5, 20);
const LIST_COUNT: (i64, i64) = (10, 50);

/// A to-do not from a meeting is listed under this heading (the to-dos screen's name for them).
const GENERAL: &str = "General";
/// How many people and projects a search names beside its meetings.
const ENTITIES_SHOWN: usize = 5;
/// Passages whose meetings say which people and projects some words are about.
const ENTITY_PASSAGES: usize = 10;
/// How many matching passages a meeting search shows per meeting.
const PASSAGES_PER_MEETING: usize = 2;
/// A passage's length in characters: enough to hold the fact the search matched, around where it matched.
const PASSAGE_CHARS: usize = 600;
/// How far before the first matching word a passage starts.
const PASSAGE_LEAD_CHARS: usize = 120;

/// How well the passages match, for the model: strong names the terms they hold; partial what they lack, to be checked.
fn describe_match(report: &MatchReport) -> String {
    let quoted = |terms: &[String]| terms.iter().map(|t| format!("\"{t}\"")).collect::<Vec<_>>().join(", ");
    match report.strength {
        MatchStrength::Strong => format!("Match: strong (they hold {}).", quoted(&report.matched)),
        MatchStrength::Partial if report.missing.is_empty() => {
            "Match: partial: check that a passage states the answer before using it.".to_owned()
        }
        MatchStrength::Partial => format!(
            "Match: partial: no passage holds {}; check that one states the answer before using it.",
            quoted(&report.missing)
        ),
        MatchStrength::Weak => "Match: weak: these passages are only loosely related. Search with other words, or, if \
             none states the answer, say it isn't in the user's documents rather than guess."
            .to_owned(),
    }
}

/// The part of `text` a search result shows: `PASSAGE_CHARS` around the first word of `query` it contains.
pub(in crate::tools) fn take_passage(text: &str, query: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= PASSAGE_CHARS {
        return text.to_owned();
    }
    let lower: Vec<char> = chars.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    let first_hit = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() >= 3)
        .filter_map(|word| {
            let word: Vec<char> = word.to_lowercase().chars().collect();
            lower.windows(word.len()).position(|w| w == word.as_slice())
        })
        .min()
        .unwrap_or(0);
    let start = first_hit
        .saturating_sub(PASSAGE_LEAD_CHARS)
        .min(chars.len() - PASSAGE_CHARS);
    let end = start + PASSAGE_CHARS;
    let mut passage: String = chars[start..end].iter().collect();
    if start > 0 {
        passage.insert(0, '…');
    }
    if end < chars.len() {
        passage.push('…');
    }
    passage
}

/// The call, checked.
struct Input {
    scope: &'static str,
    query: Option<String>,
    from_date: Option<String>,
    to_date: Option<String>,
    status: &'static str,
    document: Option<String>,
    meeting_id: Option<String>,
    limit: Option<i64>,
}

impl Input {
    /// The count asked for, within what this kind of find returns.
    fn count(&self) -> usize {
        let (fallback, max) = if self.query.is_some() { SEARCH_COUNT } else { LIST_COUNT };
        usize::try_from(self.limit.unwrap_or(fallback).min(max)).unwrap_or(0)
    }
}

/// The find action: a search, or the newest, in one of the scopes.
pub struct KnowledgeFind {
    data: ToolData,
}

impl KnowledgeFind {
    pub fn new(data: ToolData) -> Self {
        Self { data }
    }
}

impl KnowledgeFind {
    /// The arguments find takes, as the model is shown them.
    pub(super) fn properties(&self) -> Map<String, Value> {
        let properties = json!({
            "in": {
                "type": "string",
                "enum": SCOPES,
                "description": make_find_scopes(&self.data.app_name)
            },
            "query": { "type": "string", "minLength": 1, "description": "find: words to look for: topics, names, keywords. Leave out to list the newest." },
            "from_date": { "type": "string", "description": "find in meetings: only those on or after this day, YYYY-MM-DD, for a search or a list." },
            "to_date": { "type": "string", "description": "find in meetings: only those on or before this day, YYYY-MM-DD, for a search or a list." },
            "status": { "type": "string", "enum": STATUSES, "default": "open", "description": "find in todos: open (not done yet), done, or all." },
            "document": { "type": "string", "minLength": 1, "description": "find in documents: search only this document (its document id, e.g. an attached file). Copy it exactly from the attached file's note or find in documents." },
            "meeting_id": { "type": "string", "minLength": 1, "description": "read: the meeting to read. find in todos: only this meeting's to-dos. find in meetings with a query: this meeting's passages that match (a long meeting, or the one being recorded). Copy it exactly from find in meetings." },
            "limit": { "type": "integer", "minimum": 1, "maximum": LIST_COUNT.1, "description": format!("find: how many to return: a search up to {}, a list up to {}.", SEARCH_COUNT.1, LIST_COUNT.1) }
        });
        properties.as_object().cloned().unwrap_or_default()
    }

    /// Runs a find from the call's arguments.
    pub(super) async fn run(&self, mut args: Args) -> Result<ToolResult> {
        let scope = args.require_choice("in", &SCOPES);
        let input = Input {
            query: args.read_text("query", false),
            from_date: args.read_day("from_date"),
            to_date: args.read_day("to_date"),
            status: args.read_choice("status", &STATUSES, Some("open")).unwrap_or("open"),
            document: args.read_id("document"),
            meeting_id: args.read_id("meeting_id"),
            limit: args.read_int("limit", 1, LIST_COUNT.1),
            scope: scope.unwrap_or("meetings"),
        };
        if let Some(bad) = args.finish_args(KNOWLEDGE_TOOL) {
            return Ok(bad);
        }
        match input.scope {
            "meetings" => self.find_meetings(&input).await,
            "chats" => self.find_chats(&input).await,
            "documents" => self.find_documents(&input).await,
            "todos" => self.find_todos(&input).await,
            "memories" => self.find_memories(input.query.as_deref()).await,
            "names_in_meetings" => self.find_heard_names(input.query.as_deref(), input.count()).await,
            _ => {
                self.find_people_and_projects(input.query.as_deref(), input.count())
                    .await
            }
        }
    }
}

fn confidence_of(score: f64) -> &'static str {
    if score >= SCORE_HIGH {
        "high"
    } else if score >= SCORE_MEDIUM {
        "medium"
    } else {
        "low"
    }
}

/// The meetings inside the input's dates (all when it has none).
fn make_meeting_filter(input: &Input) -> ItemFilter {
    ItemFilter {
        kind: Some(ItemKind::Meeting),
        since: input.from_date.as_deref().and_then(|d| start_of_day_ms(d, 0)),
        until: input.to_date.as_deref().and_then(|d| start_of_day_ms(d, 1)),
        ..ItemFilter::default()
    }
}

/// " from 2026-11-01 to 2026-11-30" when the input has dates, so a result says which range it covers; empty without.
fn describe_range(input: &Input) -> String {
    if input.from_date.is_none() && input.to_date.is_none() {
        return String::new();
    }
    format!(
        " from {} to {}",
        input.from_date.as_deref().unwrap_or("the first"),
        input.to_date.as_deref().unwrap_or("today")
    )
}

fn format_entity_lines(entities: &[EntityHit]) -> String {
    let lines: Vec<String> = entities
        .iter()
        .map(|e| {
            format!(
                "- {} ({}) — {} meeting(s) — id: {}",
                e.name,
                e.entity_type,
                e.meetings,
                e.id.as_str()
            )
        })
        .collect();
    lines.join("\n")
}

fn format_heard_line(name: &HeardName) -> String {
    format!(
        "- {} ({}) — {} meeting(s), {} open to-do(s) — last in \"{}\", {} — meeting id: {}",
        name.name,
        name.entity_type,
        name.meetings,
        name.open_todos,
        one_line(&name.last_meeting.title),
        format_tool_date(name.last_meeting.created_at),
        name.last_meeting.id.as_str()
    )
}

fn one_line(text: &str) -> String {
    text.replace('\n', " ")
}

impl KnowledgeFind {
    // ── Meetings ──

    /// Meetings: one meeting's matching passages, the meetings that match, or the newest.
    async fn find_meetings(&self, input: &Input) -> Result<ToolResult> {
        let Some(query) = &input.query else {
            return self.list_meetings(input).await;
        };
        match &input.meeting_id {
            Some(id) => self.search_within_meeting(id, query, input.count()).await,
            None => self.search_meetings(query, input).await,
        }
    }

    /// The meetings that match, best first; with dates, only meetings inside them.
    async fn search_meetings(&self, query: &str, input: &Input) -> Result<ToolResult> {
        let count = input.count();
        let range = describe_range(input);
        let within = if input.from_date.is_some() || input.to_date.is_some() {
            let ids = self.list_meeting_ids(input).await?;
            if ids.is_empty() {
                return Ok(ok_counted(format!("No meetings{range}."), 0));
            }
            Some(ids)
        } else {
            None
        };
        let results = self
            .data
            .indexer
            .search_meetings(
                query.to_owned(),
                count * PASSAGES_PER_MEETING,
                within,
                Some(PASSAGES_PER_MEETING),
            )
            .await
            .map_err(|e| core_error(KNOWLEDGE_TOOL, e))?;
        if results.is_empty() {
            return Ok(ok_counted(
                format!(
                    "No meetings{range} match that search. Try other words, or find meetings without a query to list them by date."
                ),
                0,
            ));
        }
        // One entry per meeting, in rank order, with its best passages: enough of the text to answer from.
        let mut order: Vec<&str> = Vec::new();
        let mut passages: HashMap<&str, Vec<&SearchHit>> = HashMap::new();
        for hit in &results {
            let id = hit.meeting_id.as_str();
            let held = passages.entry(id).or_default();
            if held.is_empty() {
                if order.len() == count {
                    continue;
                }
                order.push(id);
            }
            held.push(hit);
        }
        let hits: Vec<&SearchHit> = order.iter().filter_map(|id| passages[id].first().copied()).collect();
        let meetings: Vec<MeetingRow> = hits
            .iter()
            .map(|r| MeetingRow {
                id: r.meeting_id.clone(),
                title: r.meeting_title.clone(),
                date: format_tool_date(r.created_at),
                snippet: Some(one_line(&take_chars(&r.chunk_text, MAX_SNIPPET_CHARS))),
            })
            .collect();
        let mut lines = vec![format!("Found {} relevant meeting(s){range}:\n", hits.len())];
        for (i, (r, m)) in hits.iter().zip(&meetings).enumerate() {
            lines.push(format!(
                "{}. \"{}\" ({}) | Relevance: {}",
                i + 1,
                m.title,
                m.date,
                confidence_of(r.score)
            ));
            lines.push(format!("   Meeting ID: {}", r.meeting_id));
            for passage in &passages[r.meeting_id.as_str()] {
                lines.push(format!(
                    "   - \"{}\"",
                    one_line(&take_passage(&passage.chunk_text, query))
                ));
            }
            lines.push(String::new());
        }
        let ids = order.iter().map(|id| MeetingId((*id).to_owned())).collect();
        let entities = self.list_discussed(ids, ENTITIES_SHOWN).await?;
        if !entities.is_empty() {
            lines.push(format!(
                "People and projects in them:\n{}",
                format_entity_lines(&entities)
            ));
        }
        // Sources show only the truly relevant meetings.
        let citations = hits
            .iter()
            .filter(|r| r.score >= SCORE_HIGH)
            .map(|r| MeetingCitation {
                meeting_id: r.meeting_id.clone(),
                meeting_title: r.meeting_title.clone(),
                meeting_at: r.created_at,
                excerpt: take_chars(&r.chunk_text, MAX_CITATION_EXCERPT_CHARS),
                score: r.score,
            })
            .collect();
        Ok(ok(
            lines.join("\n"),
            ToolResultMeta {
                result_count: Some(hits.len()),
                citations,
                meetings,
                ..ToolResultMeta::default()
            },
        ))
    }

    /// One meeting's passages that match, best first: a long meeting, or the one being recorded, read in part.
    async fn search_within_meeting(&self, meeting_id: &str, query: &str, count: usize) -> Result<ToolResult> {
        let results = self
            .data
            .indexer
            .search_meetings(query.to_owned(), count, Some(vec![meeting_id.to_owned()]), None)
            .await
            .map_err(|e| core_error(KNOWLEDGE_TOOL, e))?;
        let Some(first) = results.first() else {
            return Ok(ok_counted(
                "Nothing in that meeting matches. Try other words, or read its transcript.",
                0,
            ));
        };
        let mut lines = vec![format!(
            "{} passage(s) of \"{}\" (meeting ID: {meeting_id}):\n",
            results.len(),
            first.meeting_title
        )];
        for (i, r) in results.iter().enumerate() {
            lines.push(format!("{}. Relevance: {}", i + 1, confidence_of(r.score)));
            lines.push(format!("   \"{}\"", one_line(&take_passage(&r.chunk_text, query))));
            lines.push(String::new());
        }
        let citations = results
            .iter()
            .filter(|r| r.score >= SCORE_HIGH)
            .map(|r| MeetingCitation {
                meeting_id: meeting_id.to_owned(),
                meeting_title: r.meeting_title.clone(),
                meeting_at: r.created_at,
                excerpt: take_chars(&r.chunk_text, MAX_CITATION_EXCERPT_CHARS),
                score: r.score,
            })
            .collect();
        Ok(ok(
            lines.join("\n"),
            ToolResultMeta {
                result_count: Some(results.len()),
                citations,
                ..ToolResultMeta::default()
            },
        ))
    }

    /// Every meeting inside the input's dates, by id.
    async fn list_meeting_ids(&self, input: &Input) -> Result<Vec<String>> {
        let filter = make_meeting_filter(input);
        Ok(self
            .data
            .store
            .read_blocking(move |conn| list_items(conn, None, u32::MAX, &filter))
            .await
            .map_err(|e| core_error(KNOWLEDGE_TOOL, e))?
            .into_iter()
            .filter_map(|item| match item {
                Item::Meeting(m) => Some(m.id.0),
                Item::Chat(_) => None,
            })
            .collect())
    }

    async fn list_meetings(&self, input: &Input) -> Result<ToolResult> {
        let count = input.count();
        let filter = make_meeting_filter(input);
        // One more than asked, so the reply can say there are more.
        let limit = u32::try_from(count + 1).unwrap_or(u32::MAX);
        let found: Vec<(String, String, i64)> = self
            .data
            .store
            .read_blocking(move |conn| list_items(conn, None, limit, &filter))
            .await
            .map_err(|e| core_error(KNOWLEDGE_TOOL, e))?
            .into_iter()
            .filter_map(|item| match item {
                Item::Meeting(m) => Some((m.id.0, m.title, m.created_at)),
                Item::Chat(_) => None,
            })
            .collect();
        let range = describe_range(input);
        if found.is_empty() {
            return Ok(ok_counted(format!("No meetings{range}."), 0));
        }
        let more = if found.len() > count {
            " — there are more; narrow the dates or raise the limit"
        } else {
            ""
        };
        let meetings: Vec<MeetingRow> = found
            .iter()
            .take(count)
            .map(|(id, title, at)| MeetingRow {
                id: id.clone(),
                title: title.clone(),
                date: format_tool_date(*at),
                snippet: None,
            })
            .collect();
        let mut lines = vec![
            format!("Meetings{range} (newest {}{more}):", meetings.len()),
            String::new(),
        ];
        lines.extend(
            meetings
                .iter()
                .enumerate()
                .map(|(i, m)| format!("{}. \"{}\" — {} — ID: {}", i + 1, m.title, m.date, m.id)),
        );
        Ok(ok(
            lines.join("\n"),
            ToolResultMeta {
                result_count: Some(meetings.len()),
                meetings,
                ..ToolResultMeta::default()
            },
        ))
    }

    // ── Chats ──

    async fn find_chats(&self, input: &Input) -> Result<ToolResult> {
        let count = input.count();
        let Some(query) = &input.query else {
            return self.list_chats(count).await;
        };
        let results = self
            .data
            .indexer
            .search_chats(query.clone(), count)
            .await
            .map_err(|e| core_error(KNOWLEDGE_TOOL, e))?;
        if results.is_empty() {
            return Ok(ok_counted(
                "No chats match that search. Try other words, or find chats without a query to list them.",
                0,
            ));
        }
        let mut lines = vec![format!("Found {} relevant chat(s):\n", results.len())];
        for (i, r) in results.iter().enumerate() {
            lines.push(format!(
                "{}. \"{}\" ({})",
                i + 1,
                r.chat_title,
                format_tool_date(r.last_message_at)
            ));
            lines.push(format!(
                "   Relevance: {} | Excerpt: \"{}...\"",
                confidence_of(r.score),
                one_line(&take_chars(&r.chunk_text, MAX_SNIPPET_CHARS))
            ));
            lines.push(format!("   Chat ID: {}", r.chat_id));
            lines.push(String::new());
        }
        // Sources show only the truly relevant chats, as for meetings.
        let chat_citations = results
            .iter()
            .filter(|r| r.score >= SCORE_HIGH)
            .map(|r| ChatCitation {
                chat_id: r.chat_id.clone(),
                chat_title: r.chat_title.clone(),
                excerpt: take_chars(&r.chunk_text, MAX_CITATION_EXCERPT_CHARS),
                score: r.score,
            })
            .collect();
        Ok(ok(
            lines.join("\n"),
            ToolResultMeta {
                result_count: Some(results.len()),
                chat_citations,
                ..ToolResultMeta::default()
            },
        ))
    }

    async fn list_chats(&self, count: usize) -> Result<ToolResult> {
        let filter = ItemFilter {
            kind: Some(ItemKind::Chat),
            ..ItemFilter::default()
        };
        let limit = u32::try_from(count).unwrap_or(u32::MAX);
        let chats: Vec<(String, String, i64)> = self
            .data
            .store
            .read_blocking(move |conn| list_items(conn, None, limit, &filter))
            .await
            .map_err(|e| core_error(KNOWLEDGE_TOOL, e))?
            .into_iter()
            .filter_map(|item| match item {
                Item::Chat(c) => Some((c.id.0, c.title, c.last_message_at)),
                Item::Meeting(_) => None,
            })
            .collect();
        if chats.is_empty() {
            return Ok(ok_counted("No chats yet.", 0));
        }
        let mut lines = vec![format!("{} recent chat(s):", chats.len()), String::new()];
        lines.extend(
            chats
                .iter()
                .enumerate()
                .map(|(i, (id, title, at))| format!("{}. \"{title}\" — {} — ID: {id}", i + 1, format_tool_date(*at))),
        );
        Ok(ok_counted(lines.join("\n"), chats.len()))
    }

    // ── Documents ──

    /// Documents: the passages that match (in one document when given), or the library's newest.
    async fn find_documents(&self, input: &Input) -> Result<ToolResult> {
        let count = input.count();
        if let Some(query) = &input.query {
            return self.search_documents(query, count, input.document.as_deref()).await;
        }
        if input.document.is_some() {
            return Ok(ok_counted("Give words to look for in that document, or read it.", 0));
        }
        self.list_documents(count).await
    }

    async fn search_documents(&self, query: &str, count: usize, document: Option<&str>) -> Result<ToolResult> {
        let results = self
            .data
            .indexer
            .search_documents(query.to_owned(), count, document.map(|d| vec![d.to_owned()]))
            .await
            .map_err(|e| core_error(KNOWLEDGE_TOOL, e))?;
        if results.is_empty() {
            return match document {
                Some(path) => Ok(self.first_pages_of(path).await),
                None => Ok(ok_counted(
                    "No documents match that search. Try other words, or find documents without a query to list them.",
                    0,
                )),
            };
        }
        let citations = document_citations_of(&results);
        let mut lines = vec![format!(
            "Found {} passage(s). {}\n{LINK_RULE} the one after \"Link:\".\n",
            results.len(),
            describe_match(&assess_match(query, &results))
        )];
        for (i, r) in results.iter().enumerate() {
            lines.push(format!("{}. \"{}\"{}", i + 1, r.name, on_page(r.page)));
            lines.push(format!("   \"{}\"", one_line(&r.chunk_text)));
            lines.extend(citations.get(i).map(|c| format!("   Link: {}", c.make_link())));
            lines.push(format!("   Document ID: {}", r.path));
            lines.push(String::new());
        }
        Ok(ok(
            lines.join("\n"),
            ToolResultMeta {
                result_count: Some(results.len()),
                document_citations: citations,
                ..ToolResultMeta::default()
            },
        ))
    }

    /// One document with nothing in its index to match (yet: it may still be indexing): its first pages, read.
    async fn first_pages_of(&self, path: &str) -> ToolResult {
        let document = read_document(&self.data.indexer, path).await;
        let Some(document) = document.filter(|d| !d.text.is_empty()) else {
            return ok_counted(make_unsearchable_document(&self.data.app_name), 0);
        };
        let citation = DocumentCitation {
            path: path.to_owned(),
            name: document.name.clone(),
            page: None,
            excerpt: take_chars(&document.text, MAX_CITATION_EXCERPT_CHARS),
            passage: None,
            score: 1.0,
        };
        let more = if document.cut {
            format!("\n\n{}", more_of(path))
        } else {
            String::new()
        };
        ok(
            format!(
                "Nothing in \"{}\" matched those words (it may still be indexing). {}\n\nIts first pages:\n\n{}{more}",
                document.name,
                citation.describe_links(document.page_count),
                document.text
            ),
            ToolResultMeta {
                result_count: Some(1),
                document_citations: vec![citation],
                ..ToolResultMeta::default()
            },
        )
    }

    async fn list_documents(&self, count: usize) -> Result<ToolResult> {
        let limit = u32::try_from(count).unwrap_or(u32::MAX);
        let documents = self
            .data
            .store
            .read_blocking(move |conn| list_assets(conn, "file", true, None, limit))
            .await
            .map_err(|e| core_error(KNOWLEDGE_TOOL, e))?;
        if documents.is_empty() {
            return Ok(ok_counted("No documents in Knowledge yet.", 0));
        }
        let mut lines = vec![
            format!("{} document(s) in Knowledge, newest first:", documents.len()),
            String::new(),
        ];
        lines.extend(documents.iter().enumerate().map(|(i, d)| {
            format!(
                "{}. \"{}\" — added {} — Document ID: {}",
                i + 1,
                document_name(d.meta.as_deref(), &d.path),
                format_tool_date(d.created_at),
                d.path
            )
        }));
        Ok(ok_counted(lines.join("\n"), documents.len()))
    }

    // ── To-dos ──

    /// The to-dos asked for and how many there are in all; none when the meeting doesn't exist.
    async fn list_todos_for(&self, input: &Input) -> Result<Option<(Vec<TodoWithReminder>, usize)>> {
        let completed = status_filter(input.status);
        let searching = input.query.is_some();
        let meeting_id = input.meeting_id.clone();
        self.data
            .store
            .read_blocking(move |conn| {
                let Some(meeting_id) = meeting_id else {
                    let max = u32::try_from(MAX_TODOS_FOR_LLM).unwrap_or(u32::MAX);
                    let newest = list_todos(conn, completed, Some(max), Some(0))?;
                    let total = usize::try_from(newest.total).unwrap_or(0);
                    if !searching || total <= newest.items.len() {
                        return Ok(Some((newest.items, total)));
                    }
                    let all = list_todos(conn, completed, Some(u32::try_from(total).unwrap_or(u32::MAX)), Some(0))?;
                    let total = usize::try_from(all.total).unwrap_or(0);
                    return Ok(Some((all.items, total)));
                };
                let id = MeetingId(meeting_id);
                if find_meeting(conn, &id)?.is_none() {
                    return Ok(None);
                }
                let todos: Vec<TodoWithReminder> = list_meeting_todos(conn, &id)?
                    .into_iter()
                    .filter(|t| completed.is_none_or(|c| t.completed == c))
                    .collect();
                let total = todos.len();
                Ok(Some((todos, total)))
            })
            .await
            .map_err(|e| core_error(KNOWLEDGE_TOOL, e))
    }

    async fn find_todos(&self, input: &Input) -> Result<ToolResult> {
        let Some((todos, total)) = self.list_todos_for(input).await? else {
            return Ok(meeting_not_found(input.meeting_id.as_deref().unwrap_or_default()));
        };
        let todos: Vec<TodoWithReminder> = match &input.query {
            Some(query) => rank_by_words(todos, query, |t| t.text.as_str()),
            None => todos,
        };
        let label = match input.status {
            "all" => "To-dos",
            "open" => "Open to-dos",
            _ => "Done to-dos",
        };
        if todos.is_empty() {
            let within = if input.meeting_id.is_some() {
                " in that meeting"
            } else {
                ""
            };
            let matching = if input.query.is_some() {
                " match that search"
            } else {
                ""
            };
            return Ok(ok_counted(format!("No {}{within}{matching}.", label.to_lowercase()), 0));
        }
        let shown = &todos[..todos.len().min(MAX_TODOS_FOR_LLM)];
        let total = if input.query.is_some() { todos.len() } else { total };
        let count = if shown.len() < total {
            format!("{total} (showing the {} newest)", shown.len())
        } else {
            total.to_string()
        };
        let mut lines = vec![format!("{label}: {count}")];
        lines.extend(group_todos(shown));
        Ok(ok_counted(lines.join("\n"), shown.len()))
    }

    // ── Memories ──

    async fn find_memories(&self, query: Option<&str>) -> Result<ToolResult> {
        let graph = self
            .data
            .store
            .read_blocking(|conn| is_memory_on(conn)?.then(|| get_memory_graph(conn)).transpose())
            .await
            .map_err(|e| core_error(KNOWLEDGE_TOOL, e))?;
        let Some(graph) = graph else {
            return Ok(ok_counted(make_memory_off(&self.data.app_name), 0));
        };
        let all = crate::tools::memory::list_memory_lines(&graph);
        let found: Vec<&(String, String)> = match query {
            Some(query) => rank_by_words(all.iter().collect(), query, |(_, text)| text.as_str()),
            None => all.iter().collect(),
        };
        if found.is_empty() {
            let empty = if query.is_some() {
                "No saved memory matches."
            } else {
                "Nothing is saved in memory yet."
            };
            return Ok(ok_counted(empty, 0));
        }
        let lines: Vec<String> = found.iter().map(|(id, text)| format!("- ({id}) {text}")).collect();
        Ok(ok_counted(lines.join("\n"), found.len()))
    }

    // ── People and projects ──

    /// What these meetings discussed, at most `count`.
    async fn list_discussed(&self, meetings: Vec<MeetingId>, count: usize) -> Result<Vec<EntityHit>> {
        let mut entities = self
            .data
            .store
            .read_blocking(move |conn| list_meeting_entities(conn, &meetings))
            .await
            .map_err(|e| core_error(KNOWLEDGE_TOOL, e))?;
        entities.truncate(count);
        Ok(entities)
    }

    /// The people, organizations and projects whose name matches; when none does, those in the meetings closest to the words.
    async fn find_people_and_projects(&self, query: Option<&str>, count: usize) -> Result<ToolResult> {
        let name = query.unwrap_or_default().to_owned();
        let limit = i64::try_from(count).unwrap_or(i64::MAX);
        let named = self
            .data
            .store
            .read_blocking(move |conn| find_entities(conn, &name, None, limit))
            .await
            .map_err(|e| core_error(KNOWLEDGE_TOOL, e))?;
        if !named.is_empty() {
            return Ok(ok(
                format_entity_lines(&named),
                ToolResultMeta {
                    result_count: Some(named.len()),
                    // A list of everyone is no source; those asked for by name are.
                    entity_citations: if query.is_some() { named } else { Vec::new() },
                    ..ToolResultMeta::default()
                },
            ));
        }
        let Some(query) = query else {
            return Ok(ok_counted("No one is in People yet, and no project.", 0));
        };
        let passages = self
            .data
            .indexer
            .search_meetings(query.to_owned(), ENTITY_PASSAGES, None, Some(1))
            .await
            .map_err(|e| core_error(KNOWLEDGE_TOOL, e))?;
        let close = passages.into_iter().filter(|hit| hit.score >= SCORE_MEDIUM);
        let meetings = close.map(|hit| MeetingId(hit.meeting_id)).collect();
        let discussed = self.list_discussed(meetings, count).await?;
        if discussed.is_empty() {
            return Ok(ok_counted("No person, organization or project matches.", 0));
        }
        Ok(ok_counted(
            format!(
                "None has that name. Those in the meetings closest to it:\n{}",
                format_entity_lines(&discussed)
            ),
            discussed.len(),
        ))
    }

    /// The names meetings heard that are in no one's card.
    async fn find_heard_names(&self, query: Option<&str>, count: usize) -> Result<ToolResult> {
        let query = query.unwrap_or_default().to_owned();
        let mut names = self
            .data
            .store
            .read_blocking(move |conn| list_heard_names(conn, &query, count + 1))
            .await
            .map_err(|e| core_error(KNOWLEDGE_TOOL, e))?;
        if names.is_empty() {
            return Ok(ok_counted(
                "Every such name is in People already, or no meeting has it.",
                0,
            ));
        }
        let has_more = names.len() > count;
        names.truncate(count);
        let mut lines = vec!["Heard in recordings, not in People. A name may be misheard, or two people's:".to_owned()];
        lines.extend(names.iter().map(format_heard_line));
        if has_more {
            lines.push("There are more: give a higher limit or a query.".into());
        }
        Ok(ok_counted(lines.join("\n"), names.len()))
    }
}

/// open: not done; done; all: either.
fn status_filter(status: &str) -> Option<bool> {
    match status {
        "open" => Some(false),
        "done" => Some(true),
        _ => None,
    }
}

/// Lines grouped under their meeting (or General), in the order the to-dos came.
fn group_todos(todos: &[TodoWithReminder]) -> Vec<String> {
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for todo in todos {
        let heading = match (&todo.meeting_title, &todo.meeting_id) {
            (Some(title), meeting_id) => format!(
                "From \"{title}\" (meeting ID: {}):",
                meeting_id.as_ref().map(MeetingId::as_str).unwrap_or_default()
            ),
            (None, _) => format!("{GENERAL} (not from a meeting):"),
        };
        match groups.iter_mut().find(|(h, _)| *h == heading) {
            Some((_, lines)) => lines.push(format_todo_line(todo)),
            None => groups.push((heading, vec![format_todo_line(todo)])),
        }
    }
    groups
        .into_iter()
        .flat_map(|(heading, lines)| {
            std::iter::once(String::new())
                .chain(std::iter::once(heading))
                .chain(lines)
        })
        .collect()
}

/// "page 3" where the passage has one.
fn on_page(page: Option<i32>) -> String {
    match page {
        Some(page) if page != 0 => format!(", page {page}"),
        _ => String::new(),
    }
}

/// The passages an answer cites: every one search returned is a real match, so the best few.
fn document_citations_of(results: &[FileHit]) -> Vec<DocumentCitation> {
    results
        .iter()
        .take(MAX_DOCUMENT_CITATIONS)
        .map(|r| DocumentCitation {
            path: r.path.clone(),
            name: r.name.clone(),
            page: r.page,
            excerpt: take_chars(&r.chunk_text, MAX_CITATION_EXCERPT_CHARS),
            passage: strip_header(&r.chunk_text).map(str::to_owned),
            score: r.score,
        })
        .collect()
}

/// A library file's name: the one it was added with, else its file name.
fn document_name(meta: Option<&str>, path: &str) -> String {
    meta.and_then(|m| serde_json::from_str::<Value>(m).ok())
        .and_then(|m| m.get("name").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_else(|| path.rsplit('/').next().unwrap_or(path).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::knowledge::KnowledgeTool;
    use crate::tools::run_tool;
    use crate::tools::testing::{chat_context, insert_meeting, open_test_data};
    use roci_core::knowledge::{EntityEdit, EntityProfile, EntityRef, MeetingKnowledge, save_entity};
    use roci_core::meetings::TodoId;
    use roci_core::meetings::todos::{TodoUpsertInput, save_todo};
    use roci_core::meetings::transcripts::{SummarySaveInput, save_summary};
    use roci_core::settings::values::{SettingsSetInput, set_setting};

    /// A find through the tool, as the model calls it.
    async fn find(tool: &KnowledgeTool, mut args: Value) -> ToolResult {
        args["action"] = json!("find");
        run_tool(tool, args, &chat_context().0, "call").await
    }

    #[test]
    fn a_passage_holds_the_fact_where_the_query_matched() {
        let filler = "The team reviewed the schedule and the open risks in detail. ".repeat(20);
        let text = format!("{filler}Atlas Pro is priced at 1,499 dollars. {filler}");
        let passage = take_passage(&text, "Atlas Pro price");
        assert!(passage.contains("1,499 dollars"), "{passage}");
        assert!(passage.starts_with('…') && passage.ends_with('…'));
        assert_eq!(take_passage("Short summary.", "anything"), "Short summary.");
        let no_hit = take_passage(&filler, "zebra");
        assert!(no_hit.starts_with("The team") && no_hit.ends_with('…'));
    }

    fn add_todo(data: &ToolData, id: &str, meeting: Option<&str>, text: &str, completed: bool, at: i64) {
        let input = TodoUpsertInput {
            id: TodoId(id.into()),
            meeting_id: meeting.map(|m| MeetingId(m.into())),
            text: text.into(),
            owner: None,
            due_date: Some("2026-11-20".into()),
            completed: Some(completed),
            source: None,
            created_at: Some(at),
        };
        data.store.write_now(|conn| save_todo(conn, &input)).unwrap();
    }

    #[tokio::test]
    async fn lists_the_newest_meetings_and_says_when_there_are_more() {
        let data = open_test_data();
        let day = start_of_day_ms("2026-11-18", 0).unwrap();
        insert_meeting(&data.store, "m1", "Standup", day + 1_000);
        insert_meeting(&data.store, "m2", "Planning", day + 2_000);
        let tool = KnowledgeTool::new(data);
        let out = find(&tool, json!({"in": "meetings", "limit": 1})).await;
        assert!(!out.is_error, "{}", out.content);
        assert_eq!(
            out.content,
            "Meetings (newest 1 — there are more; narrow the dates or raise the limit):\n\n1. \"Planning\" — Wed, Nov 18, 2026 — ID: m2"
        );
        assert_eq!(out.meta.meetings.len(), 1);
        let out = find(&tool, json!({"in": "meetings", "from_date": "2026-11-19"})).await;
        assert_eq!(out.content, "No meetings from 2026-11-19 to today.");
    }

    #[tokio::test]
    async fn lists_todos_grouped_by_meeting_and_searches_them_word_for_word() {
        let data = open_test_data();
        insert_meeting(&data.store, "m1", "Standup", 1_000);
        add_todo(&data, "t1", Some("m1"), "Send the Q3 report", false, 10);
        add_todo(&data, "t2", None, "Book flights", false, 20);
        add_todo(&data, "t3", None, "Old task", true, 30);
        let tool = KnowledgeTool::new(data);
        let out = find(&tool, json!({"in": "todos"})).await;
        assert_eq!(
            out.content,
            "Open to-dos: 2\n\nGeneral (not from a meeting):\n- [ ] Book flights (due 2026-11-20) — id: t2\n\nFrom \"Standup\" (meeting ID: m1):\n- [ ] Send the Q3 report (due 2026-11-20) — id: t1"
        );
        let out = find(&tool, json!({"in": "todos", "query": "q3 REPORT", "status": "all"})).await;
        assert!(out.content.starts_with("To-dos: 1\n"), "{}", out.content);
        let out = find(&tool, json!({"in": "todos", "meeting_id": "nope"})).await;
        assert!(out.is_error);
        assert_eq!(
            out.content,
            "No meeting has the ID \"nope\". Get meeting IDs from roci_knowledge find in meetings."
        );
    }

    /// Indexes one transcript passage of meeting `id`, searchable by its words.
    fn index_passage(data: &ToolData, id: &'static str, text: &str) {
        let text = text.to_owned();
        data.store
            .write_now(move |conn| {
                roci_core::search::index::save_pieces(
                    conn,
                    roci_core::sessions::items::ItemKind::Meeting,
                    id,
                    &[roci_core::search::ChunkData {
                        chunk_index: 0,
                        chunk_text: text,
                        chunk_type: "transcript".into(),
                        start_pos: Some(0),
                        end_pos: None,
                        page: None,
                        embedding: None,
                    }],
                )
            })
            .unwrap();
    }

    #[tokio::test]
    async fn a_dated_meeting_search_keeps_to_its_dates() {
        let data = open_test_data();
        let nov_2 = start_of_day_ms("2026-11-02", 0).unwrap();
        let nov_30 = start_of_day_ms("2026-11-30", 0).unwrap();
        insert_meeting(&data.store, "early", "Kickoff", nov_2);
        insert_meeting(&data.store, "late", "Status", nov_30);
        index_passage(&data, "early", "The pricing decision was to hold list price");
        index_passage(&data, "late", "The pricing decision is unchanged");
        let tool = KnowledgeTool::new(data);
        let dated = json!({"in": "meetings", "query": "pricing decision", "from_date": "2026-11-20"});
        let out = find(&tool, dated).await;
        assert!(
            out.content
                .starts_with("Found 1 relevant meeting(s) from 2026-11-20 to today:"),
            "{}",
            out.content
        );
        assert!(out.content.contains("Meeting ID: late") && !out.content.contains("Meeting ID: early"));
        let empty = json!({"in": "meetings", "query": "pricing", "from_date": "2026-12-20"});
        assert_eq!(
            find(&tool, empty).await.content,
            "No meetings from 2026-12-20 to today."
        );
    }

    #[tokio::test]
    async fn a_search_inside_one_meeting_shows_the_part_that_matched() {
        let data = open_test_data();
        insert_meeting(&data.store, "m1", "All hands", 1_000);
        let filler = "The team walked through the quarter's numbers in detail. ".repeat(40);
        index_passage(
            &data,
            "m1",
            &format!("{filler}Omar said the Lisbon office opens on March 3. {filler}"),
        );
        let tool = KnowledgeTool::new(data);
        let out = find(
            &tool,
            json!({"in": "meetings", "query": "Lisbon office", "meeting_id": "m1"}),
        )
        .await;
        assert!(
            out.content.contains("Lisbon office opens on March 3"),
            "{}",
            out.content
        );
        assert!(out.content.chars().count() < 1_000, "a passage, not the whole chunk");
    }

    #[tokio::test]
    async fn searches_meetings_by_words_without_an_embedding_model() {
        let data = open_test_data();
        insert_meeting(&data.store, "m1", "Budget review", 1_000);
        index_passage(&data, "m1", "We agreed the marketing budget");
        let tool = KnowledgeTool::new(data);
        let out = find(&tool, json!({"in": "meetings", "query": "marketing budget"})).await;
        assert!(
            out.content.starts_with("Found 1 relevant meeting(s):"),
            "{}",
            out.content
        );
        assert!(out.content.contains("Meeting ID: m1"));
        assert_eq!(
            out.meta.meetings[0].snippet.as_deref(),
            Some("We agreed the marketing budget")
        );
    }

    // T8: words that are nobody's name find who and what the meetings about them discussed, and a search names them too.
    #[tokio::test]
    async fn people_and_projects_are_found_by_what_their_meetings_say() {
        let data = open_test_data();
        insert_meeting(&data.store, "m1", "Budget review", 1_000);
        let summary = SummarySaveInput {
            meeting_id: "m1".into(),
            title: "Budget review".into(),
            overview: "Agreed.".into(),
            data: "{}".into(),
            categories: Vec::new(),
            action_items: Vec::new(),
            knowledge: Some(MeetingKnowledge {
                entities: vec![EntityRef {
                    name: "Priya Raman".into(),
                    entity_type: "person".into(),
                }],
                relations: Vec::new(),
            }),
        };
        // Hearing her name isn't enough: the user added her.
        let card = EntityEdit {
            id: None,
            entity_type: "person".into(),
            profile: EntityProfile {
                name: "Priya Raman".into(),
                ..EntityProfile::default()
            },
            is_self: false,
            combine: false,
        };
        data.store.write_now(|conn| save_entity(conn, card, 0)).unwrap();
        data.store.write_now(|conn| save_summary(conn, &summary)).unwrap();
        index_passage(&data, "m1", "We agreed the marketing budget");
        let tool = KnowledgeTool::new(data);
        let priya = "- Priya Raman (person) — 1 meeting(s)";
        let by_name = find(&tool, json!({"in": "people_and_projects", "query": "priya"})).await;
        assert!(by_name.content.starts_with(priya), "{}", by_name.content);
        let by_work = find(&tool, json!({"in": "people_and_projects", "query": "marketing budget"})).await;
        assert!(
            by_work.content.starts_with("None has that name."),
            "{}",
            by_work.content
        );
        assert!(by_work.content.contains(priya));
        let meetings = find(&tool, json!({"in": "meetings", "query": "marketing budget"})).await;
        assert!(meetings.content.contains(priya), "{}", meetings.content);
    }

    #[tokio::test]
    async fn memories_and_people_say_when_there_is_nothing() {
        let data = open_test_data();
        let tool = KnowledgeTool::new(data.clone());
        assert_eq!(
            find(&tool, json!({"in": "memories"})).await.content,
            "Nothing is saved in memory yet."
        );
        assert_eq!(
            find(&tool, json!({"in": "people_and_projects"})).await.content,
            "No one is in People yet, and no project."
        );
        assert_eq!(
            find(&tool, json!({"in": "documents"})).await.content,
            "No documents in Knowledge yet."
        );
        let off = SettingsSetInput {
            key: "personalization".into(),
            value: r#"{"memory":{"enabled":false}}"#.into(),
        };
        data.store.write_now(|conn| set_setting(conn, &off)).unwrap();
        assert_eq!(
            find(&tool, json!({"in": "memories"})).await.content,
            "Memory is off in TestApp."
        );
    }

    #[tokio::test]
    async fn needs_in() {
        let tool = KnowledgeTool::new(open_test_data());
        let out = find(&tool, json!({"query": "x"})).await;
        assert!(out.is_error);
        assert!(out.content.contains("→ at in"));
    }
}
