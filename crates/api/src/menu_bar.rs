//! The menu bar's menu, ported from the old tray (`menu.rs`): typed rows in sections, worded by the app.

use roci_ai::mcp::server::{HostLevel, HostStatus};
use roci_core::activity::ActivityItem;
use roci_core::models::registry::keys::ModelRef;
use roci_core::recording::RecorderState;
use roci_core::sessions::items::{ItemFilter, ItemKind};
use roci_core::transcription::catalog::{APPLE_SPEECH_PROVIDER, SpeechModelOption};
use roci_core::transcription::dictations::list_dictations;

use crate::Backend;
use crate::error::ApiResult;
use crate::meeting_reminders::NextMeeting;

/// Longest meeting title a row shows before it ends in an ellipsis.
const TITLE_MAX_CHARS: usize = 40;
/// Recent meetings, and recent dictations, the menu lists.
const RECENT_ITEMS: u32 = 5;

/// One menu item: what it is and the data it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuItem {
    RecordMeeting,
    PauseRecording,
    ResumeRecording,
    StopRecording {
        paused: bool,
    },
    StartDictation,
    StopDictation,
    /// The next meeting, opening Join & Record and Record.
    NextMeeting {
        title: String,
        minutes: u32,
    },
    JoinAndRecord {
        occurrence: String,
    },
    RecordNextMeeting {
        occurrence: String,
    },
    /// A live task; picking it opens the app.
    Activity {
        item: ActivityItem,
    },
    /// The MCP server with its status dot, opening its connected agents.
    McpServer {
        level: HostLevel,
    },
    Agent {
        name: String,
        title: String,
    },
    ManageAgents,
    /// Speech Model, titled with the selected one, opening the downloaded choices.
    SpeechModel {
        selected: Option<String>,
    },
    SpeechChoice {
        model: ModelRef,
        name: String,
        selected: bool,
    },
    NoSpeechModels,
    ManageModels,
    NewChat,
    Search,
    RecentMeetings,
    /// A recent meeting; picking it copies its full transcript.
    RecentMeeting {
        id: String,
        title: String,
    },
    RecentDictations,
    /// A recent dictation, shown by its opening words; picking it copies `text`.
    RecentDictation {
        id: String,
        title: String,
        text: String,
    },
    Open,
    Settings,
    /// Check for Updates (the app's updater words it, and names a waiting update).
    Updates,
    Quit,
}

/// A row, with the items its submenu opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuRow {
    pub item: MenuItem,
    pub children: Vec<MenuItem>,
}

impl MenuRow {
    fn item(item: MenuItem) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }
}

/// The menu, top to bottom: sections of rows, divided where they meet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuModel {
    pub sections: Vec<Vec<MenuRow>>,
}

/// Everything the menu is built from.
#[derive(Debug, Default)]
struct MenuSnapshot {
    /// Recording, and whether paused.
    recording: Option<bool>,
    dictating: bool,
    next_meeting: Option<NextMeeting>,
    activity: Vec<ActivityItem>,
    mcp: Option<HostStatus>,
    speech_models: Vec<(ModelRef, String)>,
    selected_speech_model: Option<ModelRef>,
    recent_meetings: Vec<(String, String)>,
    /// Each dictation's id and text.
    recent_dictations: Vec<(String, String)>,
}

impl Backend {
    /// The menu as it is now; the app reads it each time the menu opens.
    pub async fn get_menu_model(&self) -> ApiResult<MenuModel> {
        let recording = match self.get_recorder_state().await? {
            RecorderState::Recording { paused, .. } => Some(paused),
            RecorderState::Idle => None,
        };
        // Downloaded models (on this Mac, Hex's) and added cloud models, once ready; Apple Speech isn't downloaded.
        let ready = |option: &SpeechModelOption| option.ready && option.provider != APPLE_SPEECH_PROVIDER;
        let speech_models = self
            .list_speech_models()
            .await?
            .into_iter()
            .filter(ready)
            .map(|option| (ModelRef::new(option.provider, option.model), option.label))
            .collect();
        let recent = self
            .list_items(
                None,
                RECENT_ITEMS,
                ItemFilter {
                    kind: Some(ItemKind::Meeting),
                    ..ItemFilter::default()
                },
            )
            .await?;
        let dictations = self
            .store()
            .read_blocking(|conn| list_dictations(conn, None, RECENT_ITEMS))
            .await?;
        let snapshot = MenuSnapshot {
            recording,
            dictating: self.inner.dictation.get_current_dictation_id().is_some(),
            next_meeting: self
                .inner
                .meeting_reminders
                .as_ref()
                .and_then(|reminders| reminders.next_meeting()),
            activity: self.list_live_activity(),
            mcp: Some(self.inner.mcp.host.get_status()),
            speech_models,
            selected_speech_model: self.get_default_models().await?.transcription,
            recent_meetings: recent
                .into_iter()
                .filter_map(|item| item.meeting)
                .map(|meeting| (meeting.id.0, meeting.title))
                .collect(),
            recent_dictations: dictations
                .items
                .into_iter()
                .map(|row| (row.id.0, row.text.trim().to_string()))
                .collect(),
        };
        Ok(MenuModel {
            sections: build_sections(&snapshot),
        })
    }

