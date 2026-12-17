//! The settings the chat's roci_settings tool reads and suggests: one catalogue of what may be changed, its values and
//! choices, each applied through the same update its Settings screen uses. What isn't listed here can't be changed from a
//! chat: API keys, trusting a server, running tools unasked, macOS access, and deleting anything.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use futures::future::BoxFuture;
use roci_ai::mcp::edit::{
    MAX_OUTPUT_OPTIONS, MAX_TOOL_CALLS_OPTIONS, McpChange, ServerEntry, TOOL_TIMEOUT_OPTIONS, TransportKind, mask_url,
    parse_servers_json, read_entry,
};
use roci_ai::mcp::pasted::{fill_keys, hold_back_keys, name_needed_keys};
use roci_ai::prompts::personalization::PromptTemplateId;
use roci_ai::tools::roci_settings::{
    NeededKey, ROCI_SETTINGS_TOOL, SettingChange, SettingEdit, SettingsAccess, SettingsChange,
};
use roci_core::models::registry::keys::{make_model_key, parse_model_key};
use roci_core::models::registry::spine::ModelJob;
use roci_core::settings::default_models::{ChatTool, DefaultModelsChange};
use roci_core::settings::general::{GeneralChange, MAX_IMPORTS_AT_ONCE, SILENCE_CHECK_OPTIONS};
use roci_core::settings::integrations::{IntegrationChange, IntegrationKind};
use roci_core::settings::notification_prefs::{MEETING_LEAD_MINUTES_OPTIONS, NotificationKind, NotificationsChange};
use roci_core::settings::storage::{RETENTION_DAYS_OPTIONS, RetentionClass, StorageChange};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::{ApiError, ApiResult, Backend, PersonalizationChange, PersonalizationProblem};

const ON: &str = "on";
const OFF: &str = "off";
/// A text setting as `read` lists it, in characters.
const MAX_READ_CHARS: usize = 1_500;

/// One setting's change, as its screen makes it.
enum SettingUpdate {
    Personalization(PersonalizationChange),
    Models(DefaultModelsChange),
    General(GeneralChange),
    Notifications(NotificationsChange),
    Integration(IntegrationKind, IntegrationChange),
    Storage(StorageChange),
    Mcp(McpChange),
}

/// The update for a value; None: the value isn't one it takes.
type MakeUpdate = Box<dyn Fn(Option<&str>) -> Option<SettingUpdate> + Send + Sync>;

/// One setting as it is now.
struct SettingRow {
    id: &'static str,
    /// The entry, for a setting that is a list.
    item: Option<String>,
    label: String,
    /// None: at its default, or nothing there.
    value: Option<String>,
    /// Each value it takes and its words; None: any text.
    choices: Option<Vec<(String, String)>>,
    /// Can be put back once changed.
    undoes: bool,
    update: MakeUpdate,
}

impl SettingRow {
    fn new(
        id: &'static str,
        label: impl Into<String>,
        value: Option<String>,
        update: impl Fn(Option<&str>) -> Option<SettingUpdate> + Send + Sync + 'static,
    ) -> Self {
        Self {
            id,
            item: None,
            label: label.into(),
            value: value.filter(|text| !text.is_empty()),
            choices: None,
            undoes: true,
            update: Box::new(update),
        }
    }

    /// A switch.
    fn switch(
        id: &'static str,
        label: impl Into<String>,
        on: bool,
        update: impl Fn(bool) -> SettingUpdate + Send + Sync + 'static,
    ) -> Self {
        Self::new(id, label, Some(name_switch(on)), move |value| {
            Some(update(value? == ON))
        })
        .with_choices([ON, OFF])
    }

    /// One of an enum's values, by their stored names.
    fn choice<T: Serialize + DeserializeOwned>(
        id: &'static str,
        label: &str,
        now: T,
        choices: impl IntoIterator<Item = T>,
        update: impl Fn(T) -> SettingUpdate + Send + Sync + 'static,
    ) -> Self {
        let name = |value: T| json!(value).as_str().unwrap_or_default().to_owned();
        Self::new(id, label, Some(name(now)), move |value| {
            serde_json::from_value(json!(value?)).ok().map(&update)
        })
        .with_choices(choices.into_iter().map(name).collect::<Vec<_>>())
    }

    /// One of some numbers.
    fn number<T: ToString + std::str::FromStr>(
        id: &'static str,
        label: &str,
        now: &T,
        choices: impl IntoIterator<Item = T>,
        update: impl Fn(T) -> SettingUpdate + Send + Sync + 'static,
    ) -> Self {
        Self::new(id, label, Some(now.to_string()), move |value| {
            value?.parse().ok().map(&update)
        })
        .with_choices(choices.into_iter().map(|n| n.to_string()).collect::<Vec<_>>())
    }

    fn with_choices<T: Into<String>>(mut self, choices: impl IntoIterator<Item = T>) -> Self {
        let choices = choices.into_iter().map(|choice| {
            let choice = choice.into();
            let words = make_words(&choice);
            (choice, words)
        });
        self.choices = Some(choices.collect());
        self
    }

    fn with_item(mut self, item: impl Into<String>) -> Self {
        self.item = Some(item.into());
        self
    }

    /// A value in the card's words.
    fn show(&self, value: &str) -> String {
        self.choices
            .iter()
            .flatten()
            .find(|(choice, _)| choice == value)
            .map_or_else(|| value.to_owned(), |(_, words)| words.clone())
    }

    /// The row as `read` lists it.
    fn describe(&self) -> String {
        let item = self.item.as_ref().map(|item| format!(" [{item}]")).unwrap_or_default();
        let value = self.value.as_deref().unwrap_or("not set");
        let mut line = format!(
            "- {}{item} ({}): {}",
            self.id,
            self.label,
            value.chars().take(MAX_READ_CHARS).collect::<String>()
        );
        if let Some(choices) = &self.choices {
            let choices: Vec<&str> = choices.iter().map(|(choice, _)| choice.as_str()).collect();
            let _ = write!(line, " — one of: {}", choices.join(", "));
        }
        line
    }
}

