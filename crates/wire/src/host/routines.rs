//! From the backend's routines types to the wire's, and back.

use roci_api::types as api;
use roci_core::routines::runs as core_runs;
use roci_core::settings::routines::DAILY_COST_OPTIONS;
use roci_core::settings::routines::MINUTE_OPTIONS;
use roci_core::settings::routines::TOOL_CALL_OPTIONS;
use std::collections::HashMap;

use super::*;
use crate::*;

impl From<api::Trigger> for RoutineTrigger {
    fn from(trigger: api::Trigger) -> Self {
        match trigger {
            api::Trigger::Schedule { days, hour, minute } => Self::Schedule {
                days: convert_all(days),
                hour: hour.into(),
                minute: minute.into(),
            },
            api::Trigger::BeforeMeeting { minutes } => Self::BeforeMeeting { minutes },
            api::Trigger::SummaryReady => Self::SummaryReady,
            api::Trigger::ByHand => Self::ByHand,
        }
    }
}

impl From<RoutineTrigger> for api::Trigger {
    fn from(trigger: RoutineTrigger) -> Self {
        // Out of range stays out of range: the core refuses it.
        let narrow = |value: u32| u8::try_from(value).unwrap_or(u8::MAX);
        match trigger {
            RoutineTrigger::Schedule { days, hour, minute } => Self::Schedule {
                days: days.into_iter().map(narrow).collect(),
                hour: narrow(hour),
                minute: narrow(minute),
            },
            RoutineTrigger::BeforeMeeting { minutes } => Self::BeforeMeeting { minutes },
            RoutineTrigger::SummaryReady => Self::SummaryReady,
            RoutineTrigger::ByHand => Self::ByHand,
        }
    }
}

impl From<api::ToolGrant> for ToolGrant {
    fn from(grant: api::ToolGrant) -> Self {
        match grant {
            api::ToolGrant::Allow => Self::Allow,
            api::ToolGrant::Ask => Self::Ask,
        }
    }
}

impl From<ToolGrant> for api::ToolGrant {
    fn from(grant: ToolGrant) -> Self {
        match grant {
            ToolGrant::Allow => Self::Allow,
            ToolGrant::Ask => Self::Ask,
        }
    }
}

impl From<api::Notify> for RoutineNotify {
    fn from(notify: api::Notify) -> Self {
        match notify {
            api::Notify::Result => Self::Result,
            api::Notify::NeedsYou => Self::NeedsYou,
            api::Notify::Never => Self::Never,
        }
    }
}

impl From<RoutineNotify> for api::Notify {
    fn from(notify: RoutineNotify) -> Self {
        match notify {
            RoutineNotify::Result => Self::Result,
            RoutineNotify::NeedsYou => Self::NeedsYou,
            RoutineNotify::Never => Self::Never,
        }
    }
}

fn convert_grants(grants: api::ToolGrants) -> HashMap<String, ToolGrant> {
    grants.into_iter().map(|(key, grant)| (key, grant.into())).collect()
}

impl From<api::RoutineDraft> for RoutineDraft {
    fn from(draft: api::RoutineDraft) -> Self {
        Self {
            id: draft.id.map(|id| id.0),
            name: draft.name,
            skill_id: draft.skill_id.map(|id| id.0),
            request: draft.request,
            trigger: draft.trigger.into(),
            model: draft.model,
            tools: convert_grants(draft.tools),
            notify: draft.notify.into(),
            enabled: draft.enabled,
        }
    }
}

impl From<RoutineDraft> for api::RoutineDraft {
    fn from(draft: RoutineDraft) -> Self {
        Self {
            id: draft.id.map(api::RoutineId),
            name: draft.name,
            skill_id: draft.skill_id.map(roci_core::skills::SkillId),
            request: draft.request,
            trigger: draft.trigger.into(),
            model: draft.model,
            tools: draft
                .tools
                .into_iter()
                .map(|(key, grant)| (key, grant.into()))
                .collect(),
            notify: draft.notify.into(),
            enabled: draft.enabled,
        }
    }
}

impl From<roci_api::RoutineStatus> for RoutineStatus {
    fn from(status: roci_api::RoutineStatus) -> Self {
        use roci_api::RoutineStatus as Api;
        match status {
            Api::Running => Self::Running,
            Api::CantRun => Self::CantRun,
            Api::NeedsApproval => Self::NeedsApproval,
            Api::Failed => Self::Failed,
            Api::Paused => Self::Paused,
            Api::On => Self::On,
            Api::Off => Self::Off,
        }
    }
}

impl From<roci_api::RoutineSection> for RoutineSection {
    fn from(section: roci_api::RoutineSection) -> Self {
        use roci_api::RoutineSection as Api;
        match section {
            Api::NeedsYou => Self::NeedsYou,
            Api::On => Self::On,
            Api::Off => Self::Off,
        }
    }
}

impl From<roci_api::Missing> for RoutineMissing {
    fn from(missing: roci_api::Missing) -> Self {
        use roci_api::Missing as Api;
        match missing {
            Api::Skill { name } => Self::Skill { name },
            Api::App { name } => Self::App { name },
            Api::Tool { app, name } => Self::Tool { app, name },
            Api::Unreadable => Self::Unreadable,
        }
    }
}

