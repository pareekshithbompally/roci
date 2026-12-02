//! A reply's title and follow-ups: one short structured call to the chat's own model once the reply is done, given only the
//! user's last message and the reply's text. Its failure is logged and gives none; the reply itself is never touched.
//!
//! The output schema lives here too (the old chatExtras schema): the output holds exactly the fields a call asks for.

use rig_agent::AgentBuilder;
use rig_core::DynModel;
use rig_core::operation::Completion;
use rig_core::structured_output::json_in_text;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::TokenUsage;

// ── PROMPT TEXT → moves to ai::prompts at merge ──
// From src/core/ai/prompts/chatExtras.prompt.ts, byte-identical.

/// How a chat is named: the Chat Titles template's default.
pub const TITLE_RULES: &str = r#""title" names this conversation for a list of chats: 2 to 6 words naming its specific subject (a meeting, person, product, place or task), not the kind of request.
- "Q3 budget review", not "Question about the budget"; "Trip to Lisbon", not "Travel help".
- No filler words: Chat, Conversation, Question, Help, Discussion, Request.
- Sentence case, in the language the user writes in. No quotes, no emoji, no ending punctuation."#;

fn suggestion_rules() -> String {
    format!(
        r#""suggestions" holds {SUGGESTION_COUNT} short follow-ups the user might send next.
- Written as the user would type it: "Make it shorter", not "Would you like me to make it shorter?"
- Only what you can do here with your tools; never an action in the outside world (booking, buying, sending, calling).
- If your answer asked the user a question, suggest short answers to it.
- Different from each other and new: not a rewording of the question or something you already covered.
- Each under 12 words, in the language the user writes in."#
    )
}

/// The extras call's instructions: the rules for each field it asks for. `title_rules` is the user's Chat Titles template,
/// when they set one.
pub fn build_extras_instructions(want: ChatExtrasWant, title_rules: Option<&str>) -> String {
    let mut sections =
        vec!["You just answered the user's message below. Reply with only the fields asked for.".to_owned()];
    if want.title {
        sections.push(title_rules.unwrap_or(TITLE_RULES).to_owned());
    }
    if want.suggestions {
        sections.push(suggestion_rules());
    }
    sections.join("\n\n")
}

/// The extras call's input: the user's last message and the reply's text.
pub fn build_extras_input(question: &str, answer: &str) -> String {
    format!("## The user's message\n\n{question}\n\n## Your answer\n\n{answer}")
}

// ── end PROMPT TEXT ──

/// A new chat's title is at most this many characters.
pub const CHAT_TITLE_MAX_CHARS: usize = 30;
/// How many follow-ups a reply suggests.
pub const SUGGESTION_COUNT: usize = 3;

/// What the call after a reply asks for: a title (a new chat, while naming is on), follow-ups (while they're on).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ChatExtrasWant {
    pub title: bool,
    pub suggestions: bool,
}

/// A reply's title and follow-ups.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ChatExtras {
    /// None when not asked for or left empty.
    pub title: Option<String>,
    pub suggestions: Vec<String>,
    /// What the call used, for its usage row; none when no call was made.
    pub usage: Option<TokenUsage>,
}

/// The output schema for what `want` asks: a title, follow-ups, or both; no other field.
pub fn build_extras_schema(want: ChatExtrasWant) -> Value {
    let mut properties = serde_json::Map::new();
    if want.title {
        properties.insert(
            "title".into(),
            json!({
                "type": "string",
                "description": "2 to 6 words naming the conversation's specific subject, not the kind of request; sentence case, in the user's language; no quotes, no emoji, no ending punctuation."
            }),
        );
    }
    if want.suggestions {
        properties.insert(
            "suggestions".into(),
            json!({
                "type": "array",
                "items": { "type": "string", "minLength": 1, "description": "One follow-up, written as the user would type it." },
                "description": format!("Exactly {SUGGESTION_COUNT} follow-ups.")
            }),
        );
    }
    let required: Vec<&String> = properties.keys().collect();
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false
    })
}

/// At most `CHAT_TITLE_MAX_CHARS`, cut at a word; trailing punctuation dropped.
pub fn tidy_title(title: &str) -> String {
    let cut: String = if title.chars().count() > CHAT_TITLE_MAX_CHARS {
        let head: String = title.chars().take(CHAT_TITLE_MAX_CHARS).collect();
        // The last word goes with the blanks before it (it may have been cut through).
        let without_last = head.trim_end_matches(|c: char| !c.is_whitespace());
        if without_last.len() < head.len() && without_last.ends_with(char::is_whitespace) {
            without_last.trim_end().to_owned()
        } else {
            head
        }
    } else {
        title.to_owned()
    };
    cut.trim_end_matches(['.', '!', '?', '…']).trim().to_owned()
}

/// What the model sends back.
#[derive(Debug, Default, Deserialize)]
struct ExtrasOutput {
    title: Option<String>,
    suggestions: Option<Vec<String>>,
}

