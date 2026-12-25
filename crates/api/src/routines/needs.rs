//! What a routine needs to run: its skill, its tools, its connected apps — and what the form offers.

use std::collections::{BTreeMap, BTreeSet};

use roci_ai::tools::apple_calendar::APPLE_CALENDAR_TOOL;
use roci_ai::tools::apple_notes::APPLE_NOTES_TOOL;
use roci_ai::tools::image::IMAGE_TOOL;
use roci_ai::tools::memory::MEMORY_TOOL;
use roci_ai::tools::routine::RoutineToolChoice;
use roci_core::models::registry::images::has_image_model;
use roci_core::routines::Routine;
use roci_core::routines::triggers::LEAD_MINUTE_OPTIONS;

use crate::chat::is_memory_on;
use crate::chat_tools::{ASKING_TOOLS, ROUTINE_TOOLS};
use crate::{ApiResult, Backend, McpServerStatus, McpServerTools};

/// Something a routine needs that isn't there; the app words it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Missing {
    /// Its skill is turned off.
    Skill { name: String },
    /// A connected app that is off, failed or was removed.
    App { name: String },
    /// A tool its app no longer has, or one of this Mac's own that is off here.
    Tool { app: Option<String>, name: String },
    /// What it was saved with can't be read: it needs editing.
    Unreadable,
}

impl Missing {
    /// It in words, for a run's failure and for the model.
    pub(crate) fn describe(&self) -> String {
        match self {
            Self::Skill { name } => format!("The skill \"{name}\" is turned off."),
            Self::App { name } => format!("{name} isn't connected."),
            Self::Tool { app: Some(app), name } => format!("{app} no longer has \"{name}\"."),
            Self::Tool { app: None, name } => format!("{name} isn't available."),
            Self::Unreadable => "Its settings can't be read. Edit it to fix it.".into(),
        }
    }
}

/// One of the app's own tools a routine can use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutineBuiltIn {
    pub key: String,
    pub available: bool,
    /// Its changes always wait for the user.
    pub always_asks: bool,
}

/// The tools a routine can use now, for its form and its checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutineTools {
    pub built_in: Vec<RoutineBuiltIn>,
    /// The connected apps that are on; their tools' switches say nothing here.
    pub servers: Vec<McpServerTools>,
    /// How long before a meeting one can start, in minutes.
    pub lead_minutes: Vec<u32>,
}

/// Whether an app is on its way: its tools can't be judged yet.
fn is_connecting(status: McpServerStatus) -> bool {
    matches!(status, McpServerStatus::Connecting | McpServerStatus::Offline)
}

impl RoutineTools {
    /// What `routine` needs and doesn't have; an app still connecting counts as there.
    pub(crate) fn list_missing(&self, routine: &Routine) -> Vec<Missing> {
        let (Some(_), Some(grants)) = (&routine.trigger, &routine.tools) else {
            return vec![Missing::Unreadable];
        };
        let mut missing = Vec::new();
        if let Some(skill) = routine.skill.as_ref().filter(|skill| !skill.enabled) {
            missing.push(Missing::Skill {
                name: skill.name.clone(),
            });
        }
        missing.extend(self.list_missing_tools(grants.keys().map(String::as_str)));
        missing
    }