fn name_switch(on: bool) -> String {
    if on { ON } else { OFF }.to_owned()
}

/// `system_and_microphone` as "System and microphone".
fn make_words(value: &str) -> String {
    let text = value.replace('_', " ");
    let mut letters = text.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

/// The lists a section holds: how an entry is added, changed and removed.
fn describe_lists(section: &str) -> &'static str {
    match section {
        "saved_prompts" => "saved_prompt: item is the prompt's name, value its text. A new name adds one.",
        "vocabulary" => {
            "vocabulary_term: item is the term exactly as it should be spelled, value its mishearings separated by commas (may be empty). A new term adds one.\nspoken_language: item is a language code such as en or hi, value on or off."
        }
        "mcp_servers" => {
            "mcp_server: item is the server's name, value its JSON configuration. A new name adds it and connects to it once the user approves. Keys and headers are never shown here.\nmcp_server_on: item is a server's name, value on or off."
        }
        _ => "",
    }
}

const TEMPLATES: [(&str, &str, PromptTemplateId); 3] = [
    ("answer_style", "Chat Answer Style", PromptTemplateId::ChatStyle),
    ("chat_title_rules", "Chat Title Rules", PromptTemplateId::ChatTitles),
    ("summary_rules", "Summary Rules", PromptTemplateId::SummaryRules),
];

/// The section a setting is listed in.
fn find_section(setting: &str) -> &'static str {
    match setting {
        "saved_prompt" => "saved_prompts",
        "vocabulary_term" | "spoken_language" | "recognition_boost" => "vocabulary",
        "chat_model" | "summary_model" | "transcription_model" | "image_model" | "chat_titles" | "follow_ups" => {
            "default_models"
        }
        id if id.starts_with("tool_") => "chat_tools",
        id if id.starts_with("notify_") || id == "meeting_reminder_minutes" => "notifications",
        id if id.starts_with("integration_") => "integrations",
        id if id.starts_with("keep_") => "storage",
        id if id.starts_with("mcp_") => "mcp_servers",
        "hide_tool_calls"
        | "model_icons"
        | "capture_source"
        | "transcribe"
        | "imports_at_once"
        | "refine_search"
        | "recording_check_minutes" => "general",
        _ => "personalization",
    }
}

impl Backend {
    /// A section's settings as they are now.
    async fn list_setting_rows(&self, section: &str) -> ApiResult<Vec<SettingRow>> {
        match section {
            "personalization" => self.list_personalization_rows().await,
            "saved_prompts" | "vocabulary" => self.list_entry_rows(section).await,
            "default_models" => self.list_model_rows().await,
            "chat_tools" => self.list_tool_rows().await,
            "notifications" => self.list_notification_rows().await,
            "integrations" => self.list_integration_rows().await,
            "general" => self.list_general_rows().await,
            "storage" => self.list_storage_rows().await,
            _ => self.list_mcp_rows().await,
        }
    }

    async fn list_personalization_rows(&self) -> ApiResult<Vec<SettingRow>> {
        use PersonalizationChange as C;
        use SettingUpdate::Personalization as P;
        use roci_ai::prompts::personalization::{ResponseFormat, ResponseLength, ResponseTone};
        let view = self.get_personalization().await?;
        let text = |id, label: &str, now: String, change: fn(String) -> C| {
            SettingRow::new(id, label, Some(now), move |value| {
                Some(P(change(value.unwrap_or_default().to_owned())))
            })
        };
        let mut rows = vec![
            text("name", "Your Name", view.name, C::SetName),
            text("about_you", "About You", view.about, C::SetAbout),
            SettingRow::choice(
                "reply_length",
                "Reply Length",
                view.length,
                [
                    ResponseLength::Brief,
                    ResponseLength::Balanced,
                    ResponseLength::Detailed,
                ],
                |v| P(C::SetLength(v)),
            ),
            SettingRow::choice(
                "reply_tone",
                "Reply Tone",
                view.tone,
                [
                    ResponseTone::Default,
                    ResponseTone::Direct,
                    ResponseTone::Friendly,
                    ResponseTone::Formal,
                ],
                |v| P(C::SetTone(v)),
            ),
            SettingRow::choice(
                "reply_format",
                "Reply Format",
                view.format,
                [ResponseFormat::Prose, ResponseFormat::Auto, ResponseFormat::Structured],
                |v| P(C::SetFormat(v)),
            ),
            text(
                "custom_instructions",
                "Custom Instructions",
                view.custom_instructions,
                C::SetCustomInstructions,
            ),
            SettingRow::switch("memory", "Memory", view.memory_enabled, |on| P(C::SetMemoryEnabled(on))),
        ];
        for (id, label, template) in TEMPLATES {
            let now = view.templates.iter().find(|t| t.id == template);
            rows.push(SettingRow::new(
                id,
                label,
                now.filter(|t| t.edited).map(|t| t.text.clone()),
                move |value| {
                    Some(P(C::SetTemplate {
                        id: template,
                        text: value.map(str::to_owned),
                    }))
                },
            ));
        }
        Ok(rows)
    }

