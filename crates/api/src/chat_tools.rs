//! The Tools menu: which tools a chat's replies get, as the user switched them, and what each needs to run.

use std::collections::BTreeSet;

use roci_ai::agent::r#loop::estimate_sent_tool_tokens;
use roci_ai::mcp::{McpToolInfo, estimate_mcp_tool_tokens, make_mcp_tool_key};
use roci_ai::prompts::attached::{Reference, ReferenceKind};
use roci_ai::providers::get_web_search_tools;
use roci_ai::tools::apple_calendar::APPLE_CALENDAR_TOOL;
use roci_ai::tools::apple_notes::APPLE_NOTES_TOOL;
use roci_ai::tools::artifact::{ARTIFACT_TOOL, ArtifactTool};
use roci_ai::tools::audio::AUDIO_TOOL;
use roci_ai::tools::chart::{CHART_TOOL, ChartTool};
use roci_ai::tools::image::IMAGE_TOOL;
use roci_ai::tools::knowledge::{KNOWLEDGE_TOOL, KnowledgeTool};
use roci_ai::tools::memory::{MEMORY_TOOL, MemoryTool};
use roci_ai::tools::settings::SETTINGS_TOOL;
use roci_ai::tools::skill::SkillTool;
use roci_ai::tools::todo::{TODO_TOOL, TodoTool};
use roci_ai::tools::{AgentTool, estimate_tool_tokens};
use roci_core::models::registry::images::read_image_choice;
use roci_core::models::registry::profile::ModelProfile;
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::models::registry::sources::get_provider_title;
use roci_core::models::registry::{ModelProvider, SettingValues};
use roci_core::routines::ToolGrants;
use roci_core::settings::default_models::{ChatTool, read_default_models};

use crate::chat::is_memory_on;
use crate::reply_feed::ReplyFeed;
use crate::{ApiResult, Backend, McpServerStatus};

/// The Tools menu's switches (every tool on until turned off).
pub(crate) struct ToolChoices {
    pub(crate) meetings: bool,
    pub(crate) todos: bool,
    pub(crate) settings: bool,
    pub(crate) skills: bool,
    pub(crate) image: bool,
    pub(crate) audio: bool,
    pub(crate) views: bool,
    pub(crate) artifacts: bool,
    pub(crate) web_search: bool,
    pub(crate) apple_notes: bool,
    pub(crate) apple_calendar: bool,
    /// Whether a reply may get roci_memory; Personalization's Memory must be on too.
    pub(crate) memory: bool,
    /// MCP tools switched off, by `make_mcp_tool_key`.
    pub(crate) disabled_mcp_tools: BTreeSet<String>,
}

impl ToolChoices {
    pub(crate) const fn is_on(&self, tool: ChatTool) -> bool {
        match tool {
            ChatTool::MeetingTools => self.meetings,
            ChatTool::Todos => self.todos,
            ChatTool::ImageGeneration => self.image,
            ChatTool::AudioGeneration => self.audio,
            ChatTool::ResultViews => self.views,
            ChatTool::Artifacts => self.artifacts,
            ChatTool::WebSearch => self.web_search,
            ChatTool::AppleNotes => self.apple_notes,
            ChatTool::AppleCalendar => self.apple_calendar,
            ChatTool::Settings => self.settings,
            ChatTool::Skills => self.skills,
        }
    }

    /// Memory is never turned on here: Personalization decides it.
    fn turn_on(&mut self, tool: &str) {
        let switch = match tool {
            KNOWLEDGE_TOOL => &mut self.meetings,
            TODO_TOOL => &mut self.todos,
            SETTINGS_TOOL => &mut self.settings,
            IMAGE_TOOL => &mut self.image,
            AUDIO_TOOL => &mut self.audio,
            CHART_TOOL => &mut self.views,
            ARTIFACT_TOOL => &mut self.artifacts,
            WEB_SEARCH_TOOL => &mut self.web_search,
            APPLE_NOTES_TOOL => &mut self.apple_notes,
            APPLE_CALENDAR_TOOL => &mut self.apple_calendar,
            _ => return,
        };
        *switch = true;
    }
}

