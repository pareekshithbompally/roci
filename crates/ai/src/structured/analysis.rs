//! Meeting analysis: a transcript, cut to fit the model, becomes a title, summary, action items and categories.

use std::sync::Arc;

use jiff::tz::TimeZone;
use roci_core::knowledge::{ENTITY_KINDS, EntityBrief, MAX_MEETING_ENTITIES, MeetingKnowledge};
use roci_core::models::Catalog;
use roci_core::models::registry::profile::read_profile;
use roci_core::models::registry::sources::ResolvedModel;
use serde::{Deserialize, Serialize};

use super::schema::{Field, make_json_schema};
use super::{StructuredCall, UsageLog, generate_structured};
use crate::prompts::PromptPersonalization;
use crate::prompts::temporal::format_temporal_context;
use crate::prompts::transcription::make_transcript_input;
use crate::prompts::transcription::{
    MeetingContext, SummaryChange, TranscriptionPromptOptions, UserNote, make_transcription_prompt,
};
use crate::providers::apple_on_device::{AppleOnDeviceModel, read_status};
use crate::providers::{ProviderModel, ProviderType, get_provider_type};
use crate::{Error, Result};

/// The most tokens kept free for the model's answer.
const MAX_OUTPUT_TOKENS: u64 = 4_000;
/// A small window keeps this part of itself (one in so many) for the answer.
const OUTPUT_PART: u64 = 4;
/// The opening's share of an excerpt; the rest is the end.
const HEAD_SHARE: f64 = 0.6;
/// A second try after "didn't fit" uses this share of the first budget.
const RETRY_SHARE: f64 = 0.6;
/// Characters per token, conservative: an estimate runs a little high, never low.
const CHARS_PER_TOKEN: u64 = 3;
/// Where an excerpt leaves a stretch out.
pub const GAP_MARKER: &str = "\n[…]\n";

/// One action item of a summary.
// The stored summary's JSON keeps the old app's camelCase (docs/adr/0015).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SummaryActionItem {
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_date: Option<String>,
}

/// A meeting's summary, section by section.
// The stored summary's JSON keeps the old app's camelCase (docs/adr/0015).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingSummary {
    #[serde(default)]
    pub overview: String,
    #[serde(default)]
    pub key_discussion_points: Vec<String>,
    #[serde(default)]
    pub decisions_made: Vec<String>,
    #[serde(default)]
    pub action_items: Vec<SummaryActionItem>,
    #[serde(default)]
    pub next_steps: Vec<String>,
    /// The user's own notes from the meeting, each filled in from the transcript; only for meetings with typed notes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enhanced_notes: Option<Vec<String>>,
    #[serde(default)]
    pub chapters: Vec<SummaryChapter>,
}

/// One topic of the meeting as the model writes it: `start` is the transcript's own `mm:ss` where it begins.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SummaryChapter {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub start: String,
}

/// What an analysis gives back.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AnalysisResult {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub summary: MeetingSummary,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub knowledge: MeetingKnowledge,
}

fn make_lines(description: &str) -> Field {
    Field::list(Field::line()).describe(description)
}

/// The summary; with the user's notes it also fills each one in.
pub fn make_meeting_summary_schema(with_notes: bool) -> Field {
    let base = Field::object(vec![
        ("overview", Field::text().describe("2–3 sentences of plain prose: what the meeting was about, what came of it, and how it ended. No list, no heading.")),
        ("keyDiscussionPoints", make_lines("Key points: the main topics, at most 6, one short sentence each with its specifics (names, numbers). Not decisions, tasks or next steps: those have their own fields.")),
        ("decisionsMade", make_lines("Decisions that were agreed, one short sentence each, with the reason when one was given. Empty if none.")),
        (
            "actionItems",
            Field::list(Field::object(vec![
                ("text", Field::line().describe("The task as a short instruction: \"Send the Q3 report to Priya\".")),
                ("owner", Field::line().optional().describe("Who will do it, only when the meeting says; null otherwise.")),
                ("dueDate", Field::line().optional().describe("When it is due, YYYY-MM-DD, only when the meeting gives a date or day; null otherwise.")),
            ]))
            .describe("Tasks someone agreed to do. Empty if none."),
        ),
        ("nextSteps", make_lines("What happens after this meeting that no one took on as an action item, one short sentence each. Empty if none.")),
        (
            "chapters",
            Field::list(Field::object(vec![
                ("title", Field::line().describe("The topic in two to five words.")),
                ("summary", Field::line().describe("One short sentence stating what was said about it.")),
                ("start", Field::line().describe("The [time] of the transcript line where the topic begins, as written there (mm:ss).")),
            ]))
            .describe("The meeting's topics in the order they came up, 2–12, each starting where the conversation turned to it. Empty when the transcript has no times."),
        ),
    ])
    .describe("The meeting summary, section by section.");
    if !with_notes {
        return base;
    }
    base.extend(vec![(
        "enhancedNotes",
        make_lines("The user's notes filled in: exactly one item per note, in the notes' order. Each item is the note's point, then what was said about it (names, numbers, dates); if nothing was said, the note written out clearly."),
    )])
}