impl From<RoutinesShow> for roci_api::RoutinesShow {
    fn from(show: RoutinesShow) -> Self {
        match show {
            RoutinesShow::All => Self::All,
            RoutinesShow::NeedsYou => Self::NeedsYou,
            RoutinesShow::On => Self::On,
            RoutinesShow::Off => Self::Off,
        }
    }
}

impl From<roci_api::RoutineRow> for RoutineRow {
    fn from(row: roci_api::RoutineRow) -> Self {
        let routine = row.routine;
        let (skill_id, skill_name) = routine.skill.map(|skill| (skill.id.0, skill.name)).unzip();
        Self {
            id: routine.id.0,
            name: routine.name,
            skill_id,
            skill_name,
            request: routine.request,
            trigger: routine.trigger.map(Into::into),
            model: routine.model,
            tools: routine.tools.map(convert_grants),
            notify: routine.notify.into(),
            enabled: routine.enabled,
            next_run_at: routine.next_run_at,
            status: row.status.into(),
            section: row.section.into(),
            missing: convert_all(row.missing),
            last_run: row.last_run.map(Into::into),
        }
    }
}

impl From<roci_api::RoutinePage> for RoutinePage {
    fn from(page: roci_api::RoutinePage) -> Self {
        Self {
            rows: convert_all(page.rows),
            next: page.next,
        }
    }
}

impl From<core_runs::RunStatus> for RunStatus {
    fn from(status: core_runs::RunStatus) -> Self {
        match status {
            core_runs::RunStatus::Queued => Self::Queued,
            core_runs::RunStatus::Running => Self::Running,
            core_runs::RunStatus::Done => Self::Done,
            core_runs::RunStatus::Failed => Self::Failed,
            core_runs::RunStatus::Stopped => Self::Stopped,
        }
    }
}

impl From<core_runs::Run> for RoutineRun {
    fn from(run: core_runs::Run) -> Self {
        Self {
            id: run.id.0,
            routine_id: run.routine_id.0,
            routine_name: run.routine_name,
            meeting_title: run.meeting_title,
            status: run.status.into(),
            headline: run.headline,
            error: run.error,
            created_at: run.created_at,
            started_at: run.started_at,
            finished_at: run.finished_at,
            seen: run.seen_at.is_some(),
            chat_id: run.chat_id.map(|id| id.0),
            waiting: run.waiting,
            cost: run.cost,
        }
    }
}

impl From<roci_api::RunPage> for RunPage {
    fn from(page: roci_api::RunPage) -> Self {
        Self {
            runs: convert_all(page.runs),
            next: page.next.map(|cursor| ItemCursor {
                at: cursor.at,
                id: cursor.id,
            }),
            total: page.total,
        }
    }
}

impl From<roci_api::NextRoutineRun> for NextRoutineRun {
    fn from(next: roci_api::NextRoutineRun) -> Self {
        Self {
            name: next.name,
            at: next.at,
        }
    }
}

impl From<api::RoutineContents> for RoutineContents {
    fn from(contents: api::RoutineContents) -> Self {
        Self {
            runs: contents.runs,
            results: contents.results,
            files: contents.files,
            kept_chats: contents.kept_chats,
        }
    }
}

impl From<roci_api::RoutineBuiltIn> for RoutineBuiltIn {
    fn from(tool: roci_api::RoutineBuiltIn) -> Self {
        Self {
            key: tool.key,
            available: tool.available,
            always_asks: tool.always_asks,
        }
    }
}

impl From<roci_api::RoutineTools> for RoutineTools {
    fn from(tools: roci_api::RoutineTools) -> Self {
        Self {
            built_in: convert_all(tools.built_in),
            servers: convert_all(tools.servers),
            lead_minutes: tools.lead_minutes,
        }
    }
}

impl From<api::RoutineSettings> for RoutineSettings {
    fn from(settings: api::RoutineSettings) -> Self {
        Self {
            paused: settings.paused,
            max_tool_calls: settings.max_tool_calls,
            max_minutes: settings.max_minutes,
            daily_cost: settings.daily_cost,
            tool_call_options: TOOL_CALL_OPTIONS.to_vec(),
            minute_options: MINUTE_OPTIONS.to_vec(),
            daily_cost_options: DAILY_COST_OPTIONS.to_vec(),
        }
    }
}

impl From<RoutineSettingsChange> for api::RoutineSettingsChange {
    fn from(change: RoutineSettingsChange) -> Self {
        match change {
            RoutineSettingsChange::SetPaused { on } => Self::SetPaused(on),
            RoutineSettingsChange::SetMaxToolCalls { calls } => Self::SetMaxToolCalls(calls),
            RoutineSettingsChange::SetMaxMinutes { minutes } => Self::SetMaxMinutes(minutes),
            RoutineSettingsChange::SetDailyCost { dollars } => Self::SetDailyCost(dollars),
        }
    }
}
