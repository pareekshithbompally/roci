//! From the backend's chat types to the wire's, and back.

use roci_ai::agent as ai_agent;
use roci_ai::providers as ai_providers;
use roci_ai::tools as ai_tools;
use roci_ai::tools::memory::MemoryAction;
use roci_ai::tools::people::change as ai_people;
use roci_ai::tools::people::change::EntityAction;
use roci_ai::tools::routine as ai_routine;
use roci_ai::tools::settings as ai_settings;
use roci_ai::tools::skill as ai_skill;
use roci_ai::tools::todo::TodoAction;
use roci_core::events as core_events;

use crate::*;

impl From<ChatAttachment> for roci_api::ChatAttachment {
    fn from(attachment: ChatAttachment) -> Self {
        Self {
            path: attachment.path,
            media_type: attachment.media_type,
            filename: attachment.filename,
            send_whole: attachment.send_whole,
            keep: attachment.keep,
            pictures: attachment.pictures,
        }
    }
}

impl From<ChatInput> for roci_api::ChatInput {
    fn from(input: ChatInput) -> Self {
        Self {
            session_id: input.session_id,
            text: input.text,
            meeting_id: input.meeting_id,
            references: convert_all(input.references),
            reasoning_effort: input.reasoning_effort.into(),
            model_file: input.model_file,
            attachments: input.attachments.into_iter().map(Into::into).collect(),
            voice: None,
        }
    }
}

impl From<ReasoningEffort> for ai_providers::ReasoningEffort {
    fn from(effort: ReasoningEffort) -> Self {
        match effort {
            ReasoningEffort::ProviderDefault => Self::ProviderDefault,
            ReasoningEffort::None => Self::None,
            ReasoningEffort::Low => Self::Low,
            ReasoningEffort::Medium => Self::Medium,
            ReasoningEffort::High => Self::High,
            ReasoningEffort::Max => Self::Max,
        }
    }
}

impl From<roci_api::ChatEvent> for ChatEvent {
    fn from(event: roci_api::ChatEvent) -> Self {
        use roci_api::ChatEvent as Api;
        match event {
            Api::TextDelta { text } => Self::TextDelta { text },
            Api::ReasoningDelta { text } => Self::ReasoningDelta { text },
            Api::ToolCall { call } => Self::ToolCall { call: call.into() },
            Api::SourcesFound { sources } => Self::SourcesFound {
                sources: convert_all(sources),
            },
            Api::ModelLoad { load } => Self::ModelLoad { load: load.into() },
            Api::ToolCallPreparing {
                key,
                tool_name,
                activity,
            } => Self::ToolCallPreparing {
                key,
                tool_name,
                activity: activity.into(),
            },
            Api::ToolCallPrepared { key } => Self::ToolCallPrepared { key },
            Api::ApprovalNeeded { request } => Self::ApprovalNeeded {
                request: request.into(),
            },
            Api::ApprovalWithdrawn { call_id } => Self::ApprovalWithdrawn { call_id },
            Api::Finished { message } => Self::Finished {
                message: message.into(),
            },
            Api::Stopped { message } => Self::Stopped {
                message: message.into(),
            },
            Api::Failed { error, message } => Self::Failed {
                error: error.into(),
                message: message.map(Into::into),
            },
        }
    }
}

impl From<ai_providers::ModelLoad> for ModelLoad {
    fn from(load: ai_providers::ModelLoad) -> Self {
        use ai_providers::LoadStage as Ai;
        Self {
            stage: match load.stage {
                Ai::Weights => LoadStage::Weights,
                Ai::Draft => LoadStage::Draft,
                Ai::Projector => LoadStage::Projector,
                Ai::Loaded => LoadStage::Loaded,
            },
            percent: load.percent,
        }
    }
}

impl From<ai_agent::WebSource> for WebSource {
    fn from(source: ai_agent::WebSource) -> Self {
        Self {
            url: source.url,
            title: source.title,
        }
    }
}

impl From<ai_agent::TokenUsage> for TokenUsage {
    fn from(usage: ai_agent::TokenUsage) -> Self {
        Self {
            input_tokens: usage.input_tokens,
            output_tokens: usage.output_tokens,
            total_tokens: usage.total_tokens,
            cache_read_tokens: usage.cache_read_tokens,
            cache_write_tokens: usage.cache_write_tokens,
            reasoning_tokens: usage.reasoning_tokens,
        }
    }
}

impl From<ai_tools::Decision> for Decision {
    fn from(decision: ai_tools::Decision) -> Self {
        match decision {
            ai_tools::Decision::Proposed => Self::Proposed,
            ai_tools::Decision::Committed => Self::Committed,
            ai_tools::Decision::Declined => Self::Declined,
            ai_tools::Decision::Undone => Self::Undone,
        }
    }
}