    /// The settings that are lists, a row an entry.
    async fn list_entry_rows(&self, section: &str) -> ApiResult<Vec<SettingRow>> {
        use SettingUpdate::Personalization as P;
        use roci_core::settings::personalization::RecognitionBoost as Boost;
        let view = self.get_personalization().await?;
        if section == "saved_prompts" {
            return Ok(view
                .saved_prompts
                .into_iter()
                .map(|prompt| make_prompt_row(prompt.name, Some((prompt.id, prompt.prompt))))
                .collect());
        }
        let mut rows = vec![SettingRow::choice(
            "recognition_boost",
            "Recognition Boost",
            view.recognition_boost,
            [Boost::Off, Boost::Light, Boost::Normal, Boost::Strong],
            |v| P(PersonalizationChange::SetRecognitionBoost(v)),
        )];
        rows.extend(
            view.languages
                .into_iter()
                .filter(|l| l.spoken)
                .map(|l| make_language_row(l.code, true)),
        );
        rows.extend(
            view.vocabulary
                .into_iter()
                .map(|entry| make_term_row(entry.term, Some(entry.sounds_like.join(", ")))),
        );
        Ok(rows)
    }

    async fn list_model_rows(&self) -> ApiResult<Vec<SettingRow>> {
        use DefaultModelsChange as C;
        use SettingUpdate::Models as M;
        let now = self.get_default_models().await?;
        let key = |model: &Option<_>| model.as_ref().map(make_model_key);
        let mut rows = Vec::new();
        for (id, label, job, value, change) in [
            (
                "chat_model",
                "Chat Model",
                ModelJob::Chat,
                Some(now.chat_model.clone()),
                (|key| C::SetChatModel(key)) as fn(String) -> C,
            ),
            (
                "summary_model",
                "Summary Model",
                ModelJob::Chat,
                Some(now.analyze_model.clone()),
                |key| C::SetAnalyzeModel(key),
            ),
            (
                "transcription_model",
                "Transcription Model",
                ModelJob::Transcribe,
                key(&now.transcription),
                |key| C::SetTranscriptionModel(parse_model_key(&key)),
            ),
            ("image_model", "Image Model", ModelJob::Image, key(&now.image), |key| {
                C::SetImageModel(parse_model_key(&key))
            }),
        ] {
            let mut row = SettingRow::new(id, label, value, move |value| Some(M(change(value?.to_owned()))));
            let offered = self.list_model_choices(job).await?;
            let ready = offered.groups.iter().flat_map(|group| &group.choices);
            row.choices = Some(
                ready
                    .map(|choice| (choice.value.clone(), choice.label.clone()))
                    .collect(),
            );
            rows.push(row);
        }
        rows.push(SettingRow::switch(
            "chat_titles",
            "Chat Titles",
            now.chat_titles,
            |on| M(C::SetChatTitles(on)),
        ));
        rows.push(SettingRow::switch(
            "follow_ups",
            "Suggested Follow-ups",
            now.follow_ups,
            |on| M(C::SetFollowUps(on)),
        ));
        Ok(rows)
    }

    async fn list_tool_rows(&self) -> ApiResult<Vec<SettingRow>> {
        let on = self.get_default_models().await?.chat_tools;
        Ok([
            (
                "tool_meetings",
                "Meetings & Chats",
                ChatTool::MeetingTools,
                on.meeting_tools,
            ),
            ("tool_todos", "To-dos", ChatTool::Todos, on.todos),
            ("tool_charts", "Charts & Tables", ChatTool::ResultViews, on.result_views),
            ("tool_web_search", "Web Search", ChatTool::WebSearch, on.web_search),
            ("tool_images", "Images", ChatTool::ImageGeneration, on.image_generation),
            ("tool_audio", "Audio", ChatTool::AudioGeneration, on.audio_generation),
            ("tool_apple_notes", "Apple Notes", ChatTool::AppleNotes, on.apple_notes),
            (
                "tool_apple_calendar",
                "Apple Calendar",
                ChatTool::AppleCalendar,
                on.apple_calendar,
            ),
        ]
        .map(|(id, label, tool, on)| {
            SettingRow::switch(id, format!("{label} in Chat"), on, move |on| {
                SettingUpdate::Models(DefaultModelsChange::SetChatTool { tool, on })
            })
        })
        .into())
    }

    async fn list_notification_rows(&self) -> ApiResult<Vec<SettingRow>> {
        use SettingUpdate::Notifications as N;
        let now = self.get_notifications().await?;
        let mut rows: Vec<SettingRow> = now
            .kinds
            .iter()
            .filter(|offer| offer.available)
            .map(|offer| {
                let kind = offer.kind;
                let (id, label) = name_notification(kind);
                SettingRow::switch(id, label, now.prefs.is_on(kind), move |on| {
                    N(NotificationsChange::SetKind { kind, on })
                })
            })
            .collect();
        rows.push(SettingRow::number(
            "meeting_reminder_minutes",
            "Minutes Before a Meeting",
            &now.prefs.meeting_lead_minutes,
            MEETING_LEAD_MINUTES_OPTIONS,
            |minutes| N(NotificationsChange::SetMeetingLeadMinutes(minutes)),
        ));
        Ok(rows)
    }

    /// Turning one on can need macOS's permission, which only its screen asks for: here it turns on once it is allowed.
    async fn list_integration_rows(&self) -> ApiResult<Vec<SettingRow>> {
        let mut rows = Vec::new();
        for (id, label, kind) in [
            ("integration_calendar", "Calendar", IntegrationKind::Calendar),
            ("integration_reminders", "Reminders", IntegrationKind::Reminders),
            ("integration_apple_notes", "Apple Notes", IntegrationKind::AppleNotes),
            ("integration_spotlight", "Spotlight", IntegrationKind::Spotlight),
        ] {
            let on = self.get_integration(kind).await?.enabled;
            let row = SettingRow::switch(id, label, on, move |on| {
                SettingUpdate::Integration(kind, IntegrationChange::SetEnabled(on))
            });
            rows.push(if kind == IntegrationKind::Spotlight {
                row
            } else {
                // Off can't be put back from here either: on again is its screen's.
                SettingRow { undoes: false, ..row }.with_choices([OFF])
            });
        }
        Ok(rows)
    }

