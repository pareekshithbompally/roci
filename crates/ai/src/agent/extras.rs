//! A reply's title and follow-ups: one short structured call (`structured::generate_structured`, the one path every
//! structured job takes) to the chat's own model once the reply is done, given only the user's last message and the
//! reply's text. Its failure is logged and gives none; the reply itself is never touched.
//!
//! The output schema lives here too (the old chatExtras schema): the output holds exactly the fields a call asks for.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::TokenUsage;
use crate::providers::ProviderModel;
use crate::structured::{StructuredCall, generate_structured, make_chat_extras_schema};

use crate::prompts::chat_extras::build_chat_extras_prompt;
pub use crate::prompts::chat_extras::{ChatExtrasWant, SUGGESTION_COUNT, TITLE_RULES};
use crate::prompts::personalization::PromptPersonalization;

/// A new chat's title is at most this many characters.
pub const CHAT_TITLE_MAX_CHARS: usize = 30;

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

/// The extras call's output schema, as the old app's zod schema wrote it (`structured::make_chat_extras_schema`).
pub fn build_extras_schema(want: ChatExtrasWant) -> Value {
    crate::structured::make_json_schema(&crate::structured::make_chat_extras_schema(want))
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
fn read_extras(output: Value) -> crate::Result<(Option<String>, Vec<String>)> {
    let output: ExtrasOutput = serde_json::from_value(output)?;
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
    model: &ProviderModel,
    want: ChatExtrasWant,
    personalization: Option<&PromptPersonalization>,
    question: &str,
    answer: &str,
) -> ChatExtras {
    if !want.title && !want.suggestions {
        return ChatExtras::default();
    }
    let schema = make_chat_extras_schema(want);
    let (instructions, prompt) = build_chat_extras_prompt(want, personalization, question, answer);
    let call = StructuredCall {
        model,
        instructions,
        prompt,
        schema: &schema,
        shorter: None,
    };
    let read = match generate_structured(&call, None).await {
        Ok(reply) => read_extras(reply.output).map(|read| (read, reply.usage)),
        Err(error) => Err(error),
    };
    match read {
        Ok(((title, suggestions), usage)) => ChatExtras {
            title,
            suggestions,
            usage: Some(usage),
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

    fn chat_model(mock: &MockCompletionModel) -> ProviderModel {
        ProviderModel {
            model: mock.clone().into(),
            settings: Default::default(),
            schema_in_prompt: false,
        }
    }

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
        assert!(
            crate::prompts::chat_extras::make_chat_extras_instructions(title_only, None)
                .contains("2 to 6 words naming its specific subject")
        );
        assert!(
            !crate::prompts::chat_extras::make_chat_extras_instructions(title_only, None).contains("\"suggestions\"")
        );
        let suggestions_only = ChatExtrasWant {
            title: false,
            suggestions: true,
        };
        assert!(
            !crate::prompts::chat_extras::make_chat_extras_instructions(suggestions_only, None).contains("\"title\"")
        );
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
            &chat_model(&model),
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
            ask_chat_extras(&chat_model(&model), BOTH, None, "q", "a").await,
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
            ask_chat_extras(&chat_model(&model), none, None, "q", "a").await,
            ChatExtras::default()
        );
        assert_eq!(model.request_count(), 0);
    }
}
