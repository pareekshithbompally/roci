//! The block a reply ends with: follow-ups the user might send next and, in a chat's first answer, the chat's name. One
//! answer, one call: the block is the last few tokens of the reply, and `agent::ending` takes it out as it streams. Its
//! rules are the same on every turn, so they never change the cached prompt.

use serde::{Deserialize, Serialize};

use super::join_present;
use super::personalization::{PromptPersonalization, PromptTemplateId, get_template_text};

/// How many follow-ups a reply suggests.
pub const SUGGESTION_COUNT: usize = 3;

/// What opens and closes the block.
pub const ENDING_OPEN: &str = "<next_steps>";
pub const ENDING_CLOSE: &str = "</next_steps>";
/// What leads the block's line naming the chat.
pub const TITLE_LABEL: &str = "title:";

/// What a reply ends with: the chat's name (while naming is on), follow-ups (while they're on).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ChatEnding {
    pub title: bool,
    pub suggestions: bool,
}

/// How a chat is named: the Chat Titles template's default.
pub const TITLE_RULES: &str = r#""title" names this conversation for a list of chats: at most 7 words naming its specific subject, a complete phrase (a meeting, person, product, place or task), not the kind of request.
- "Q3 budget review", not "Question about the budget"; "Trip to Lisbon", not "Travel help".
- No filler words: Chat, Conversation, Question, Help, Discussion, Request.
- Sentence case, in the language the user writes in. No quotes, no emoji, no ending punctuation."#;

const SUGGESTION_RULES: &str = r#"Each "- " line is a short follow-up the user might send next.
- Written as the user would type it: "Make it shorter", not "Would you like me to make it shorter?"
- Only what you can do here with your tools; never an action in the outside world (booking, buying, sending, calling).
- If your answer asked the user a question, suggest short answers to it.
- Different from each other and new: not a rewording of the question or something you already covered.
- Each under 12 words, in the language the user writes in."#;

/// The block `follow_ups` came in, put back in an earlier reply: a model that sees its answers without one stops writing it.
pub fn write_follow_ups(follow_ups: &[&str]) -> String {
    let lines: Vec<String> = follow_ups.iter().map(|text| format!("- {text}")).collect();
    format!("{ENDING_OPEN}\n{}\n{ENDING_CLOSE}", lines.join("\n"))
}

/// The system prompt's section on the block; None when a reply ends with nothing.
pub fn make_chat_ending(want: ChatEnding, personalization: &PromptPersonalization) -> Option<String> {
    let when = match (want.title, want.suggestions) {
        (false, false) => return None,
        (true, false) => "End only your first answer in this conversation",
        (_, true) => "End every answer",
    };
    let title_line = want.title.then(|| format!("{TITLE_LABEL} the conversation's name"));
    let follow_ups = want.suggestions.then(|| ["- a follow-up"; SUGGESTION_COUNT].join("\n"));
    let block = join_present(
        [
            Some(ENDING_OPEN.into()),
            title_line,
            follow_ups,
            Some(ENDING_CLOSE.into()),
        ],
        "\n",
    );
    let title_rules = want.title.then(|| {
        let only_first = want
            .suggestions
            .then(|| format!("Write the \"{TITLE_LABEL}\" line only in your first answer in this conversation."));
        let rules = get_template_text(personalization, PromptTemplateId::ChatTitles, || {
            TITLE_RULES.to_string()
        });
        join_present([only_first, Some(rules)], "\n")
    });
    join_present(
        [
            Some(format!(
                "How to end\n{when} with this block, after everything else and never before a tool call. The app takes it out and shows it as buttons, so don't mention it.\n{block}"
            )),
            title_rules,
            want.suggestions.then(|| SUGGESTION_RULES.to_string()),
        ],
        "\n\n",
    )
    .into()
}