    async fn list_general_rows(&self) -> ApiResult<Vec<SettingRow>> {
        use GeneralChange as C;
        use SettingUpdate::General as G;
        use roci_core::recording::CaptureSource as Source;
        use roci_core::settings::general::Transcribe;
        let now = self.get_general().await?;
        let minutes = now
            .silence_check_minutes
            .map_or_else(|| OFF.to_owned(), |m| m.to_string());
        Ok(vec![
            SettingRow::switch("hide_tool_calls", "Hide Tool Activity", now.hide_tool_calls, |on| {
                G(C::SetHideToolCalls(on))
            }),
            SettingRow::switch("model_icons", "Model Icons", now.show_model_avatars, |on| {
                G(C::SetShowModelAvatars(on))
            }),
            SettingRow::switch("refine_search", "Refine Search Results", now.refine_search, |on| {
                G(C::SetRefineSearch(on))
            }),
            SettingRow::choice(
                "capture_source",
                "What Recordings Capture",
                now.capture_source,
                [Source::System, Source::Microphone, Source::SystemAndMicrophone],
                |v| G(C::SetCaptureSource(v)),
            ),
            SettingRow::choice(
                "transcribe",
                "When Recordings Are Transcribed",
                now.transcribe,
                [Transcribe::Live, Transcribe::After, Transcribe::Manual],
                |v| G(C::SetTranscribe(v)),
            ),
            SettingRow::number(
                "imports_at_once",
                "Imports at Once",
                &now.imports_at_once(),
                1..=MAX_IMPORTS_AT_ONCE,
                |n| G(C::SetImportsAtOnce(n)),
            ),
            SettingRow::new(
                "recording_check_minutes",
                "Recording Check, Minutes of Silence",
                Some(minutes),
                |value| {
                    let minutes = match value? {
                        OFF => None,
                        minutes => Some(minutes.parse().ok()?),
                    };
                    Some(G(C::SetSilenceCheckMinutes(minutes)))
                },
            )
            .with_choices(
                SILENCE_CHECK_OPTIONS
                    .map(|m| m.to_string())
                    .into_iter()
                    .chain([OFF.into()]),
            ),
        ])
    }

    async fn list_storage_rows(&self) -> ApiResult<Vec<SettingRow>> {
        const FOREVER: &str = "forever";
        let now = self.get_storage_settings().await?;
        Ok(now
            .retention
            .iter()
            .map(|kept| {
                let class = kept.class;
                let (id, label) = match class {
                    RetentionClass::Meetings => ("keep_meetings", "Meetings"),
                    RetentionClass::Recordings => ("keep_recordings", "Recordings"),
                    RetentionClass::Chats => ("keep_chats", "Chats"),
                    RetentionClass::Images => ("keep_images", "Images"),
                    RetentionClass::Dictations => ("keep_dictations", "Dictations"),
                };
                let days = kept.days.map_or_else(|| FOREVER.to_owned(), |days| days.to_string());
                // A shorter period deletes files, which a chat never does: only a longer one is offered.
                let longer = RETENTION_DAYS_OPTIONS
                    .into_iter()
                    .filter(|days| kept.days.is_some_and(|now| *days > now))
                    .map(|days| days.to_string())
                    .chain([FOREVER.to_owned()]);
                let row = SettingRow::new(id, format!("Keep {label}, Days"), Some(days), move |value| {
                    let days = match value? {
                        FOREVER => None,
                        days => Some(days.parse().ok()?),
                    };
                    Some(SettingUpdate::Storage(StorageChange::SetRetention { class, days }))
                })
                .with_choices(longer);
                SettingRow { undoes: false, ..row }
            })
            .collect())
    }

    async fn list_mcp_rows(&self) -> ApiResult<Vec<SettingRow>> {
        use SettingUpdate::Mcp as M;
        let now = self.get_mcp_settings().await?;
        let limits = now.limits;
        let mut rows = vec![
            SettingRow::number(
                "mcp_tool_timeout",
                "MCP Tool Timeout, Seconds",
                &limits.tool_timeout_seconds,
                TOOL_TIMEOUT_OPTIONS,
                |n| M(McpChange::SetToolTimeout(n)),
            ),
            SettingRow::number(
                "mcp_max_tool_calls",
                "Tool Calls per Reply",
                &limits.max_tool_calls,
                MAX_TOOL_CALLS_OPTIONS,
                |n| M(McpChange::SetMaxToolCalls(n)),
            ),
            SettingRow::number(
                "mcp_max_output",
                "Longest Tool Result, Characters (0: No Limit)",
                &limits.max_output_chars,
                MAX_OUTPUT_OPTIONS,
                |n| M(McpChange::SetMaxOutput(n)),
            ),
        ];
        rows.extend(now.servers.into_iter().map(|server| {
            let name = server.row.name;
            let label = format!("MCP Server “{name}”");
            SettingRow::switch("mcp_server_on", label, server.row.active, {
                let name = name.clone();
                move |on| M(McpChange::SetActive { name: name.clone(), on })
            })
            .with_item(name)
        }));
        Ok(rows)
    }

    /// The setting `edit` names, as it is now; a new entry of a list starts empty.
    async fn find_setting(&self, edit: &SettingEdit) -> ApiResult<Result<SettingRow, String>> {
        let section = find_section(&edit.setting);
        let item = edit.item.as_deref();
        let found = self.list_setting_rows(section).await?.into_iter().find(|row| {
            row.id == edit.setting
                && match (&row.item, item) {
                    (Some(listed), Some(item)) => listed.to_lowercase() == item.to_lowercase(),
                    (None, _) => true,
                    _ => false,
                }
        });
        if let Some(row) = found {
            return Ok(Ok(row));
        }
        let Some(item) = item.map(str::to_owned) else {
            return Ok(Err(format!(
                "there is no such setting, or it needs an item; read {section} for the ids"
            )));
        };
        Ok(match edit.setting.as_str() {
            "saved_prompt" => Ok(make_prompt_row(item, None)),
            "vocabulary_term" => Ok(make_term_row(item, None)),
            "spoken_language" => Ok(make_language_row(item, false)),
            _ => Err(format!("there is no “{item}”; read {section} for what there is")),
        })
    }