pub(crate) fn read_tool_choices(settings: &SettingValues) -> ToolChoices {
    let saved = read_default_models(settings).chat_tools;
    ToolChoices {
        meetings: saved.meeting_tools,
        todos: saved.todos,
        settings: saved.settings,
        skills: saved.skills,
        image: saved.image_generation,
        audio: saved.audio_generation,
        views: saved.result_views,
        artifacts: saved.artifacts,
        web_search: saved.web_search,
        apple_notes: saved.apple_notes,
        apple_calendar: saved.apple_calendar,
        // Its switch is Personalization's Memory.
        memory: true,
        disabled_mcp_tools: saved.disabled_mcp_tools.into_iter().collect(),
    }
}

/// The provider's own web search, as a routine names it: it is no tool of the app's.
pub(crate) const WEB_SEARCH_TOOL: &str = "web_search";

/// One of the app's own tools by the name the user knows it by.
pub(crate) struct NamedTool {
    pub(crate) key: &'static str,
    pub(crate) title: &'static str,
    /// Its switch, and the setting chat changes it by; none for one only the user may switch.
    pub(crate) switch: Option<(&'static str, ChatTool)>,
}

const fn name_tool(key: &'static str, title: &'static str, setting: &'static str, tool: ChatTool) -> NamedTool {
    NamedTool {
        key,
        title,
        switch: Some((setting, tool)),
    }
}

const fn name_user_switched_tool(key: &'static str, title: &'static str) -> NamedTool {
    NamedTool {
        key,
        title,
        switch: None,
    }
}

/// The app's own tools a message can name. Skills are named one by one, and routines are never named.
pub(crate) const BUILT_IN_TOOLS: [NamedTool; 11] = [
    name_tool(WEB_SEARCH_TOOL, "Web Search", "tool_web_search", ChatTool::WebSearch),
    name_tool(
        KNOWLEDGE_TOOL,
        "Meetings & Chats",
        "tool_meetings",
        ChatTool::MeetingTools,
    ),
    name_tool(TODO_TOOL, "To-dos", "tool_todos", ChatTool::Todos),
    name_tool(
        APPLE_CALENDAR_TOOL,
        "Calendar",
        "tool_apple_calendar",
        ChatTool::AppleCalendar,
    ),
    name_tool(APPLE_NOTES_TOOL, "Notes", "tool_apple_notes", ChatTool::AppleNotes),
    name_tool(IMAGE_TOOL, "Images", "tool_images", ChatTool::ImageGeneration),
    name_tool(AUDIO_TOOL, "Audio", "tool_audio", ChatTool::AudioGeneration),
    name_tool(CHART_TOOL, "Charts & Tables", "tool_charts", ChatTool::ResultViews),
    name_tool(ARTIFACT_TOOL, "Artifacts", "tool_artifacts", ChatTool::Artifacts),
    name_user_switched_tool(MEMORY_TOOL, "Memory"),
    name_user_switched_tool(SETTINGS_TOOL, "Settings"),
];

/// The built-in tools a routine may use, in the order its form lists them: never the app's settings, skills or routines.
pub(crate) const ROUTINE_TOOLS: [&str; 10] = [
    KNOWLEDGE_TOOL,
    TODO_TOOL,
    MEMORY_TOOL,
    APPLE_CALENDAR_TOOL,
    APPLE_NOTES_TOOL,
    WEB_SEARCH_TOOL,
    ARTIFACT_TOOL,
    CHART_TOOL,
    IMAGE_TOOL,
    AUDIO_TOOL,
];

/// Those whose changes always wait for the user, however a routine was granted them.
pub(crate) const ASKING_TOOLS: [&str; 4] = [TODO_TOOL, MEMORY_TOOL, APPLE_CALENDAR_TOOL, APPLE_NOTES_TOOL];

/// What a reply's tools are picked by, besides the Tools menu.
#[derive(Clone, Copy, Default)]
pub(crate) struct ToolPick<'a> {
    /// The tools a routine's run was granted: it gets these alone.
    pub(crate) granted: Option<&'a ToolGrants>,
    /// The tools and apps the question names: it gets these too.
    pub(crate) named: &'a [Reference],
    /// The reply is heard: it gets none that make something to look at or play.
    pub(crate) is_spoken: bool,
}