impl From<ai_settings::SettingChange> for SettingChange {
    fn from(change: ai_settings::SettingChange) -> Self {
        Self {
            section: change.section,
            label: change.label,
            before: change.before,
            after: change.after,
            runs: change.runs,
            needs: change
                .needs
                .into_iter()
                .map(|key| NeededKey {
                    name: key.name,
                    held: key.held,
                })
                .collect(),
            can_undo: change.undo.is_some(),
            left_out: change.left_out,
        }
    }
}

impl From<ai_skill::SkillText> for SkillText {
    fn from(text: ai_skill::SkillText) -> Self {
        Self {
            name: text.name,
            description: text.description,
            body: text.body,
        }
    }
}

impl From<ProposalEdits> for roci_api::ProposalEdits {
    fn from(edits: ProposalEdits) -> Self {
        Self {
            text: edits.text,
            left_out: edits.left_out,
            keys: edits.keys,
        }
    }
}

impl From<ai_tools::todo::TodoField> for TodoField {
    fn from(field: ai_tools::todo::TodoField) -> Self {
        match field {
            ai_tools::todo::TodoField::DueDate => Self::DueDate,
            ai_tools::todo::TodoField::ReminderAt => Self::ReminderAt,
            ai_tools::todo::TodoField::Owner => Self::Owner,
        }
    }
}

impl From<ai_people::EntityChange> for EntityChange {
    fn from(change: ai_people::EntityChange) -> Self {
        let (heard_name, heard_in) = change.heard.map(|heard| (heard.name, heard.meeting.into())).unzip();
        Self {
            action: match change.action {
                EntityAction::Create => ProposalAction::Create,
                EntityAction::Update | EntityAction::Combine | EntityAction::Link => ProposalAction::Update,
                EntityAction::Remove => ProposalAction::Delete,
            },
            id: change.edit.id.map(|id| id.0),
            entity_type: change.edit.entity_type,
            profile: change.edit.profile.into(),
            original: change.original.map(Into::into),
            is_self: change.edit.is_self,
            combined: change.other.map(|other| other.name),
            heard_name,
            heard_in,
            memory_count: change.memory_count,
            reason: change.reason,
            left_out: change.left_out,
            problem: change.problem,
        }
    }
}

impl ProposedWrite {
    /// What every kind has; the rest is empty.
    fn new(kind: ProposalKind, action: ProposalAction, decision: Decision, text: String) -> Self {
        Self {
            kind,
            action,
            decision,
            text,
            original_text: None,
            due_date: None,
            reminder_at: None,
            owner: None,
            done: None,
            cleared: Vec::new(),
            meeting_title: None,
            about_name: None,
            about_kind: None,
            entities: Vec::new(),
            event: None,
            settings: Vec::new(),
            skill: None,
            original_skill: None,
            routine: None,
            call: None,
            problem: None,
        }
    }
}

