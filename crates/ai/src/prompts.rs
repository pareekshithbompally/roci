//! The prompts: chat, chat extras (titles and follow-ups), our MCP server's instructions, meeting analysis,
//! personalization and templates, the transcript's reading guide, dates and times for prompts, and the @-mentioned
//! meetings as prompt text. Every builder writes the same text the app always sent for the same inputs.

pub mod chat;
pub mod chat_extras;
pub mod mcp_server;
pub mod meetings;
pub mod personalization;
pub mod schema_in_prompt;
pub mod templates;
pub mod temporal;
pub mod tool_results;
pub mod transcript;
pub mod transcription;

pub use chat::{
    ChatModalities, ChatPromptOptions, ChatToolset, FINAL_ANSWER_PROMPT, NO_TOOLS, TOOL_SEARCH_TOOL,
    make_attached_file_text, make_attached_meetings_text, make_chat_system_prompt, make_searchable_file_text,
    make_unreadable_file_text,
};
pub use chat_extras::{
    ChatExtrasWant, build_chat_extras_prompt, make_chat_extras_input, make_chat_extras_instructions,
};
pub use mcp_server::make_mcp_server_instructions;
pub use personalization::{
    NO_PERSONALIZATION, PersonalizationScope, PromptPersonalization, find_terms_within, make_personalization_sections,
    make_terminology_hint,
};
pub use schema_in_prompt::build_schema_in_prompt;
pub use templates::get_prompt_template_default;
pub use temporal::{format_chat_time_context, format_sent_at, format_temporal_context};
pub use transcript::{SPEAKER_NAMING, SPEAKERS, TRANSCRIPT_GUIDE};
pub use transcription::{
    MeetingContext, TranscriptionPromptOptions, UserNote, make_transcript_input, make_transcription_prompt,
};

/// The present parts, joined by `separator` (the TS `[…].filter(Boolean).join(…)`): an empty or missing part is left
/// out.
pub(crate) fn join_present(parts: impl IntoIterator<Item = Option<String>>, separator: &str) -> String {
    parts
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(separator)
}

/// Every builder against the text the TS builders wrote for the same inputs (`fixtures/expected.json`, written by the
/// old `src/core/ai/prompts` run under `TZ=Europe/Berlin`).
#[cfg(test)]
mod tests {
    use super::chat::make_answer_style_lines;
    use super::personalization::{
        MemoryLine, PromptTemplateId, PromptTemplates, ResponseFormat, ResponseLength, ResponsePreferences,
        ResponseTone, UserProfile,
    };
    use super::transcription::Participant;
    use super::*;
    use crate::structured::analysis::{TranscriptionRequestOptions, make_transcription_request};
    use jiff::tz::TimeZone;
    use roci_core::models::registry::spine::Modality;
    use serde_json::Value;

    const EXPECTED: &str = include_str!("prompts/fixtures/expected.json");

    /// The root Cargo.toml, whose `[workspace.metadata.identity]` holds the app's display name (docs/adr/0012).
    const WORKSPACE_MANIFEST: &str = include_str!("../../../Cargo.toml");

    /// The app's display name from the identity values, so these tests stay valid if the app is renamed.
    fn read_display_name() -> String {
        let identity = WORKSPACE_MANIFEST
            .split("[workspace.metadata.identity]")
            .nth(1)
            .expect("the root Cargo.toml has [workspace.metadata.identity]");
        identity
            .lines()
            .find_map(|line| line.trim().strip_prefix("display_name = "))
            .map(|value| value.trim_matches('"').to_string())
            .expect("the identity values name the display name")
    }

    /// The old builders' text for `name`, with the app's name (`{app_name}` in the fixture) filled in.
    fn expected(name: &str) -> String {
        let all: Value = serde_json::from_str(EXPECTED).unwrap_or_default();
        all[name]
            .as_str()
            .unwrap_or_default()
            .replace("{app_name}", &read_display_name())
    }

    fn berlin() -> TimeZone {
        TimeZone::get("Europe/Berlin").unwrap_or(TimeZone::UTC)
    }

    fn now() -> jiff::ZonedDateTime {
        jiff::civil::date(2026, 11, 20)
            .at(9, 5, 0, 0)
            .to_zoned_datetime(berlin())
            .unwrap_or_default()
    }

    fn full() -> PromptPersonalization {
        PromptPersonalization {
            terms: vec!["Acme".into(), "Priya Raman".into(), "Q3 Launch".into()],
            profile: Some(UserProfile {
                name: Some("  Pari ".into()),
                about: Some("Runs patient programs.".into()),
            }),
            responses: Some(ResponsePreferences {
                length: Some(ResponseLength::Detailed),
                tone: Some(ResponseTone::Friendly),
                format: Some(ResponseFormat::Structured),
            }),
            custom_instructions: Some(" Use metric units. ".into()),
            templates: None,
            memories: Some(vec![
                MemoryLine {
                    id: "m1".into(),
                    text: "Prefers short answers".into(),
                },
                MemoryLine {
                    id: "m2".into(),
                    text: "x".repeat(1990),
                },
            ]),
        }
    }