/// The reply's title and follow-ups from what the model sent; an empty follow-up fails the read.
fn read_extras(text: &str) -> crate::Result<(Option<String>, Vec<String>)> {
    let output: ExtrasOutput = json_in_text(text)?;
    let title = output.title.map(|t| tidy_title(t.trim())).filter(|t| !t.is_empty());
    let suggestions: Vec<String> = output
        .suggestions
        .unwrap_or_default()
        .iter()
        .map(|s| s.trim().to_owned())
        .collect();
    if suggestions.iter().any(String::is_empty) {
        return Err(crate::Error::InvalidOutput("an empty follow-up".into()));
    }
    Ok((title, suggestions.into_iter().take(SUGGESTION_COUNT).collect()))
}

/// Asks for exactly what `want` names; nothing (and no call) when both are off; never fails.
pub async fn ask_chat_extras(
    model: DynModel<Completion>,
    want: ChatExtrasWant,
    title_rules: Option<&str>,
    question: &str,
    answer: &str,
) -> ChatExtras {
    if !want.title && !want.suggestions {
        return ChatExtras::default();
    }
    let schema = match schemars::Schema::try_from(build_extras_schema(want)) {
        Ok(schema) => schema,
        Err(error) => {
            tracing::error!("Title and follow-ups schema: {error}");
            return ChatExtras::default();
        }
    };
    let agent = AgentBuilder::new(model)
        .preamble(build_extras_instructions(want, title_rules))
        .output_schema_raw(schema)
        .build();
    let response = match agent.prompt(build_extras_input(question, answer)).await {
        Ok(response) => response,
        Err(error) => {
            tracing::error!("Title and follow-ups failed: {error}");
            return ChatExtras::default();
        }
    };
    match read_extras(&response.output()) {
        Ok((title, suggestions)) => ChatExtras {
            title,
            suggestions,
            usage: Some(response.usage.into()),
        },
        Err(error) => {
            tracing::error!("Title and follow-ups failed: {error}");
            ChatExtras::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rig_agent::test_utils::{MockCompletionModel, MockTurn};

    const BOTH: ChatExtrasWant = ChatExtrasWant {
        title: true,
        suggestions: true,
    };

    #[test]
    fn asks_only_for_the_fields_wanted() {
        let title_only = ChatExtrasWant {
            title: true,
            suggestions: false,
        };
        assert!(build_extras_instructions(title_only, None).contains("2 to 6 words naming its specific subject"));
        assert!(!build_extras_instructions(title_only, None).contains("\"suggestions\""));
        let suggestions_only = ChatExtrasWant {
            title: false,
            suggestions: true,
        };
        assert!(!build_extras_instructions(suggestions_only, None).contains("\"title\""));
    }

    #[test]
    fn its_output_holds_exactly_the_fields_asked_for() {
        let keys = |want| {
            build_extras_schema(want)["properties"]
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(keys(BOTH), vec!["title", "suggestions"]);
        assert_eq!(
            keys(ChatExtrasWant {
                title: true,
                suggestions: false
            }),
            vec!["title"]
        );
        assert_eq!(
            keys(ChatExtrasWant {
                title: false,
                suggestions: true
            }),
            vec!["suggestions"]
        );
    }

    #[test]
    fn a_title_is_cut_to_thirty_characters_at_a_word() {
        assert_eq!(tidy_title("Q3 launch plan."), "Q3 launch plan");
        assert_eq!(
            tidy_title("Planning the quarterly offsite in Lisbon"),
            "Planning the quarterly"
        );
        assert!(tidy_title("Planning the quarterly offsite in Lisbon").chars().count() <= CHAT_TITLE_MAX_CHARS);
        assert_eq!(tidy_title(&"x".repeat(40)), "x".repeat(30));
    }

    #[tokio::test]
    async fn asks_the_chats_model_once_from_the_question_and_answer_and_tidies_what_comes_back() {
        let model = MockCompletionModel::text(
            r#"{"title":"Q3 launch plan.","suggestions":["Who owns it?","What is at risk?","Draft the email","One too many"]}"#,
        );
        let extras = ask_chat_extras(
            model.clone().into(),
            BOTH,
            None,
            "Plan the Q3 launch?",
            "Here is the plan.",
        )
        .await;
        assert_eq!(extras.title.as_deref(), Some("Q3 launch plan"));
        assert_eq!(
            extras.suggestions,
            vec!["Who owns it?", "What is at risk?", "Draft the email"]
        );
        assert_eq!(model.request_count(), 1);
        let request = &model.requests()[0];
        let sent = serde_json::to_string(&request.chat_history).unwrap();
        assert!(sent.contains("Plan the Q3 launch?") && sent.contains("Here is the plan."));
    }

    #[tokio::test]
    async fn gives_none_when_the_call_fails() {
        let model = MockCompletionModel::from_turns([MockTurn::error("rate limited")]);
        assert_eq!(
            ask_chat_extras(model.into(), BOTH, None, "q", "a").await,
            ChatExtras::default()
        );
    }

    #[tokio::test]
    async fn makes_no_call_when_nothing_is_wanted() {
        let model = MockCompletionModel::text("{}");
        let none = ChatExtrasWant {
            title: false,
            suggestions: false,
        };
        assert_eq!(
            ask_chat_extras(model.clone().into(), none, None, "q", "a").await,
            ChatExtras::default()
        );
        assert_eq!(model.request_count(), 0);
    }
}