/// Whom and what the user's work in this meeting involves, by the names it used, and what it stated between them.
fn make_knowledge_schema() -> Field {
    Field::object(vec![
        (
            "entities",
            Field::list(Field::object(vec![
                (
                    "name",
                    Field::line()
                        .describe("The name as the meeting used it: \"Priya Raman\", \"Acme\", \"Q3 Launch\"."),
                ),
                (
                    "entity_type",
                    Field::choice(&ENTITY_KINDS)
                        .describe("project: a named piece of work, product or deal, not a subject talked about."),
                ),
            ]))
            .describe(&format!(
                "The people who took part, and the people, organizations and projects the user's work involves, each once, at most {MAX_MEETING_ENTITIES}. Leave out those only talked about: someone in a video or the news, an author, a public figure, a company or product given as an example."
            )),
        ),
        (
            "relations",
            Field::list(Field::object(vec![
                ("from", Field::line().describe("One of the entities, by name.")),
                (
                    "relation",
                    Field::line().describe("Active voice, 1–4 words: \"leads\", \"works at\", \"owns\"."),
                ),
                ("to", Field::line().describe("Another of the entities, by name.")),
            ]))
            .describe("Lasting facts the meeting stated between two of the entities. Empty if none."),
        ),
    ])
    .describe("Whom and what the user's work in this meeting involves.")
}

/// The analysis: a title, the summary, categories (only the user's own when they have some), and what it was about.
pub fn make_analysis_schema(categories: &[String], with_notes: bool) -> Field {
    let category = if categories.is_empty() {
        Field::line()
    } else {
        Field::choice(categories)
    };
    let described = if categories.is_empty() {
        "One to three short categories that fit."
    } else {
        "One or more of the listed categories that fit."
    };
    Field::object(vec![
        (
            "title",
            Field::text().describe("A title of at most 6 words naming the main topic."),
        ),
        ("summary", make_meeting_summary_schema(with_notes)),
        ("categories", Field::list(category).describe(described)),
        ("knowledge", make_knowledge_schema()),
    ])
}

/// Whether a summary says anything at all (a reply with no summary in it is a failure to retry, not an empty meeting).
pub fn has_summary(summary: &MeetingSummary) -> bool {
    !summary.overview.is_empty() || !summary.key_discussion_points.is_empty() || !summary.action_items.is_empty()
}

/// The analysis request's options.
#[derive(Debug, Clone)]
pub struct TranscriptionRequestOptions<'a> {
    pub categories: &'a [String],
    /// Calendar meeting context for action-item owners.
    pub meeting_context: Option<&'a MeetingContext>,
    /// Those in People it likely means.
    pub people: &'a [EntityBrief],
    /// The user's notes from the meeting.
    pub user_notes: &'a [UserNote],
    /// What the user asks of a summary written again.
    pub change: Option<&'a SummaryChange>,
    /// What the user set in Personalization.
    pub personalization: Option<&'a PromptPersonalization>,
    /// From `format_temporal_context`.
    pub temporal_context: &'a str,
    pub time_zone: &'a TimeZone,
}

/// The analysis prompt and schema, built as one pair from the same categories and notes.
pub fn make_transcription_request(options: &TranscriptionRequestOptions<'_>) -> (String, Field) {
    let schema = make_analysis_schema(options.categories, !options.user_notes.is_empty());
    let prompt = make_transcription_prompt(&TranscriptionPromptOptions {
        categories: options.categories,
        meeting_context: options.meeting_context,
        people: options.people,
        user_notes: options.user_notes,
        change: options.change,
        personalization: options.personalization,
        temporal_context: options.temporal_context,
        schema: &make_json_schema(&schema),
        time_zone: options.time_zone,
    });
    (prompt, schema)
}

/// The model's context window in tokens: Apple's reported window, a downloaded model's `tuned_context`.
pub fn find_context_tokens(
    resolved: &ResolvedModel,
    catalog: &Catalog,
    apple: Option<&dyn AppleOnDeviceModel>,
    tuned_context: Option<i64>,
) -> Option<u64> {
    match get_provider_type(&resolved.provider) {
        ProviderType::AppleIntelligence => Some(read_status(apple).context_tokens).filter(|n| *n != 0),
        ProviderType::OnDevice => tuned_context.and_then(|n| u64::try_from(n).ok()),
        _ => read_profile(catalog, &resolved.provider, &resolved.model).context_tokens,
    }
}