    /// `edit` checked against what is saved now, with what puts it back.
    async fn plan_setting(&self, edit: SettingEdit, chat_id: Option<&str>) -> ApiResult<Result<SettingChange, String>> {
        if edit.setting == "mcp_server" {
            return self.plan_server(edit, chat_id).await;
        }
        let row = match self.find_setting(&edit).await? {
            Ok(row) => row,
            Err(problem) => return Ok(Err(problem)),
        };
        if row.item.is_some() && row.value.is_none() && edit.value.is_none() {
            return Ok(Err("there is nothing to remove".into()));
        }
        if let Err(problem) = check_value(&row, edit.value.as_deref()) {
            return Ok(Err(problem));
        }
        Ok(Ok(SettingChange {
            section: find_section(&edit.setting).into(),
            before: row.value.as_deref().map(|value| row.show(value)),
            // A list's entry can be empty (a term with no mishearings); any other setting then has none.
            after: edit
                .value
                .as_deref()
                .filter(|value| row.item.is_some() || !value.is_empty())
                .map(|value| row.show(value)),
            undo: (row.undoes && (row.choices.is_none() || row.value.is_some())).then(|| SettingEdit {
                setting: edit.setting.clone(),
                item: row.item.clone(),
                value: row.value.clone(),
            }),
            label: row.label,
            runs: None,
            needs: Vec::new(),
            left_out: false,
            edit: SettingEdit { item: row.item, ..edit },
        }))
    }

    /// An MCP server to add, change or remove: what it runs, and the keys it needs by name alone.
    async fn plan_server(&self, edit: SettingEdit, chat_id: Option<&str>) -> ApiResult<Result<SettingChange, String>> {
        let Some(name) = edit.item.clone() else {
            return Ok(Err("give the server's name in item".into()));
        };
        let now = self.get_mcp_settings().await?;
        let saved = now.servers.iter().find(|server| server.row.name == name);
        let label = format!("MCP Server “{name}”");
        // Its variables may be keys: only its command or address is shown.
        let before = saved.map(|server| describe_server(&server.row.entry).0);
        let Some(value) = &edit.value else {
            return Ok(match before {
                Some(before) => Ok(SettingChange {
                    section: find_section(&edit.setting).into(),
                    label,
                    before: Some(before),
                    after: None,
                    runs: None,
                    needs: Vec::new(),
                    undo: None,
                    left_out: false,
                    edit,
                }),
                None => Err(format!("there is no server “{name}”")),
            });
        };
        let mut entry = match read_server_json(&name, value) {
            Ok(entry) => entry,
            Err(problem) => return Ok(Err(problem)),
        };
        let held = chat_id.map(|id| self.inner.pasted_keys.read(id)).unwrap_or_default();
        let saved_keys = saved
            .map(|server| list_saved_keys(&server.row.entry, &read_entry(&entry)))
            .unwrap_or_default();
        let needs = name_needed_keys(&mut entry)
            .into_iter()
            .map(|name| NeededKey {
                held: held.contains_key(&name) || saved_keys.contains_key(&name),
                name,
            })
            .collect();
        let (short, runs) = describe_server(&read_entry(&entry));
        Ok(Ok(SettingChange {
            section: find_section(&edit.setting).into(),
            label,
            before,
            after: Some(short),
            runs: Some(runs),
            needs,
            // Its old entry holds keys, so it isn't kept to be put back; a new one is undone by removing it.
            undo: saved.is_none().then(|| SettingEdit {
                value: None,
                ..edit.clone()
            }),
            left_out: false,
            edit: SettingEdit {
                value: Some(entry.to_string()),
                ..edit
            },
        }))
    }

    /// Makes the card's changes, those left out aside, with the `keys` typed on it. What couldn't be applied is kept as
    /// its problem; when nothing could, it is the error.
    pub(crate) async fn apply_settings(
        &self,
        mut change: SettingsChange,
        keys: BTreeMap<String, String>,
    ) -> ApiResult<SettingsChange> {
        let chat_id = change.chat_id.clone().unwrap_or_default();
        let mut problems = Vec::new();
        let mut applied = 0;
        for one in change.changes.iter().filter(|one| !one.left_out) {
            match self.apply_setting(&one.edit, &chat_id, &keys).await? {
                None => applied += 1,
                Some(problem) => problems.push(format!("{}: {problem}", one.label)),
            }
        }
        if applied == 0 && !problems.is_empty() && change.changes.iter().all(|one| one.runs.is_none()) {
            return Err(ApiError::new("invalid_input", problems.join("\n")));
        }
        change.problem = (!problems.is_empty()).then(|| problems.join("\n"));
        Ok(change)
    }

    /// Puts back what a card changed.
    pub(crate) async fn undo_settings_change(&self, change: &SettingsChange) -> ApiResult<()> {
        for one in change.changes.iter().filter(|one| !one.left_out).rev() {
            if let Some(undo) = &one.undo
                && let Some(problem) = self.apply_setting(undo, "", &BTreeMap::new()).await?
            {
                return Err(ApiError::new("invalid_input", format!("{}: {problem}", one.label)));
            }
        }
        Ok(())
    }

    /// Makes one change; Some: why it didn't take.
    async fn apply_setting(
        &self,
        edit: &SettingEdit,
        chat_id: &str,
        keys: &BTreeMap<String, String>,
    ) -> ApiResult<Option<String>> {
        if edit.setting == "mcp_server" {
            return self.save_server(edit, chat_id, keys).await;
        }
        let row = match self.find_setting(edit).await? {
            Ok(row) => row,
            Err(problem) => return Ok(Some(problem)),
        };
        // Checked again: what it takes may have changed since the card was shown.
        if let Err(problem) = check_value(&row, edit.value.as_deref()) {
            return Ok(Some(problem));
        }
        match (row.update)(edit.value.as_deref()) {
            Some(update) => self.make_setting_update(update).await,
            None => Ok(Some("that value isn't one it takes".into())),
        }
    }

