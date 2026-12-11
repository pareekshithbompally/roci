//! After a reply, one short structured call to the chat's own model names a new chat and/or suggests follow-ups; its
//! output's shape is `structured::make_chat_extras_schema(want)`. It reads only the user's last message and the reply,
//! never tools.

use serde::{Deserialize, Serialize};

use super::join_present;
use super::personalization::{NO_PERSONALIZATION, PromptPersonalization, PromptTemplateId, get_template_text};

/// How many follow-ups a reply suggests.
pub const SUGGESTION_COUNT: usize = 3;

/// What the call after a reply asks for: a title (a new chat, while naming is on), follow-ups (while they're on).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ChatExtrasWant {
    pub title: bool,
    pub suggestions: bool,
}

/// How a chat is named: the Chat Titles template's default.
pub const TITLE_RULES: &str = r#""title" names this conversation for a list of chats: at most 7 words naming its specific subject, a complete phrase (a meeting, person, product, place or task), not the kind of request.
- "Q3 budget review", not "Question about the budget"; "Trip to Lisbon", not "Travel help".
- No filler words: Chat, Conversation, Question, Help, Discussion, Request.
- Sentence case, in the language the user writes in. No quotes, no emoji, no ending punctuation."#;

fn make_suggestion_rules() -> String {
    format!(
        r#""suggestions" holds {SUGGESTION_COUNT} short follow-ups the user might send next.
- Written as the user would type it: "Make it shorter", not "Would you like me to make it shorter?"
- Only what you can do here with your tools; never an action in the outside world (booking, buying, sending, calling).
- If your answer asked the user a question, suggest short answers to it.
- Different from each other and new: not a rewording of the question or something you already covered.
- Each under 12 words, in the language the user writes in."#
    )
}

/// The extras call's instructions: the rules for each field it asks for.
pub fn make_chat_extras_instructions(want: ChatExtrasWant, personalization: Option<&PromptPersonalization>) -> String {
    let none = NO_PERSONALIZATION;
    let personalization = personalization.unwrap_or(&none);
    let title_rules = get_template_text(personalization, PromptTemplateId::ChatTitles, || {
        TITLE_RULES.to_string()
    });
    join_present(
        [
            Some("You just answered the user's message below. Reply with only the fields asked for.".to_string()),
            want.title.then_some(title_rules),
            want.suggestions.then(make_suggestion_rules),
        ],
        "\n\n",
    )
}

/// The extras call's input: the user's last message and the reply's text.
pub fn make_chat_extras_input(question: &str, answer: &str) -> String {
    format!("## The user's message\n\n{question}\n\n## Your answer\n\n{answer}")
}

/// The extras call's whole prompt: its instructions (the rules for each field asked for) and its input (the user's last
/// message and the reply's text).
pub fn build_chat_extras_prompt(
    want: ChatExtrasWant,
    personalization: Option<&PromptPersonalization>,
    question: &str,
    answer: &str,
) -> (String, String) {
    (
        make_chat_extras_instructions(want, personalization),
        make_chat_extras_input(question, answer),
    )
}
