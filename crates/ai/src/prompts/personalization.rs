//! Settings › Personalization as prompts state it: who the user is, their custom instructions (chat only), what they
//! approved the app to remember, and their custom vocabulary (the first terms in the user's priority order, within a
//! character budget) for every prompt.

use serde::{Deserialize, Serialize};

use super::join_present;

/// The most of the vocabulary a prompt states, in characters.
const VOCABULARY_PROMPT_CHARS: usize = 1000;
/// The most of the saved memories a chat's system prompt states, in characters (pinned first, then the newest); the
/// rest are found with find (in memories).
const MEMORY_PROMPT_CHARS: usize = 2000;

/// Who the user is, as prompts introduce them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct UserProfile {
    pub name: Option<String>,
    pub about: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResponseLength {
    Brief,
    #[default]
    Balanced,
    Detailed,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResponseTone {
    #[default]
    Default,
    Direct,
    Friendly,
    Formal,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResponseFormat {
    Prose,
    #[default]
    Auto,
    Structured,
}

/// How chat answers read; unset = the default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ResponsePreferences {
    pub length: Option<ResponseLength>,
    pub tone: Option<ResponseTone>,
    pub format: Option<ResponseFormat>,
}

/// The prompt texts the user may rewrite; each has a default in code that Reset restores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromptTemplateId {
    ChatStyle,
    ChatTitles,
    SummaryRules,
}

/// The user's rewrites of the prompt templates.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PromptTemplates {
    pub chat_style: Option<String>,
    pub chat_titles: Option<String>,
    pub summary_rules: Option<String>,
}

impl PromptTemplates {
    fn get(&self, id: PromptTemplateId) -> Option<&str> {
        match id {
            PromptTemplateId::ChatStyle => self.chat_style.as_deref(),
            PromptTemplateId::ChatTitles => self.chat_titles.as_deref(),
            PromptTemplateId::SummaryRules => self.summary_rules.as_deref(),
        }
    }
}

/// One saved memory, with the id the memory tools take.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MemoryLine {
    pub id: String,
    pub text: String,
}

/// What the user set in Personalization that a prompt states.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PromptPersonalization {
    /// The custom vocabulary's terms, in priority order.
    pub terms: Vec<String>,
    pub profile: Option<UserProfile>,
    pub responses: Option<ResponsePreferences>,
    pub custom_instructions: Option<String>,
    pub templates: Option<PromptTemplates>,
    /// Saved memories, pinned first then newest, with the ids the memory tools take (chat, while Memory is on).
    pub memories: Option<Vec<MemoryLine>>,
}

pub const NO_PERSONALIZATION: PromptPersonalization = PromptPersonalization {
    terms: Vec::new(),
    profile: None,
    responses: None,
    custom_instructions: None,
    templates: None,
    memories: None,
};

/// A prompt template as the builder states it: the user's rewrite, else its default.
pub fn get_template_text(
    personalization: &PromptPersonalization,
    id: PromptTemplateId,
    by_default: impl FnOnce() -> String,
) -> String {
    personalization
        .templates
        .as_ref()
        .and_then(|templates| templates.get(id))
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map_or_else(by_default, str::to_string)
}

/// Who reads the sections: chat writes for the user (all of them); a transcript task (the summary) reads the meeting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PersonalizationScope {
    Chat,
    Transcript,
}

/// The first items whose rendered texts, `gap` characters apart, fit `max_chars` (characters, not UTF-16 units): the
/// order is the user's priority, so the list stops at the first that doesn't fit.
fn find_within<T>(items: &[T], render: impl Fn(&T) -> String, max_chars: usize, gap: usize) -> &[T] {
    let mut used = 0;
    let overflow = items.iter().enumerate().position(|(index, item)| {
        used += if index == 0 { 0 } else { gap } + render(item).chars().count();
        used > max_chars
    });
    &items[..overflow.unwrap_or(items.len())]
}

/// The first terms whose comma-separated list fits `max_chars`.
pub fn find_terms_within(terms: &[String], max_chars: usize) -> Vec<String> {
    find_within(terms, String::clone, max_chars, 2).to_vec()
}

fn list_terms(terms: &[String]) -> String {
    find_terms_within(terms, VOCABULARY_PROMPT_CHARS).join(", ")
}

/// One sentence for a speech prompt (a model hearing audio); none while the list is empty.
pub fn make_terminology_hint(terms: &[String]) -> Option<String> {
    (!terms.is_empty()).then(|| {
        format!(
            "These names and terms may be spoken; write them exactly as spelled here: {}.",
            list_terms(terms)
        )
    })
}