    /// Saves the server with its keys filled in (those typed on the card, then the message's, then the saved ones) and
    /// connects it; Some: why it didn't. What it runs is new, so it asks before it runs whatever it was trusted with.
    async fn save_server(
        &self,
        edit: &SettingEdit,
        chat_id: &str,
        typed: &BTreeMap<String, String>,
    ) -> ApiResult<Option<String>> {
        let name = edit.item.clone().unwrap_or_default();
        let Some(value) = &edit.value else {
            return self
                .make_setting_update(SettingUpdate::Mcp(McpChange::DeleteServer(name)))
                .await;
        };
        let now = self.get_mcp_settings().await?;
        let entry: Value = serde_json::from_str(value).unwrap_or_default();
        let mut keys = now
            .servers
            .iter()
            .find(|server| server.row.name == name)
            .map(|server| list_saved_keys(&server.row.entry, &read_entry(&entry)))
            .unwrap_or_default();
        keys.extend(self.inner.pasted_keys.read(chat_id));
        keys.extend(
            typed
                .iter()
                .filter(|(_, key)| !key.trim().is_empty())
                .map(|(n, k)| (n.clone(), k.clone())),
        );
        let filled = fill_keys(&entry, &keys).map_err(|missing| {
            ApiError::new(
                "invalid_input",
                format!("{missing} is no longer here: send the configuration again"),
            )
        })?;
        self.update_mcp(McpChange::SetTrusted {
            name: name.clone(),
            on: false,
        })
        .await?;
        let save = McpChange::SaveServer {
            name,
            previous: None,
            entry: ServerEntry {
                allow_screen_code: false,
                ..read_entry(&filled)
            },
        };
        let problem = self.make_setting_update(SettingUpdate::Mcp(save)).await?;
        Ok(problem.map(|problem| hide_keys(&problem, &keys)))
    }

    async fn make_setting_update(&self, update: SettingUpdate) -> ApiResult<Option<String>> {
        match update {
            SettingUpdate::Personalization(change) => {
                return Ok(self.update_personalization(change).await?.map(describe_problem));
            }
            SettingUpdate::Mcp(change) => {
                let failures = self.update_mcp(change).await?.failures;
                return Ok(failures.into_iter().next().map(|failure| failure.message));
            }
            SettingUpdate::Models(change) => self.update_default_models(change).await?,
            SettingUpdate::General(change) => self.update_general(change).await?,
            SettingUpdate::Notifications(change) => self.update_notifications(change).await?,
            SettingUpdate::Integration(kind, change) => self.update_integration(kind, change).await?,
            SettingUpdate::Storage(change) => self.update_storage(change).await?,
        }
        Ok(None)
    }
}

fn make_prompt_row(name: String, saved: Option<(String, String)>) -> SettingRow {
    let (id, prompt) = saved.unzip();
    let label = format!("Saved Prompt “{name}”");
    let item = name.clone();
    SettingRow::new("saved_prompt", label, prompt, move |value| {
        Some(SettingUpdate::Personalization(match (value, &id) {
            (Some(prompt), _) => PersonalizationChange::SavePrompt {
                id: id.clone(),
                name: name.clone(),
                prompt: prompt.to_owned(),
            },
            (None, id) => PersonalizationChange::DeletePrompt(id.clone()?),
        }))
    })
    .with_item(item)
}

/// `sounds_like`: its spellings while it is saved, even none.
fn make_term_row(term: String, sounds_like: Option<String>) -> SettingRow {
    let saved = sounds_like.is_some();
    let label = format!("Vocabulary “{term}”");
    let item = term.clone();
    let row = SettingRow::new("vocabulary_term", label, None, move |value| {
        Some(SettingUpdate::Personalization(match value {
            Some(sounds_like) => PersonalizationChange::SaveTerm {
                previous: saved.then(|| term.clone()),
                term: term.clone(),
                sounds_like: sounds_like.to_owned(),
            },
            None => PersonalizationChange::DeleteTerm(term.clone()),
        }))
    });
    SettingRow {
        value: sounds_like,
        ..row
    }
    .with_item(item)
}

fn make_language_row(code: String, spoken: bool) -> SettingRow {
    let label = format!("Language You Speak ({code})");
    let item = code.clone();
    SettingRow::switch("spoken_language", label, spoken, move |spoken| {
        SettingUpdate::Personalization(PersonalizationChange::SetLanguageSpoken {
            code: code.clone(),
            spoken,
        })
    })
    .with_item(item)
}

fn name_notification(kind: NotificationKind) -> (&'static str, &'static str) {
    match kind {
        NotificationKind::MeetingReminders => ("notify_meetings", "Meeting Reminders"),
        NotificationKind::DetectedCalls => ("notify_calls", "Detected Calls"),
        NotificationKind::RecordingReady => ("notify_recordings", "Recording Ready"),
        NotificationKind::HexImports => ("notify_hex_imports", "Hex Imports"),
        NotificationKind::ModelDownloads => ("notify_downloads", "Model Downloads"),
        NotificationKind::ChatReplies => ("notify_replies", "Chat Replies"),
        NotificationKind::TodoReminders => ("notify_todos", "To-do Reminders"),
        NotificationKind::Dictations => ("notify_dictations", "Dictations"),
    }
}