/// A reply's tools: the Tools menu's and those its question names, or for a routine's run the tools it was granted.
pub(crate) fn choose_tools(settings: &SettingValues, pick: ToolPick) -> ToolChoices {
    let Some(grants) = pick.granted else {
        let mut choices = read_tool_choices(settings);
        for tool in pick.named.iter().filter(|named| named.kind == ReferenceKind::Tool) {
            choices.turn_on(&tool.id);
        }
        if pick.is_spoken {
            choices.image = false;
            choices.audio = false;
            choices.views = false;
            choices.artifacts = false;
        }
        return choices;
    };
    let has = |tool: &str| grants.contains_key(tool);
    ToolChoices {
        meetings: has(KNOWLEDGE_TOOL),
        todos: has(TODO_TOOL),
        settings: false,
        skills: false,
        image: has(IMAGE_TOOL),
        audio: has(AUDIO_TOOL),
        views: has(CHART_TOOL),
        artifacts: has(ARTIFACT_TOOL),
        web_search: has(WEB_SEARCH_TOOL),
        apple_notes: has(APPLE_NOTES_TOOL),
        apple_calendar: has(APPLE_CALENDAR_TOOL),
        memory: has(MEMORY_TOOL),
        disabled_mcp_tools: BTreeSet::new(),
    }
}

/// A built-in tool, as the menu shows it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BuiltInTool {
    pub on: bool,
    /// The chat's model can use it now.
    pub available: bool,
    /// What runs it: the web search's provider, the image model.
    pub source: Option<String>,
    /// What it adds to each message it is sent with.
    pub tokens: u64,
}

/// One MCP tool's switch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpToolSwitch {
    /// The key it is switched by (`DefaultModelsChange::SetMcpTools`).
    pub key: String,
    pub name: String,
    pub description: Option<String>,
    /// The server marked it as writing or deleting.
    pub writes: bool,
    pub on: bool,
    pub tokens: u64,
}

/// An MCP server and its tools.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerTools {
    pub name: String,
    pub status: McpServerStatus,
    pub icon: Option<String>,
    pub icon_dark: Option<String>,
    pub tools: Vec<McpToolSwitch>,
}

impl McpServerTools {
    /// Every one of its tools is switched off.
    pub(crate) fn is_off(&self) -> bool {
        !self.tools.is_empty() && self.tools.iter().all(|tool| !tool.on)
    }
}

/// The Tools menu for a chat's next reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatToolsMenu {
    /// The model the reply runs on; none when no model is set up.
    pub model: Option<String>,
    /// The model can call tools at all.
    pub takes_tools: bool,
    pub web_search: BuiltInTool,
    pub image_generation: BuiltInTool,
    pub audio_generation: BuiltInTool,
    pub result_views: BuiltInTool,
    pub artifacts: BuiltInTool,
    pub meetings: BuiltInTool,
    pub todos: BuiltInTool,
    /// Its switch is Personalization's Memory.
    pub memory: BuiltInTool,
    pub settings: BuiltInTool,
    pub skills: BuiltInTool,
    pub apple_notes: BuiltInTool,
    pub apple_calendar: BuiltInTool,
    pub servers: Vec<McpServerTools>,
    /// MCP tools ask before they run (Settings › MCP's "Run tools without asking" off).
    pub ask_before_running: bool,
    /// The tools the reply will be sent, and what they add to each message.
    pub tools_on: u32,
    pub tokens_each_message: u64,
}

impl ChatToolsMenu {
    /// The built-in tool called `key`.
    pub(crate) fn find_tool(&self, key: &str) -> Option<&BuiltInTool> {
        Some(match key {
            KNOWLEDGE_TOOL => &self.meetings,
            TODO_TOOL => &self.todos,
            MEMORY_TOOL => &self.memory,
            SETTINGS_TOOL => &self.settings,
            IMAGE_TOOL => &self.image_generation,
            AUDIO_TOOL => &self.audio_generation,
            CHART_TOOL => &self.result_views,
            ARTIFACT_TOOL => &self.artifacts,
            WEB_SEARCH_TOOL => &self.web_search,
            APPLE_NOTES_TOOL => &self.apple_notes,
            APPLE_CALENDAR_TOOL => &self.apple_calendar,
            _ => return None,
        })
    }
}