/// A string's length as JavaScript counts it (UTF-16 units): the budgets were set in those.
fn count_utf16(text: &str) -> u64 {
    text.encode_utf16().count() as u64
}

/// Tokens of a `context` window kept free for the model's answer.
fn reserve_output_tokens(context: u64) -> u64 {
    (context / OUTPUT_PART).min(MAX_OUTPUT_TOKENS)
}

/// Characters of transcript that fit beside `instructions`; None when the window is unknown (no trimming).
pub fn find_transcript_budget(context_tokens: Option<u64>, instructions: &str) -> Option<u64> {
    let tokens = context_tokens.filter(|n| *n != 0)?;
    Some(((tokens - reserve_output_tokens(tokens)) * CHARS_PER_TOKEN).saturating_sub(count_utf16(instructions)))
}

/// The transcript within `budget` characters: whole, or opening + `[…]` + end, cut on line breaks.
pub fn excerpt_transcript(transcript: &str, budget: Option<u64>) -> String {
    let units: Vec<u16> = transcript.encode_utf16().collect();
    let length = units.len();
    let Some(budget) = budget.and_then(|b| usize::try_from(b).ok()).filter(|b| length > *b) else {
        return transcript.to_string();
    };
    let room = budget.saturating_sub(count_utf16(GAP_MARKER) as usize);
    // A share of a count that fits in memory: a whole, non-negative number.
    let head_len = (room as f64 * HEAD_SHARE).floor() as usize;
    let head = &units[..head_len.min(length)];
    let tail = &units[length - (room - head.len()).min(length)..];
    let newline = u16::from(b'\n');
    let head = match head.iter().rposition(|u| *u == newline) {
        Some(cut) if cut > 0 => &head[..cut],
        _ => head,
    };
    let tail = match tail.iter().position(|u| *u == newline) {
        Some(cut) => &tail[cut + 1..],
        None => tail,
    };
    format!(
        "{}{GAP_MARKER}{}",
        String::from_utf16_lossy(head),
        String::from_utf16_lossy(tail)
    )
}

/// What an analysis reads.
#[derive(Debug, Clone, Default)]
pub struct AnalysisInput {
    pub transcript: String,
    pub categories: Vec<String>,
    pub meeting_context: Option<MeetingContext>,
    /// Those in People it likely means.
    pub people: Vec<EntityBrief>,
    /// The user's notes from the meeting.
    pub user_notes: Vec<UserNote>,
    /// What the user asks of a summary written again.
    pub change: Option<SummaryChange>,
    pub personalization: PromptPersonalization,
    /// The model's context window (`find_context_tokens`); None leaves the transcript whole.
    pub context_tokens: Option<u64>,
}