/// Whether the setting takes `value`; the Err says what it takes.
fn check_value(row: &SettingRow, value: Option<&str>) -> Result<(), String> {
    let Some(choices) = &row.choices else {
        return Ok(());
    };
    if choices.iter().any(|(choice, _)| Some(choice.as_str()) == value) {
        return Ok(());
    }
    let listed: Vec<&str> = choices.iter().map(|(choice, _)| choice.as_str()).collect();
    let access = if row.id.starts_with("integration_") {
        " (turning it on asks for macOS access, which the user does in Settings › Integrations)"
    } else {
        ""
    };
    Err(format!("give one of: {}{access}", listed.join(", ")))
}

/// The server's entry in the JSON a call gives: the entry alone, or one server under its name.
fn read_server_json(name: &str, text: &str) -> Result<Value, String> {
    let given: Value = serde_json::from_str(text).map_err(|error| format!("its value isn't JSON: {error}"))?;
    let inner = given.get("mcpServers").unwrap_or(&given);
    let entry = match inner.as_object() {
        Some(fields) if fields.contains_key("command") || fields.contains_key("url") => inner,
        Some(fields) if fields.len() == 1 => fields.values().next().unwrap_or(inner),
        _ => return Err("give one server's configuration, with its command or its url".into()),
    };
    let checked = parse_servers_json(&json!({ name: entry }).to_string())
        .map_err(|_| "its configuration isn't valid: it needs a command, or a type (http or sse) and url".to_owned())?;
    let entry = checked.get(name).cloned().unwrap_or_default();
    let read = read_entry(&entry);
    let usable = match read.kind {
        TransportKind::Stdio => !read.command.trim().is_empty(),
        _ => read.url.starts_with("https://") || read.url.starts_with("http://"),
    };
    if usable {
        Ok(entry)
    } else {
        Err("it needs a command, or a url starting with https://".into())
    }
}