/// What a chat's next reply runs with: settings, providers, and its model with what it can do (none when unset).
pub(crate) struct NextReply {
    pub(crate) settings: SettingValues,
    pub(crate) providers: Vec<ModelProvider>,
    pub(crate) model: Option<(ResolvedModel, ModelProfile)>,
}

impl NextReply {
    pub(crate) fn takes_tools(&self) -> bool {
        self.model.as_ref().is_some_and(|(_, profile)| profile.tools)
    }
}

impl Backend {
    /// What chat `chat_id`'s next reply runs with (a new chat's when none).
    pub(crate) async fn read_next_reply(&self, chat_id: Option<String>) -> ApiResult<NextReply> {
        let (settings, providers) = self.read_settings_and_providers().await?;
        let kept = match chat_id {
            Some(id) => self.get_chat(id).await?.model,
            None => None,
        };
        let model = self.resolve_reply_model(kept.as_ref(), &settings, &providers).await?;
        Ok(NextReply {
            settings,
            providers,
            model,
        })
    }

    /// The Tools menu for chat `chat_id`'s next reply (a new chat's when none).
    pub async fn get_chat_tools(&self, chat_id: Option<String>) -> ApiResult<ChatToolsMenu> {
        let next = self.read_next_reply(chat_id).await?;
        let menu = self.list_chat_tools(&next).await?;
        // The totals are the reply's own: the tools it would be sent, as `start_run` sends them.
        let searches = menu.web_search.on && menu.web_search.available;
        // The menu only counts the tools: none runs, so nothing reads its approvals.
        let (unread, _) = tokio::sync::mpsc::channel(1);
        let (sent, _, _) = self
            .build_chat_tools(
                menu.takes_tools,
                searches,
                &next.settings,
                is_memory_on(&next.settings),
                ToolPick::default(),
                ReplyFeed::new(unread),
            )
            .await?;
        let tools_on = sent.list_tools().len() + usize::from(searches);
        Ok(ChatToolsMenu {
            tools_on: u32::try_from(tools_on).unwrap_or(u32::MAX),
            tokens_each_message: count(estimate_sent_tool_tokens(&sent)),
            ..menu
        })
    }

    /// Every tool and app with whether `next` can use it; the totals are left at zero.
    pub(crate) async fn list_chat_tools(&self, next: &NextReply) -> ApiResult<ChatToolsMenu> {
        let NextReply {
            settings,
            providers,
            model,
        } = next;
        let takes_tools = next.takes_tools();
        let choices = read_tool_choices(settings);

        let meetings = BuiltInTool {
            on: choices.meetings,
            available: takes_tools,
            ..one_tool(&KnowledgeTool::new(self.tool_data()))
        };
        let todos = BuiltInTool {
            on: choices.todos,
            available: takes_tools,
            ..one_tool(&TodoTool::new(self.tool_data()))
        };
        let memory = BuiltInTool {
            on: is_memory_on(settings),
            available: takes_tools,
            ..one_tool(&MemoryTool::new(self.tool_data()))
        };
        let settings_tool = BuiltInTool {
            on: choices.settings,
            available: takes_tools,
            ..one_tool(&self.settings_tool())
        };
        let skills = BuiltInTool {
            on: choices.skills,
            available: takes_tools,
            ..one_tool(&SkillTool::new(self.tool_data()))
        };
        let image_model = read_image_choice(settings).map(|(_, model)| model.to_owned());
        let image_generation = BuiltInTool {
            on: choices.image,
            available: takes_tools && image_model.is_some(),
            source: image_model,
            ..one_tool(&self.image_tool())
        };
        let audio_generation = BuiltInTool {
            on: choices.audio,
            available: takes_tools,
            source: self.read_read_aloud().await?.voice,
            ..one_tool(&self.audio_tool())
        };
        let result_views = BuiltInTool {
            on: choices.views,
            available: takes_tools,
            ..one_tool(&ChartTool)
        };
        let artifacts = BuiltInTool {
            on: choices.artifacts,
            available: takes_tools,
            ..one_tool(&ArtifactTool::new(self.tool_data()))
        };
        let notes_tool = self.notes_tool();
        let apple_notes = BuiltInTool {
            on: choices.apple_notes,
            available: takes_tools && notes_tool.is_some(),
            ..one_optional_tool(notes_tool)
        };
        let calendar_tool = self.calendar_tool();
        let apple_calendar = BuiltInTool {
            on: choices.apple_calendar,
            available: takes_tools && calendar_tool.is_some(),
            ..one_optional_tool(calendar_tool)
        };
        // The provider runs its own search: it adds no schema to the message.
        let search_provider = model
            .as_ref()
            .filter(|(resolved, _)| get_web_search_tools(resolved).is_some())
            .map(|(resolved, _)| get_provider_title(&resolved.provider, providers));
        let web_search = BuiltInTool {
            on: choices.web_search,
            available: search_provider.is_some(),
            source: search_provider,
            tokens: 0,
        };

        let servers = self.list_server_tools(&choices.disabled_mcp_tools).await?;
        Ok(ChatToolsMenu {
            model: model
                .as_ref()
                .map(|(resolved, _)| resolved.model.display_name().to_owned()),
            takes_tools,
            ask_before_running: !self.inner.mcp.client.load_mcp_settings().await.allow_all_tools,
            tools_on: 0,
            tokens_each_message: 0,
            web_search,
            image_generation,
            audio_generation,
            result_views,
            artifacts,
            meetings,
            todos,
            memory,
            settings: settings_tool,
            skills,
            apple_notes,
            apple_calendar,
            servers,
        })
    }
}