impl From<ai_tools::ProposedWrite> for ProposedWrite {
    fn from(write: ai_tools::ProposedWrite) -> Self {
        let decision = write.decision.into();
        match write.proposal {
            ai_tools::Proposal::Todo(change) => {
                let action = match change.action {
                    TodoAction::Create => ProposalAction::Create,
                    TodoAction::Update => ProposalAction::Update,
                    TodoAction::Delete => ProposalAction::Delete,
                };
                Self {
                    original_text: change.original_text,
                    due_date: change.due_date,
                    reminder_at: change
                        .reminder_date_time
                        .as_deref()
                        .and_then(ai_tools::parse_local_date_time)
                        .and_then(ai_tools::local_ms),
                    owner: change.owner,
                    done: change.done,
                    cleared: change.cleared.into_iter().map(Into::into).collect(),
                    meeting_title: change.meeting_title,
                    ..Self::new(ProposalKind::Todo, action, decision, change.text)
                }
            }
            ai_tools::Proposal::Memory(change) => {
                let action = match change.action {
                    MemoryAction::Create => ProposalAction::Create,
                    MemoryAction::Update => ProposalAction::Update,
                    MemoryAction::Delete => ProposalAction::Delete,
                };
                let (about_name, about_kind) = change.about.unzip();
                Self {
                    original_text: change.original_text,
                    about_name,
                    about_kind,
                    ..Self::new(ProposalKind::Memory, action, decision, change.text)
                }
            }
            ai_tools::Proposal::Entity(change) => {
                let change = EntityChange::from(*change);
                let (action, name) = (change.action, change.profile.name.clone());
                Self {
                    entities: vec![change],
                    ..Self::new(ProposalKind::Entity, action, decision, name)
                }
            }
            ai_tools::Proposal::Entities { changes } => Self {
                entities: convert_all(changes),
                ..Self::new(ProposalKind::Entity, ProposalAction::Update, decision, String::new())
            },
            ai_tools::Proposal::Event(draft) => {
                let action = match draft.original {
                    Some(_) => ProposalAction::Update,
                    None => ProposalAction::Create,
                };
                Self {
                    event: Some(draft.clone().into()),
                    ..Self::new(ProposalKind::Event, action, decision, draft.title)
                }
            }
            ai_tools::Proposal::Settings(change) => Self {
                settings: convert_all(change.changes),
                problem: change.problem,
                ..Self::new(ProposalKind::Settings, ProposalAction::Update, decision, String::new())
            },
            ai_tools::Proposal::Skill(change) => {
                let action = match change.action {
                    ai_skill::SkillAction::Create => ProposalAction::Create,
                    ai_skill::SkillAction::Update => ProposalAction::Update,
                    ai_skill::SkillAction::Delete => ProposalAction::Delete,
                };
                let name = change.skill.name.clone();
                Self {
                    skill: Some(change.skill.into()),
                    original_skill: change.original.map(Into::into),
                    ..Self::new(ProposalKind::Skill, action, decision, name)
                }
            }
            ai_tools::Proposal::Routine(change) => {
                let action = match change.action {
                    ai_routine::RoutineAction::Create => ProposalAction::Create,
                    ai_routine::RoutineAction::Update => ProposalAction::Update,
                    ai_routine::RoutineAction::Delete => ProposalAction::Delete,
                };
                let name = change.routine.name.clone();
                Self {
                    routine: Some(RoutineChange {
                        routine: change.routine.into(),
                        original: change.original.map(Into::into),
                        skill_name: change.skill_name,
                        model_name: change.model_name,
                        new_skill: change.new_skill.map(Into::into),
                    }),
                    ..Self::new(ProposalKind::Routine, action, decision, name)
                }
            }
            ai_tools::Proposal::Call(call) => Self {
                call: Some(HeldCall {
                    server: call.server,
                    arguments: convert_all(roci_api::list_arguments(&call.arguments)),
                    result: call.result,
                }),
                ..Self::new(ProposalKind::Call, ProposalAction::Create, decision, call.tool)
            },
        }
    }
}

impl From<roci_api::ApiEvent> for ApiEvent {
    fn from(event: roci_api::ApiEvent) -> Self {
        use roci_api::ApiEvent as Api;
        match event {
            Api::Core { event } => Self::Core { event: event.into() },
            Api::Lagged { missed } => Self::Lagged { missed },
            Api::CalendarChanged => Self::CalendarChanged,
            Api::CallRecordRequested { title } => Self::CallRecordRequested { title },
            Api::RecordingCheck { meeting_id, asking } => Self::RecordingCheck { meeting_id, asking },
            Api::MeetingRecordRequested { event, join } => Self::MeetingRecordRequested {
                event: (*event).into(),
                join,
            },
            Api::HexSyncChanged => Self::HexSyncChanged,
            Api::ActivityChanged => Self::ActivityChanged,
        }
    }
}