/// A finished transcript → title, summary, action items, categories and knowledge, its usage recorded in `log`.
pub async fn analyze_meeting(
    model: &ProviderModel,
    input: &AnalysisInput,
    log: Option<&UsageLog>,
) -> Result<AnalysisResult> {
    let now = jiff::ZonedDateTime::now();
    let time_zone = now.time_zone().clone();
    let temporal_context = format_temporal_context(&now);
    let (instructions, schema) = make_transcription_request(&TranscriptionRequestOptions {
        categories: &input.categories,
        meeting_context: input.meeting_context.as_ref(),
        people: &input.people,
        user_notes: &input.user_notes,
        change: input.change.as_ref(),
        personalization: Some(&input.personalization),
        temporal_context: &temporal_context,
        time_zone: &time_zone,
    });
    let budget = find_transcript_budget(input.context_tokens, &instructions);
    let transcript = Arc::new(input.transcript.clone());
    let prompt_at = move |limit: Option<u64>| make_transcript_input(&excerpt_transcript(&transcript, limit));
    // A whole, non-negative share of a budget.
    let shorter_budget = budget.map(|b| (b as f64 * RETRY_SHARE).floor() as u64);
    let prompt = prompt_at(budget);
    let shorter = shorter_budget.map(|limit| {
        let prompt_at = prompt_at.clone();
        Arc::new(move || Some(prompt_at(Some(limit)))) as Arc<dyn Fn() -> Option<String> + Send + Sync>
    });
    let call = StructuredCall {
        model,
        instructions,
        prompt,
        schema: &schema,
        shorter,
    };
    let reply = generate_structured(&call, log).await?;
    let analysis: AnalysisResult = serde_json::from_value(reply.output)?;
    if !has_summary(&analysis.summary) {
        return Err(Error::InvalidOutput(
            "The Summary model's reply had no summary in it.".into(),
        ));
    }
    Ok(analysis)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rig_core::test_utils::{MockCompletionModel, MockTurn};
    use serde_json::json;

    const ANALYSIS_SCHEMA: &str = include_str!("fixtures/analysis.json");
    const ANALYSIS_WITH_NOTES_SCHEMA: &str = include_str!("fixtures/analysis_with_notes.json");

    #[test]
    fn analysis_schemas_are_the_ones_zod_wrote() {
        assert_eq!(
            make_json_schema(&make_analysis_schema(&[], false)).to_string(),
            ANALYSIS_SCHEMA.trim()
        );
        let categories = vec!["Work".to_string(), "Sales".to_string()];
        assert_eq!(
            make_json_schema(&make_analysis_schema(&categories, true)).to_string(),
            ANALYSIS_WITH_NOTES_SCHEMA.trim()
        );
    }

    #[test]
    fn a_summary_with_nothing_in_it_is_no_summary() {
        let said = MeetingSummary {
            overview: "Hi".into(),
            ..Default::default()
        };
        assert!(has_summary(&said));
        assert!(!has_summary(&MeetingSummary::default()));
    }

    #[test]
    fn a_long_transcript_keeps_its_opening_and_end_cut_on_line_breaks() {
        let transcript = (0..100).map(|i| format!("line {i:03}")).collect::<Vec<_>>().join("\n");
        let excerpt = excerpt_transcript(&transcript, Some(100));
        assert!(excerpt.starts_with("line 000\n"));
        assert!(excerpt.ends_with("line 099"));
        assert!(excerpt.contains(GAP_MARKER));
        assert!(excerpt.encode_utf16().count() <= 100);
        assert_eq!(excerpt_transcript("short", Some(100)), "short");
        assert_eq!(excerpt_transcript(&transcript, None), transcript);
    }

    #[test]
    fn the_budget_leaves_room_for_the_answer_and_the_instructions() {
        assert_eq!(find_transcript_budget(Some(4000), "abc"), Some(3000 * 3 - 3));
        assert_eq!(find_transcript_budget(Some(16_384), ""), Some(37_152));
        assert_eq!(find_transcript_budget(None, "abc"), None);
        assert_eq!(find_transcript_budget(Some(1), "abc"), Some(0));
    }

    #[tokio::test]
    async fn a_transcript_becomes_a_typed_analysis() {
        let reply = json!({
            "title": "Q3 budget",
            "summary": { "overview": "We agreed the budget.", "keyDiscussionPoints": ["Budget"], "decisionsMade": [],
                "actionItems": [{ "text": "Send the report", "owner": "You", "dueDate": null }], "nextSteps": [] },
            "categories": ["Work", "Other"],
            "knowledge": { "entities": [{ "name": "Acme", "entity_type": "organization" }, { "name": "x", "entity_type": "thing" }], "relations": [] },
        });
        let mock = MockCompletionModel::from_turns([MockTurn::text(reply.to_string())]);
        let model = ProviderModel {
            model: mock.clone().into(),
            settings: Default::default(),
            schema_in_prompt: false,
        };
        let input = AnalysisInput {
            transcript: "[00:01] You: Let's agree the budget.".into(),
            categories: vec!["Work".into()],
            ..Default::default()
        };
        let analysis = analyze_meeting(&model, &input, None).await;
        let Ok(analysis) = analysis else {
            panic!("{analysis:?}");
        };
        assert_eq!(analysis.title, "Q3 budget");
        assert_eq!(analysis.categories, vec!["Work"]);
        assert_eq!(analysis.summary.action_items[0].owner.as_deref(), Some("You"));
        assert_eq!(analysis.knowledge.entities.len(), 1);
        let sent = mock.requests().remove(0);
        let prompt = sent.chat_history.last().map(|m| format!("{m:?}")).unwrap_or_default();
        assert!(prompt.contains("Transcript:\\n[00:01] You: Let's agree the budget."));
        assert!(
            sent.system_instructions()
                .is_some_and(|s| s.starts_with("You summarize a meeting"))
        );
    }

    #[tokio::test]
    async fn a_reply_with_no_summary_in_it_is_invalid_output() {
        let mock = MockCompletionModel::from_turns([MockTurn::text("{\"title\":\"x\"}")]);
        let model = ProviderModel {
            model: mock.into(),
            settings: Default::default(),
            schema_in_prompt: false,
        };
        let error = analyze_meeting(&model, &AnalysisInput::default(), None).await.err();
        assert_eq!(error.map(|e| e.code()), Some("invalid_output"));
    }
}