impl Backend {
    /// Turns the apps `named` on for one reply. One with only some tools off keeps those off: they were chosen one by one.
    pub(crate) async fn turn_on_named_apps(
        &self,
        named: &[Reference],
        disabled: &mut BTreeSet<String>,
    ) -> ApiResult<()> {
        let is_named = |server: &str| named.iter().any(|r| r.kind == ReferenceKind::App && r.id == server);
        if !named.iter().any(|r| r.kind == ReferenceKind::App) {
            return Ok(());
        }
        let servers = self.list_server_tools(disabled).await?.into_iter();
        for server in servers.filter(|server| is_named(&server.name) && server.is_off()) {
            for tool in server.tools {
                disabled.remove(&tool.key);
            }
        }
        Ok(())
    }

    /// Every MCP server with its tools, those in `disabled` switched off.
    pub(crate) async fn list_server_tools(&self, disabled: &BTreeSet<String>) -> ApiResult<Vec<McpServerTools>> {
        let listed = self.list_mcp_tools().await;
        let servers = self.get_mcp_settings().await?.servers.into_iter();
        Ok(servers
            .map(|server| McpServerTools {
                tools: listed
                    .iter()
                    .filter(|tool| tool.server == server.row.name && !tool.app_only)
                    .map(|tool| make_switch(tool, disabled))
                    .collect(),
                name: server.row.name,
                status: server.status,
                icon: server.icon,
                icon_dark: server.icon_dark,
            })
            .collect())
    }
}

/// A single tool's cost.
fn one_tool(tool: &dyn AgentTool) -> BuiltInTool {
    BuiltInTool {
        tokens: count(estimate_tool_tokens(tool)),
        ..BuiltInTool::default()
    }
}

/// A tool that only some devices have.
fn one_optional_tool(tool: Option<impl AgentTool>) -> BuiltInTool {
    tool.map(|tool| one_tool(&tool)).unwrap_or_default()
}

fn make_switch(tool: &McpToolInfo, disabled: &BTreeSet<String>) -> McpToolSwitch {
    let key = make_mcp_tool_key(&tool.server, &tool.name);
    McpToolSwitch {
        on: !disabled.contains(&key),
        key,
        name: tool.name.clone(),
        description: tool.description.clone(),
        writes: tool.destructive,
        tokens: count(estimate_mcp_tool_tokens(tool)),
    }
}

fn count(tokens: usize) -> u64 {
    u64::try_from(tokens).unwrap_or(u64::MAX)
}