fn make_terminology_section(terms: &[String]) -> Option<String> {
    (!terms.is_empty()).then(|| {
        format!(
            "## The user's terminology\n\nThe user spells these names and terms exactly like this: {}. Use these spellings, including where speech recognition wrote a similar-sounding word.",
            list_terms(terms)
        )
    })
}

/// A set text, trimmed; None when it is unset or blank.
fn trimmed(text: Option<&String>) -> Option<&str> {
    text.map(|t| t.trim()).filter(|t| !t.is_empty())
}

fn make_profile_section(profile: Option<&UserProfile>) -> Option<String> {
    let profile = profile.cloned().unwrap_or_default();
    let lines = join_present(
        [
            trimmed(profile.name.as_ref())
                .map(|name| format!("- Name: {name}. In a meeting transcript, \"You\" is them.")),
            trimmed(profile.about.as_ref()).map(|about| format!("- About them: {about}")),
        ],
        "\n",
    );
    (!lines.is_empty()).then(|| format!("## About the user\n\n{lines}"))
}

fn make_instructions_section(text: Option<&String>) -> Option<String> {
    trimmed(text).map(|text| {
        format!(
            "## The user's instructions\n\nFollow these in every answer, unless they conflict with the rules above:\n\n{text}"
        )
    })
}

fn make_memory_line(memory: &MemoryLine) -> String {
    format!("- ({}) {}", memory.id, memory.text)
}

/// What the user approved the app to remember, as many lines as fit the budget; the rest are left to find (in
/// memories) when the model has it.
fn make_memory_section(memories: Option<&Vec<MemoryLine>>, can_find: bool) -> Option<String> {
    let memories = memories.map_or(&[][..], Vec::as_slice);
    if memories.is_empty() {
        return None;
    }
    let mut lines: Vec<String> = find_within(memories, make_memory_line, MEMORY_PROMPT_CHARS, 1)
        .iter()
        .map(make_memory_line)
        .collect();
    let more = memories.len() - lines.len();
    if more > 0 && can_find {
        lines.push(format!("- {more} more saved: find them with find in memories."));
    }
    Some(format!(
        "## What you know\n\nAbout the user, and the people and things in their work; the user approved each. Use them where they help; don't repeat them back unasked.\n\n{}",
        lines.join("\n")
    ))
}

/// The sections a prompt carries for its scope (`can_find`: chat's model has `find`); none while nothing is set.
pub fn make_personalization_sections(
    personalization: &PromptPersonalization,
    scope: PersonalizationScope,
    can_find: bool,
) -> Option<String> {
    let chat = scope == PersonalizationScope::Chat;
    let sections = join_present(
        [
            make_profile_section(personalization.profile.as_ref()),
            chat.then(|| make_instructions_section(personalization.custom_instructions.as_ref()))
                .flatten(),
            chat.then(|| make_memory_section(personalization.memories.as_ref(), can_find))
                .flatten(),
            make_terminology_section(&personalization.terms),
        ],
        "\n\n",
    );
    (!sections.is_empty()).then_some(sections)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terms(list: &[&str]) -> Vec<String> {
        list.iter().map(|t| t.to_string()).collect()
    }

    #[test]
    fn terms_fit_their_budget_in_priority_order() {
        // "Acme, Bolt" is 10 characters; a third term would pass 12.
        assert_eq!(
            find_terms_within(&terms(&["Acme", "Bolt", "Cyan"]), 12),
            terms(&["Acme", "Bolt"])
        );
        assert_eq!(find_terms_within(&terms(&["Ünïcödé"]), 7), terms(&["Ünïcödé"]));
        assert!(find_terms_within(&terms(&["toolong"]), 3).is_empty());
    }

    #[test]
    fn nothing_set_states_nothing() {
        assert_eq!(
            make_personalization_sections(&NO_PERSONALIZATION, PersonalizationScope::Chat, true),
            None
        );
        assert_eq!(make_terminology_hint(&[]), None);
    }

    #[test]
    fn a_template_rewrite_wins_unless_blank() {
        let mut personalization = NO_PERSONALIZATION;
        personalization.templates = Some(PromptTemplates {
            chat_titles: Some("  Mine  ".into()),
            summary_rules: Some("   ".into()),
            ..Default::default()
        });
        assert_eq!(
            get_template_text(&personalization, PromptTemplateId::ChatTitles, || "x".into()),
            "Mine"
        );
        assert_eq!(
            get_template_text(&personalization, PromptTemplateId::SummaryRules, || "x".into()),
            "x"
        );
    }
}
