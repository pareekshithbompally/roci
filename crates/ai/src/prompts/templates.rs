//! Each editable prompt template's default text (what Reset to Default restores); the builders use the user's rewrite
//! when there is one. Chat Answer Style's default follows the user's response preferences.

use super::chat::make_answer_style_lines;
use super::chat_extras::TITLE_RULES;
use super::personalization::{PromptTemplateId, ResponsePreferences};
use super::transcription::SUMMARY_RULES;

pub fn get_prompt_template_default(id: PromptTemplateId, responses: Option<&ResponsePreferences>) -> String {
    match id {
        PromptTemplateId::ChatStyle => make_answer_style_lines(responses),
        PromptTemplateId::ChatTitles => TITLE_RULES.to_string(),
        PromptTemplateId::SummaryRules => SUMMARY_RULES.to_string(),
    }
}