    #[test]
    fn chat_system_prompts_match_the_ts_text() {
        let time = format_chat_time_context(&berlin());
        let all = ChatToolset {
            meetings: true,
            web_search: true,
            image: true,
            audio: false,
            views: true,
            apps: vec!["Linear".into(), "Exa".into()],
            memory: true,
        };
        let personalization = full();
        let prompt = make_chat_system_prompt(&ChatPromptOptions {
            app_name: &read_display_name(),
            tools: &all,
            modalities: &ChatModalities {
                input: vec![Modality::Text, Modality::Image, Modality::Pdf],
                output: vec![Modality::Text],
            },
            meeting_count: 42,
            time_context: &time,
            personalization: Some(&personalization),
        });
        assert_eq!(prompt, expected("chat_all"));
        let none = make_chat_system_prompt(&ChatPromptOptions {
            app_name: &read_display_name(),
            tools: &NO_TOOLS,
            modalities: &ChatModalities {
                input: vec![Modality::Text],
                output: vec![Modality::Text, Modality::Vector],
            },
            meeting_count: 0,
            time_context: &time,
            personalization: None,
        });
        assert_eq!(none, expected("chat_none"));
        let styled = PromptPersonalization {
            templates: Some(PromptTemplates {
                chat_style: Some(" My style ".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let web = ChatToolset {
            web_search: true,
            ..Default::default()
        };
        let one = make_chat_system_prompt(&ChatPromptOptions {
            app_name: &read_display_name(),
            tools: &web,
            modalities: &ChatModalities {
                input: vec![Modality::Text, Modality::Audio, Modality::Video],
                output: vec![Modality::Text, Modality::Audio],
            },
            meeting_count: 1,
            time_context: &time,
            personalization: Some(&styled),
        });
        assert_eq!(one, expected("chat_one"));
    }

    #[test]
    fn chat_extras_prompts_match_the_ts_text() {
        let both = ChatExtrasWant {
            title: true,
            suggestions: true,
        };
        assert_eq!(make_chat_extras_instructions(both, None), expected("extras_both"));
        let titled = PromptPersonalization {
            templates: Some(PromptTemplates {
                chat_titles: Some("Name it well.".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let title = ChatExtrasWant {
            title: true,
            suggestions: false,
        };
        assert_eq!(
            make_chat_extras_instructions(title, Some(&titled)),
            expected("extras_title")
        );
        let suggestions = ChatExtrasWant {
            title: false,
            suggestions: true,
        };
        assert_eq!(
            make_chat_extras_instructions(suggestions, None),
            expected("extras_suggestions")
        );
        let (instructions, input) =
            build_chat_extras_prompt(both, None, "What did we decide?", "You agreed the budget.");
        assert_eq!(instructions, expected("extras_both"));
        assert_eq!(input, expected("extras_input"));
    }

    #[test]
    fn analysis_prompts_match_the_ts_text() {
        let temporal = format_temporal_context(&now());
        let categories = vec!["Work".to_string(), "Sales".to_string()];
        let context = MeetingContext {
            title: "Q3 sync".into(),
            participants: vec![
                Participant {
                    name: Some("Priya".into()),
                    email: Some("p@acme.com".into()),
                },
                Participant {
                    name: None,
                    email: Some("raj@acme.com".into()),
                },
                Participant::default(),
            ],
            scheduled_start: Some("2026-11-20T15:04:05Z".into()),
        };
        let noted_at = jiff::civil::date(2026, 11, 20)
            .at(23, 7, 0, 0)
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap_or_default();
        let notes = vec![UserNote {
            text: "Ask about Q3".into(),
            created_at: noted_at.timestamp().as_millisecond(),
        }];
        let personalization = full();
        let (prompt, _) = make_transcription_request(&TranscriptionRequestOptions {
            categories: &categories,
            meeting_context: Some(&context),
            user_notes: &notes,
            personalization: Some(&personalization),
            temporal_context: &temporal,
            time_zone: &berlin(),
        });
        assert_eq!(prompt, expected("analysis_full"));
        let (plain, _) = make_transcription_request(&TranscriptionRequestOptions {
            categories: &[],
            meeting_context: None,
            user_notes: &[],
            personalization: None,
            temporal_context: &temporal,
            time_zone: &berlin(),
        });
        assert_eq!(plain, expected("analysis_plain"));
    }

    #[test]
    fn small_builders_match_the_ts_text() {
        let style = ResponsePreferences {
            length: Some(ResponseLength::Brief),
            tone: Some(ResponseTone::Direct),
            format: Some(ResponseFormat::Prose),
        };
        assert_eq!(
            get_prompt_template_default(PromptTemplateId::ChatStyle, Some(&style)),
            expected("template_style")
        );
        assert_eq!(make_answer_style_lines(Some(&style)), expected("template_style"));
        assert_eq!(
            get_prompt_template_default(PromptTemplateId::SummaryRules, None),
            expected("template_rules")
        );
        assert_eq!(
            make_attached_file_text("notes.txt", "héllo 😀", Some(40)),
            expected("file_cut")
        );
        assert_eq!(
            make_attached_file_text("notes.txt", "hello", None),
            expected("file_whole")
        );
        assert_eq!(make_searchable_file_text("Plan.pdf", "doc-1"), expected("searchable"));
        assert_eq!(make_unreadable_file_text("a.bin"), expected("unreadable"));
        assert_eq!(make_attached_meetings_text("## Meeting: Sync"), expected("meetings"));
        assert_eq!(
            make_terminology_hint(&["Acme".into(), read_display_name()]),
            Some(expected("hint"))
        );
        assert_eq!(format_temporal_context(&now()), expected("temporal"));
        let sent = jiff::civil::date(2026, 11, 20)
            .at(22, 40, 0, 0)
            .to_zoned_datetime(berlin())
            .unwrap_or_default();
        assert_eq!(
            format_sent_at(sent.timestamp().as_millisecond(), &berlin()),
            expected("sent")
        );
    }
}