/// What a server is, short (its program or host) and in full (the command line or address, then what
/// it is given), with no key in either: the entry's own keys are named by `name_needed_keys` first.
fn describe_server(entry: &ServerEntry) -> (String, String) {
    let with = |line: &str, pairs: &[(String, String)]| {
        // A key still to fill in is asked for by name under it.
        let shown = pairs.iter().filter(|(_, value)| !value.contains("{{"));
        std::iter::once(line.to_owned())
            .chain(shown.map(|(name, value)| format!("{name}={value}")))
            .collect::<Vec<_>>()
            .join("\n")
    };
    if entry.kind != TransportKind::Stdio {
        let url = mask_url(&entry.url);
        let short = url.split(['?', '#']).next().unwrap_or_default().to_owned();
        return (short, with(&url, &entry.headers));
    }
    let line = std::iter::once(entry.command.as_str())
        .chain(entry.args.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(" ");
    let shown = hold_back_keys(&format!("mcp {line}")).0;
    let shown = shown.trim_start_matches("mcp ").to_owned();
    let full = with(&shown, &entry.env);
    (shown, full)
}

/// A saved server's variables and headers, for a change that keeps all it runs: its keys never go to another program,
/// package or address unasked.
fn list_saved_keys(saved: &ServerEntry, new: &ServerEntry) -> BTreeMap<String, String> {
    if (&saved.command, &saved.args, &saved.url) != (&new.command, &new.args, &new.url) {
        return BTreeMap::new();
    }
    saved.env.iter().chain(&saved.headers).cloned().collect()
}

/// `text` with every one of `keys` replaced by its name: a server's failure can quote the address or command it ran.
fn hide_keys(text: &str, keys: &BTreeMap<String, String>) -> String {
    keys.iter()
        .filter(|(_, key)| !key.trim().is_empty())
        .fold(text.to_owned(), |text, (name, key)| text.replace(key.trim(), name))
}

/// Why Personalization refused a value, for the card and the model.
fn describe_problem(problem: PersonalizationProblem) -> String {
    use PersonalizationProblem as P;
    match problem {
        P::TooLong { max } | P::TermTooLong { max, .. } => format!("it is longer than {max} characters"),
        P::EmptyTerm => "the term is empty".into(),
        P::TooManySpellings { max } => format!("a term takes at most {max} spellings"),
        P::TooManyTerms { max } => format!("the vocabulary takes at most {max} terms"),
        P::DuplicateTerm { term } => format!("“{term}” is there already"),
        P::PromptNeedsNameAndText => "a prompt needs a name and text".into(),
        P::TooManyPrompts { max } => format!("at most {max} prompts are kept"),
    }
}

/// The catalogue as the tool uses it.
pub(crate) struct SettingsCatalog(pub(crate) Backend);

fn to_tool_error(error: ApiError) -> roci_ai::Error {
    roci_ai::Error::Tool {
        tool: ROCI_SETTINGS_TOOL.into(),
        message: error.message,
    }
}

impl SettingsAccess for SettingsCatalog {
    fn read_section<'a>(&'a self, section: &'a str) -> BoxFuture<'a, roci_ai::Result<String>> {
        Box::pin(async move {
            let rows = self.0.list_setting_rows(section).await.map_err(to_tool_error)?;
            let lines: Vec<String> = rows.iter().map(SettingRow::describe).collect();
            Ok([lines.join("\n"), describe_lists(section).to_owned()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join("\n\n"))
        })
    }

    fn plan_change<'a>(
        &'a self,
        edit: SettingEdit,
        chat_id: Option<&'a str>,
    ) -> BoxFuture<'a, roci_ai::Result<Result<SettingChange, String>>> {
        Box::pin(async move { self.0.plan_setting(edit, chat_id).await.map_err(to_tool_error) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::start_test_backend;

    fn edit(setting: &str, item: Option<&str>, value: Option<&str>) -> SettingEdit {
        SettingEdit {
            setting: setting.into(),
            item: item.map(str::to_owned),
            value: value.map(str::to_owned),
        }
    }

    /// Plans `edits` as one card, as the tool does.
    async fn plan(backend: &Backend, edits: Vec<SettingEdit>) -> SettingsChange {
        let mut changes = Vec::new();
        for edit in edits {
            changes.push(backend.plan_setting(edit, Some("chat")).await.unwrap().unwrap());
        }
        SettingsChange {
            changes,
            chat_id: Some("chat".into()),
            problem: None,
        }
    }

    /// Every section reads, every id leads back to its section, and its value now is one it takes.
    #[tokio::test]
    async fn every_setting_listed_can_be_found_again() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_test_backend(dir.path()).await;
        for section in roci_ai::tools::roci_settings::SETTINGS_SECTIONS {
            for row in backend.list_setting_rows(section).await.unwrap() {
                assert_eq!(find_section(row.id), section, "{}", row.id);
                assert!(!row.label.is_empty());
            }
        }
        let listed = SettingsCatalog(backend).read_section("personalization").await.unwrap();
        assert!(
            listed.contains("- reply_tone (Reply Tone): default — one of: default, direct"),
            "{listed}"
        );
    }

    #[tokio::test]
    async fn a_card_changes_settings_leaves_out_what_was_unticked_and_undoes() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_test_backend(dir.path()).await;
        let mut change = plan(
            &backend,
            vec![
                edit("reply_tone", None, Some("friendly")),
                edit("vocabulary_term", Some("Gemma"), Some("Jamma, JAMA")),
                edit("saved_prompt", Some("Recap"), Some("Sum up the week")),
                edit("memory", None, Some("off")),
            ],
        )
        .await;
        assert_eq!(
            (change.changes[0].before.as_deref(), change.changes[0].after.as_deref()),
            (Some("Default"), Some("Friendly"))
        );
        change.changes[3].left_out = true;
        let done = backend.apply_settings(change, BTreeMap::new()).await.unwrap();
        assert_eq!(done.problem, None);
        let now = backend.get_personalization().await.unwrap();
        assert_eq!(json!(now.tone), "friendly");
        assert_eq!(now.vocabulary[0].sounds_like, ["Jamma", "JAMA"]);
        assert_eq!(now.saved_prompts[0].prompt, "Sum up the week");
        assert!(now.memory_enabled);

        backend.undo_settings_change(&done).await.unwrap();
        let now = backend.get_personalization().await.unwrap();
        assert_eq!(json!(now.tone), "default");
        assert!(now.vocabulary.is_empty() && now.saved_prompts.is_empty());
    }

    #[tokio::test]
    async fn what_a_chat_may_not_change_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_test_backend(dir.path()).await;
        for refused in [
            edit("api_key", None, Some("sk")),
            edit("reply_tone", None, Some("rude")),
            edit("chat_model", None, Some("nobody::nothing")),
            edit("integration_calendar", None, Some("on")),
            edit("keep_recordings", None, Some("30")),
            edit("mcp_allow_all_tools", None, Some("on")),
            edit("mcp_server", Some("x"), Some("{\"args\":[]}")),
            edit("vocabulary_term", Some("Nobody"), None),
        ] {
            let planned = backend.plan_setting(refused.clone(), None).await.unwrap();
            assert!(planned.is_err(), "{refused:?}");
        }
    }

    /// The server is saved with the keys held back from the message and typed on the card; neither the card nor what the
    /// model reads has them.
    #[tokio::test]
    async fn a_server_takes_its_keys_without_the_model_seeing_them() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_test_backend(dir.path()).await;
        let pasted = r#"{"mcpServers":{"demo":{"command":"/nonexistent/demo","args":["--fast"],"env":{"DEMO_API_KEY":"held-1","OTHER_TOKEN":"","REGION":"eu"}}}}"#;
        let (shown, held) = hold_back_keys(pasted);
        backend.inner.pasted_keys.hold("chat", held);
        let change = plan(&backend, vec![edit("mcp_server", Some("demo"), Some(&shown))]).await;
        let server = &change.changes[0];
        assert_eq!(server.runs.as_deref(), Some("/nonexistent/demo --fast\nREGION=eu"));
        let needs: Vec<(&str, bool)> = server.needs.iter().map(|key| (key.name.as_str(), key.held)).collect();
        assert_eq!(needs, [("DEMO_API_KEY", true), ("OTHER_TOKEN", false)]);
        assert!(!serde_json::to_string(&change).unwrap().contains("held-1"));

        assert!(backend.apply_settings(change.clone(), BTreeMap::new()).await.is_err());
        let typed = BTreeMap::from([("OTHER_TOKEN".to_owned(), "typed-2".to_owned())]);
        let done = backend.apply_settings(change, typed).await.unwrap();
        // Saved keys stay with what they were given to: another program or package asks for them again.
        let moved = r#"{"command":"/nonexistent/other","args":["--fast"],"env":{"OTHER_TOKEN":""}}"#;
        let planned = plan(&backend, vec![edit("mcp_server", Some("demo"), Some(moved))]).await;
        assert!(!planned.changes[0].needs[0].held);
        // The program doesn't exist: it is saved off, and the card says why.
        assert!(done.problem.is_some());
        let servers = backend.get_mcp_settings().await.unwrap().servers;
        let row = servers
            .into_iter()
            .map(|s| s.row)
            .find(|row| row.name == "demo")
            .unwrap();
        assert!(!row.trusted && !row.active);
        let env = BTreeMap::from_iter(row.entry.env);
        assert_eq!(
            (env["DEMO_API_KEY"].as_str(), env["OTHER_TOKEN"].as_str()),
            ("held-1", "typed-2")
        );
        let listed = SettingsCatalog(backend.clone())
            .read_section("mcp_servers")
            .await
            .unwrap();
        assert!(listed.contains("demo") && !listed.contains("held-1"), "{listed}");
        backend.undo_settings_change(&done).await.unwrap();
        let left = backend.get_mcp_settings().await.unwrap().servers;
        assert!(left.iter().all(|server| server.row.name != "demo"));
    }
}