    /// The menu's Record or Join & Record for the next meeting: the same path as its reminder's buttons.
    pub fn record_next_meeting(&self, occurrence: String, join: bool) {
        if let Some(reminders) = &self.inner.meeting_reminders {
            reminders.record(&occurrence, join);
        }
    }
}

fn truncated(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    format!("{}…", text.chars().take(max_chars - 1).collect::<String>().trim_end())
}

/// The next meeting (when not recording) and Record, or Stop and Pause/Resume while recording; then dictation.
fn recorder_section(s: &MenuSnapshot) -> Vec<MenuRow> {
    let mut rows = Vec::new();
    match s.recording {
        Some(paused) => {
            rows.push(MenuRow::item(MenuItem::StopRecording { paused }));
            rows.push(MenuRow::item(if paused {
                MenuItem::ResumeRecording
            } else {
                MenuItem::PauseRecording
            }));
        }
        None => {
            if let Some(meeting) = &s.next_meeting {
                let mut choices = Vec::new();
                if meeting.joinable {
                    choices.push(MenuItem::JoinAndRecord {
                        occurrence: meeting.occurrence.clone(),
                    });
                }
                choices.push(MenuItem::RecordNextMeeting {
                    occurrence: meeting.occurrence.clone(),
                });
                rows.push(MenuRow {
                    item: MenuItem::NextMeeting {
                        title: truncated(&meeting.title, TITLE_MAX_CHARS),
                        minutes: meeting.minutes,
                    },
                    children: choices,
                });
            }
            rows.push(MenuRow::item(MenuItem::RecordMeeting));
        }
    }
    rows.push(MenuRow::item(if s.dictating {
        MenuItem::StopDictation
    } else {
        MenuItem::StartDictation
    }));
    rows
}

/// One row per live task.
fn activity_section(activity: &[ActivityItem]) -> Vec<MenuRow> {
    activity
        .iter()
        .map(|item| MenuRow::item(MenuItem::Activity { item: item.clone() }))
        .collect()
}

/// The MCP server with its status dot (its connected agents open from it), then the Speech Model choices.
fn status_section(s: &MenuSnapshot) -> Vec<MenuRow> {
    let mut rows = Vec::new();
    if let Some(mcp) = &s.mcp {
        let mut agents: Vec<MenuItem> = mcp
            .agents
            .iter()
            .map(|agent| MenuItem::Agent {
                name: agent.name.clone(),
                title: agent.title.clone(),
            })
            .collect();
        if !agents.is_empty() {
            agents.push(MenuItem::ManageAgents);
        }
        rows.push(MenuRow {
            item: MenuItem::McpServer { level: mcp.level() },
            children: agents,
        });
    }
    rows.push(speech_models_row(&s.speech_models, s.selected_speech_model.as_ref()));
    rows
}

/// The Speech Model row, titled with the selected model: downloaded models to pick from, then Manage Models…
fn speech_models_row(models: &[(ModelRef, String)], selected: Option<&ModelRef>) -> MenuRow {
    let mut choices: Vec<MenuItem> = models
        .iter()
        .map(|(model, name)| MenuItem::SpeechChoice {
            model: model.clone(),
            name: name.clone(),
            selected: Some(model) == selected,
        })
        .collect();
    if choices.is_empty() {
        choices.push(MenuItem::NoSpeechModels);
    }
    choices.push(MenuItem::ManageModels);
    let selected = models
        .iter()
        .find(|(model, _)| Some(model) == selected)
        .map(|(_, name)| name.clone());
    MenuRow {
        item: MenuItem::SpeechModel { selected },
        children: choices,
    }
}

/// New Chat, Search, and the recent meetings and dictations.
fn quick_section(meetings: &[(String, String)], dictations: &[(String, String)]) -> Vec<MenuRow> {
    let mut rows = vec![MenuRow::item(MenuItem::NewChat), MenuRow::item(MenuItem::Search)];
    if !meetings.is_empty() {
        let children = meetings
            .iter()
            .map(|(id, title)| MenuItem::RecentMeeting {
                id: id.clone(),
                title: truncated(title, TITLE_MAX_CHARS),
            })
            .collect();
        rows.push(MenuRow {
            item: MenuItem::RecentMeetings,
            children,
        });
    }
    if !dictations.is_empty() {
        let children = dictations
            .iter()
            .map(|(id, text)| MenuItem::RecentDictation {
                id: id.clone(),
                title: truncated(&opening_words(text), TITLE_MAX_CHARS),
                text: text.clone(),
            })
            .collect();
        rows.push(MenuRow {
            item: MenuItem::RecentDictations,
            children,
        });
    }
    rows
}