    pub(crate) fn list_missing_tools<'a>(&self, keys: impl Iterator<Item = &'a str>) -> Vec<Missing> {
        let mut missing: Vec<Missing> = Vec::new();
        for found in keys.filter_map(|key| self.find_missing_tool(key)) {
            if !missing.contains(&found) {
                missing.push(found);
            }
        }
        missing
    }

    /// Every tool as `roci_routine` names it.
    pub(crate) fn list_choices(&self) -> Vec<RoutineToolChoice> {
        let built_in = self.built_in.iter().map(|tool| RoutineToolChoice {
            key: tool.key.clone(),
            available: tool.available,
        });
        let apps = self.servers.iter().flat_map(|server| &server.tools);
        let connected = apps.map(|tool| RoutineToolChoice {
            key: tool.key.clone(),
            available: true,
        });
        built_in.chain(connected).collect()
    }

    fn find_missing_tool(&self, key: &str) -> Option<Missing> {
        if let Some(tool) = self.built_in.iter().find(|tool| tool.key == key) {
            return (!tool.available).then(|| Missing::Tool {
                app: None,
                name: key.to_owned(),
            });
        }
        let Some(server) = self.find_server(key) else {
            // Its app was removed: the key's start is the app's name.
            return Some(match key.split_once('/') {
                Some((app, _)) => Missing::App { name: app.to_owned() },
                None => Missing::Tool {
                    app: None,
                    name: key.to_owned(),
                },
            });
        };
        match server.status {
            McpServerStatus::Connected if server.tools.iter().any(|tool| tool.key == key) => None,
            McpServerStatus::Connected => Some(Missing::Tool {
                app: Some(server.name.clone()),
                name: key[server.name.len() + 1..].to_owned(),
            }),
            status if is_connecting(status) => None,
            _ => Some(Missing::App {
                name: server.name.clone(),
            }),
        }
    }

    /// The connected app whose tool `key` names.
    fn find_server(&self, key: &str) -> Option<&McpServerTools> {
        self.servers
            .iter()
            .find(|server| key.strip_prefix(&server.name).is_some_and(|rest| rest.starts_with('/')))
    }

    /// Whether an app `routine` uses is still on its way.
    pub(crate) fn is_waiting_for(&self, routine: &Routine) -> bool {
        routine
            .tools
            .iter()
            .flat_map(BTreeMap::keys)
            .any(|key| self.find_server(key).is_some_and(|server| is_connecting(server.status)))
    }
}

impl Backend {
    /// The tools a routine can use now.
    pub async fn list_routine_tools(&self) -> ApiResult<RoutineTools> {
        let (settings, _) = self.read_settings_and_providers().await?;
        let is_available = |tool: &str| match tool {
            APPLE_NOTES_TOOL => self.inner.notes.is_some(),
            APPLE_CALENDAR_TOOL => self.inner.calendar.is_some(),
            IMAGE_TOOL => has_image_model(&settings),
            MEMORY_TOOL => is_memory_on(&settings),
            // Whether it can search the web is its model's to say, when it runs.
            _ => true,
        };
        Ok(RoutineTools {
            built_in: ROUTINE_TOOLS
                .iter()
                .map(|tool| RoutineBuiltIn {
                    key: (*tool).to_owned(),
                    available: is_available(tool),
                    always_asks: ASKING_TOOLS.contains(tool),
                })
                .collect(),
            servers: self
                .list_server_tools(&BTreeSet::new())
                .await?
                .into_iter()
                .filter(|server| server.status != McpServerStatus::Off)
                .collect(),
            lead_minutes: LEAD_MINUTE_OPTIONS.to_vec(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::McpToolSwitch;

    // T1: a routine runs without a tool it needs, or an app that is still connecting stops it at launch.
    #[test]
    fn a_missing_tool_is_named() {
        let server = |name: &str, status| McpServerTools {
            name: name.into(),
            status,
            icon: None,
            icon_dark: None,
            tools: vec![McpToolSwitch {
                key: format!("{name}/list"),
                name: "list".into(),
                description: None,
                writes: false,
                on: true,
                tokens: 0,
            }],
        };
        let built_in = |key: &str, available| RoutineBuiltIn {
            key: key.into(),
            available,
            always_asks: true,
        };
        let tools = RoutineTools {
            built_in: vec![built_in("roci_todo", true), built_in("apple_notes", false)],
            servers: vec![
                server("Linear", McpServerStatus::Connected),
                server("Slow", McpServerStatus::Connecting),
                server("Down", McpServerStatus::NotConnected),
            ],
            lead_minutes: Vec::new(),
        };
        let missing = |key: &str| tools.list_missing_tools([key].into_iter());
        for key in ["roci_todo", "Linear/list", "Slow/list"] {
            assert!(missing(key).is_empty(), "{key}");
        }
        let app = |name: &str| vec![Missing::App { name: name.into() }];
        assert_eq!(missing("Down/list"), app("Down"));
        assert_eq!(missing("Gone/list"), app("Gone"));
        let gone = |app: Option<&str>, name: &str| {
            vec![Missing::Tool {
                app: app.map(str::to_owned),
                name: name.into(),
            }]
        };
        assert_eq!(missing("Linear/renamed"), gone(Some("Linear"), "renamed"));
        assert_eq!(missing("apple_notes"), gone(None, "apple_notes"));
    }
}