impl From<core_events::Event> for Event {
    fn from(event: core_events::Event) -> Self {
        use core_events::Event as Core;
        match event {
            Core::StoreOpened => Self::StoreOpened,
            Core::MeetingUpdated { meeting_id } => Self::MeetingUpdated { meeting_id },
            Core::MeetingDeleted { meeting_id } => Self::MeetingDeleted { meeting_id },
            Core::CallDetected { app_name, bundle_id } => Self::CallDetected { app_name, bundle_id },
            Core::TodosChanged { todo_ids } => Self::TodosChanged { todo_ids },
            Core::EntitiesChanged => Self::EntitiesChanged,
            Core::SkillsChanged => Self::SkillsChanged,
            Core::RoutinesChanged => Self::RoutinesChanged,
            Core::RunChanged { run_id, routine_id } => Self::RunChanged { run_id, routine_id },
            Core::SummaryReady { meeting_id } => Self::SummaryReady { meeting_id },
            Core::ChatSaved { session_id } => Self::ChatSaved { session_id },
            Core::ReplyStarted { session_id } => Self::ReplyStarted { session_id },
            Core::ChatDeleted { session_id } => Self::ChatDeleted { session_id },
            Core::DictationSaved { id } => Self::DictationSaved { id },
            Core::DictationDeleted { id } => Self::DictationDeleted { id },
            Core::FileAdded { asset_id } => Self::FileAdded { asset_id },
            Core::FileMarked { asset_id } => Self::FileMarked { asset_id },
            Core::AssetsChanged { kind } => Self::AssetsChanged { kind },
            Core::IndexProgressed { done, total } => Self::IndexProgressed { done, total },
            Core::SourceProgressed {
                owner_kind,
                owner_id,
                done,
                total,
            } => Self::SourceProgressed {
                owner_kind,
                owner_id,
                done,
                total,
            },
            Core::SourceIndexed {
                owner_kind,
                owner_id,
                state,
            } => Self::SourceIndexed {
                owner_kind,
                owner_id,
                state,
            },
            Core::IndexRebuilt => Self::IndexRebuilt,
            Core::ProvidersChanged { provider } => Self::ProvidersChanged { provider },
            Core::ModelDownloadProgressed {
                model_id,
                downloaded_bytes,
                total_bytes,
            } => Self::ModelDownloadProgressed {
                model_id,
                downloaded_bytes,
                total_bytes,
            },
            Core::ModelDownloadFinished {
                model_id,
                error,
                cancelled,
            } => Self::ModelDownloadFinished {
                model_id,
                error,
                cancelled,
            },
            Core::ModelLoadChanged { model_id, loaded } => Self::ModelLoadChanged { model_id, loaded },
            Core::ModelLoadStarted { model_id } => Self::ModelLoadStarted { model_id },
            Core::ModelFactsUpdated => Self::ModelFactsUpdated,
            Core::RecordingStarted { meeting_id } => Self::RecordingStarted { meeting_id },
            Core::RecordingStopped { meeting_id } => Self::RecordingStopped { meeting_id },
            Core::RecordingPauseChanged { meeting_id, paused } => Self::RecordingPauseChanged { meeting_id, paused },
            Core::LevelFrameMeasured {
                levels,
                level,
                peak,
                speaking,
            } => Self::LevelFrameMeasured {
                levels,
                level,
                peak,
                speaking,
            },
            Core::RecordingSourceChanged {
                meeting_id,
                source,
                state,
            } => Self::RecordingSourceChanged {
                meeting_id,
                source: source.into(),
                state: state.into(),
            },
            Core::CallOfferWithdrawn { bundle_id } => Self::CallOfferWithdrawn { bundle_id },
            Core::LiveTextUpdated {
                meeting_id,
                committed,
                tentative,
            } => Self::LiveTextUpdated {
                meeting_id,
                committed,
                tentative,
            },
            Core::TranscriptionProgressed {
                meeting_id,
                current,
                total,
            } => Self::TranscriptionProgressed {
                meeting_id,
                current,
                total,
            },
            Core::DictationStateChanged { id, state, changed_at } => Self::DictationStateChanged {
                id,
                state: state.into(),
                changed_at,
            },
            Core::DictationTextChanged {
                id,
                committed,
                tentative,
            } => Self::DictationTextChanged {
                id,
                committed,
                tentative,
            },
            Core::DictationLiveLost { id } => Self::DictationLiveLost { id },
            Core::DictationTakenOver { id, is_midway } => Self::DictationTakenOver { id, is_midway },
            Core::DictationEnded {
                id,
                ending,
                failure,
                text,
            } => Self::DictationEnded {
                id,
                ending: ending.into(),
                failure: failure.map(Into::into),
                text,
            },
            Core::SpeechChunkStarted {
                request_id,
                index,
                text,
            } => Self::SpeechChunkStarted {
                request_id,
                index,
                text,
            },
            Core::SpeechMarkStarted {
                request_id,
                chunk,
                mark,
            } => Self::SpeechMarkStarted {
                request_id,
                chunk,
                mark: mark.into(),
            },
            Core::SpeechVoiceChanged { request_id } => Self::SpeechVoiceChanged { request_id },
            Core::SpeechFinished { request_id } => Self::SpeechFinished { request_id },
            Core::HexMeetingFinished { hex_meeting_id } => Self::HexMeetingFinished { hex_meeting_id },
            Core::HexWatchChanged { state } => Self::HexWatchChanged { state: state.into() },
            Core::NotificationAnswered {
                notice_id,
                action,
                user_info,
            } => Self::NotificationAnswered {
                notice_id,
                action,
                user_info: user_info.into_iter().collect(),
            },
            Core::SettingChanged { key } => Self::SettingChanged { key: key.into() },
            Core::PermissionsChanged => Self::PermissionsChanged,
            Core::McpServerUpdated { server } => Self::McpServerUpdated { server },
            Core::McpHostChanged => Self::McpHostChanged,
        }
    }
}