/// A dictation's opening words on one line: its whitespace, line breaks included, as single spaces.
fn opening_words(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Open, Settings, the update row, then Quit.
fn app_section() -> Vec<MenuRow> {
    [MenuItem::Open, MenuItem::Settings, MenuItem::Updates, MenuItem::Quit]
        .into_iter()
        .map(MenuRow::item)
        .collect()
}

/// The menu's sections, top to bottom; empty ones are left out.
fn build_sections(s: &MenuSnapshot) -> Vec<Vec<MenuRow>> {
    [
        recorder_section(s),
        activity_section(&s.activity),
        status_section(s),
        quick_section(&s.recent_meetings, &s.recent_dictations),
        app_section(),
    ]
    .into_iter()
    .filter(|section| !section.is_empty())
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(section: &[MenuRow]) -> Vec<&MenuItem> {
        section.iter().map(|row| &row.item).collect()
    }

    fn meeting() -> NextMeeting {
        NextMeeting {
            occurrence: "o".into(),
            title: "Weekly".into(),
            minutes: 12,
            joinable: true,
        }
    }

    #[test]
    fn shows_the_next_meeting_before_record_and_hides_it_while_recording() {
        let idle = MenuSnapshot {
            next_meeting: Some(meeting()),
            ..MenuSnapshot::default()
        };
        let rows = recorder_section(&idle);
        assert_eq!(
            items(&rows),
            [
                &MenuItem::NextMeeting {
                    title: "Weekly".into(),
                    minutes: 12
                },
                &MenuItem::RecordMeeting,
                &MenuItem::StartDictation
            ]
        );
        assert_eq!(
            rows[0].children,
            [
                MenuItem::JoinAndRecord { occurrence: "o".into() },
                MenuItem::RecordNextMeeting { occurrence: "o".into() }
            ]
        );
        let recording = MenuSnapshot {
            recording: Some(true),
            dictating: true,
            next_meeting: Some(meeting()),
            ..MenuSnapshot::default()
        };
        assert_eq!(
            items(&recorder_section(&recording)),
            [
                &MenuItem::StopRecording { paused: true },
                &MenuItem::ResumeRecording,
                &MenuItem::StopDictation
            ]
        );
    }

    #[test]
    fn a_meeting_without_a_link_only_records() {
        let idle = MenuSnapshot {
            next_meeting: Some(NextMeeting {
                joinable: false,
                ..meeting()
            }),
            ..MenuSnapshot::default()
        };
        assert_eq!(
            recorder_section(&idle)[0].children,
            [MenuItem::RecordNextMeeting { occurrence: "o".into() }]
        );
    }

    #[test]
    fn the_selected_speech_model_titles_its_row_and_is_checked() {
        let a = ModelRef::new("local", "parakeet");
        let b = ModelRef::new("local", "whisper");
        let models = vec![(a.clone(), "Parakeet".to_string()), (b.clone(), "Whisper".to_string())];
        let row = speech_models_row(&models, Some(&a));
        assert_eq!(
            row.item,
            MenuItem::SpeechModel {
                selected: Some("Parakeet".into())
            }
        );
        assert_eq!(
            row.children[0],
            MenuItem::SpeechChoice {
                model: a,
                name: "Parakeet".into(),
                selected: true
            }
        );
        assert_eq!(
            row.children[1],
            MenuItem::SpeechChoice {
                model: b,
                name: "Whisper".into(),
                selected: false
            }
        );
        assert_eq!(row.children[2], MenuItem::ManageModels);
        let none = speech_models_row(&[], None);
        assert_eq!(none.children, [MenuItem::NoSpeechModels, MenuItem::ManageModels]);
    }

    #[test]
    fn leaves_out_empty_sections_and_shortens_long_titles() {
        // recorder, status, quick, app: no jobs.
        assert_eq!(build_sections(&MenuSnapshot::default()).len(), 4);
        assert_eq!(truncated("abcdef", 4), "abc…");
        let recent = vec![("m".to_string(), "x".repeat(50))];
        let dictations = vec![("d".to_string(), "Ship it\non Friday".to_string())];
        let rows = quick_section(&recent, &dictations);
        let MenuItem::RecentMeeting { title, .. } = &rows[2].children[0] else {
            panic!("not a meeting")
        };
        assert_eq!(title.chars().count(), TITLE_MAX_CHARS);
        // A dictation reads on one line and copies as it was said.
        assert_eq!(
            rows[3].children[0],
            MenuItem::RecentDictation {
                id: "d".into(),
                title: "Ship it on Friday".into(),
                text: "Ship it\non Friday".into()
            }
        );
    }
}
