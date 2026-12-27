//! From the backend's settings types to the wire's, and back.

use roci_core::integrations::apple_notes;
use roci_core::integrations::calendar;
use roci_core::integrations::hex;
use roci_core::integrations::reminders as core_reminders;
use roci_core::meetings::due as core_due;
use roci_core::models::registry::defaults as core_defaults;
use roci_core::models::registry::keys;
use roci_core::settings::default_models;
use roci_core::settings::general;
use roci_core::settings::integrations;
use roci_core::settings::notification_prefs;
use roci_core::settings::storage as storage_settings;

use crate::*;

impl From<general::Transcribe> for Transcribe {
    fn from(when: general::Transcribe) -> Self {
        match when {
            general::Transcribe::Live => Self::Live,
            general::Transcribe::After => Self::After,
            general::Transcribe::Manual => Self::Manual,
        }
    }
}

impl From<Transcribe> for general::Transcribe {
    fn from(when: Transcribe) -> Self {
        match when {
            Transcribe::Live => Self::Live,
            Transcribe::After => Self::After,
            Transcribe::Manual => Self::Manual,
        }
    }
}

impl From<general::GeneralSettings> for GeneralSettings {
    fn from(settings: general::GeneralSettings) -> Self {
        Self {
            hide_tool_calls: settings.hide_tool_calls,
            show_model_avatars: settings.show_model_avatars,
            hide_start_cards: settings.hide_start_cards,
            capture_source: settings.capture_source.into(),
            transcribe: settings.transcribe.into(),
            imports_at_once: settings.imports_at_once(),
            max_imports_at_once: general::MAX_IMPORTS_AT_ONCE,
            refine_search: settings.refine_search,
            silence_check_minutes: settings.silence_check_minutes,
            silence_check_options: general::SILENCE_CHECK_OPTIONS.to_vec(),
            silence_answer_minutes: general::SILENCE_ANSWER_MINUTES,
            onboarded: settings.onboarded,
        }
    }
}

impl From<GeneralChange> for general::GeneralChange {
    fn from(change: GeneralChange) -> Self {
        match change {
            GeneralChange::SetHideToolCalls { on } => Self::SetHideToolCalls(on),
            GeneralChange::SetShowModelAvatars { on } => Self::SetShowModelAvatars(on),
            GeneralChange::SetHideStartCards { on } => Self::SetHideStartCards(on),
            GeneralChange::SetCaptureSource { source } => Self::SetCaptureSource(source.into()),
            GeneralChange::SetTranscribe { when } => Self::SetTranscribe(when.into()),
            GeneralChange::SetImportsAtOnce { count } => Self::SetImportsAtOnce(count),
            GeneralChange::SetRefineSearch { on } => Self::SetRefineSearch(on),
            GeneralChange::SetSilenceCheckMinutes { minutes } => Self::SetSilenceCheckMinutes(minutes),
            GeneralChange::SetOnboarded { done } => Self::SetOnboarded(done),
        }
    }
}

impl From<keys::ModelRef> for ModelRef {
    fn from(model: keys::ModelRef) -> Self {
        Self {
            provider: model.provider,
            model: model.model,
        }
    }
}

impl From<ModelRef> for keys::ModelRef {
    fn from(model: ModelRef) -> Self {
        Self::new(model.provider, model.model)
    }
}

impl From<default_models::ModelChoiceJob> for ModelChoiceJob {
    fn from(job: default_models::ModelChoiceJob) -> Self {
        use default_models::ModelChoiceJob as Core;
        match job {
            Core::Chat => Self::Chat,
            Core::Summary => Self::Summary,
            Core::Transcription => Self::Transcription,
            Core::Image => Self::Image,
            Core::ReadAloud => Self::ReadAloud,
        }
    }
}

impl From<ModelChoiceJob> for default_models::ModelChoiceJob {
    fn from(job: ModelChoiceJob) -> Self {
        match job {
            ModelChoiceJob::Chat => Self::Chat,
            ModelChoiceJob::Summary => Self::Summary,
            ModelChoiceJob::Transcription => Self::Transcription,
            ModelChoiceJob::Image => Self::Image,
            ModelChoiceJob::ReadAloud => Self::ReadAloud,
        }
    }
}

impl From<default_models::ReadAloudEngine> for ReadAloudEngine {
    fn from(engine: default_models::ReadAloudEngine) -> Self {
        match engine {
            default_models::ReadAloudEngine::SystemVoices => Self::SystemVoices,
            default_models::ReadAloudEngine::Model { id } => Self::Model { id },
        }
    }
}

impl From<ReadAloudEngine> for default_models::ReadAloudEngine {
    fn from(engine: ReadAloudEngine) -> Self {
        match engine {
            ReadAloudEngine::SystemVoices => Self::SystemVoices,
            ReadAloudEngine::Model { id } => Self::Model { id },
        }
    }
}

impl From<default_models::ReadAloud> for ReadAloud {
    fn from(read_aloud: default_models::ReadAloud) -> Self {
        Self {
            engine: read_aloud.engine.into(),
            voice: read_aloud.voice,
            word_timings: WordTimings {
                on: read_aloud.word_timings.on,
                available: read_aloud.word_timings.available,
            },
        }
    }
}

impl From<default_models::ChatTools> for ChatTools {
    fn from(tools: default_models::ChatTools) -> Self {
        Self {
            meeting_tools: tools.meeting_tools,
            todos: tools.todos,
            image_generation: tools.image_generation,
            audio_generation: tools.audio_generation,
            result_views: tools.result_views,
            artifacts: tools.artifacts,
            web_search: tools.web_search,
            apple_notes: tools.apple_notes,
            apple_calendar: tools.apple_calendar,
            settings: tools.settings,
            skills: tools.skills,
            disabled_mcp_tools: tools.disabled_mcp_tools,
        }
    }
}

impl From<ChatTool> for default_models::ChatTool {
    fn from(tool: ChatTool) -> Self {
        match tool {
            ChatTool::MeetingTools => Self::MeetingTools,
            ChatTool::Todos => Self::Todos,
            ChatTool::ImageGeneration => Self::ImageGeneration,
            ChatTool::AudioGeneration => Self::AudioGeneration,
            ChatTool::ResultViews => Self::ResultViews,
            ChatTool::Artifacts => Self::Artifacts,
            ChatTool::WebSearch => Self::WebSearch,
            ChatTool::AppleNotes => Self::AppleNotes,
            ChatTool::AppleCalendar => Self::AppleCalendar,
            ChatTool::Settings => Self::Settings,
            ChatTool::Skills => Self::Skills,
        }
    }
}

impl From<default_models::DefaultModels> for DefaultModels {
    fn from(models: default_models::DefaultModels) -> Self {
        Self {
            chat_model: models.chat_model,
            analyze_model: models.analyze_model,
            summary_model: models.summary_model,
            transcription: models.transcription.map(Into::into),
            image: models.image.map(Into::into),
            read_aloud: models.read_aloud.into(),
            chat_titles: models.chat_titles,
            follow_ups: models.follow_ups,
            chat_tools: models.chat_tools.into(),
        }
    }
}

impl From<DefaultModelsChange> for default_models::DefaultModelsChange {
    fn from(change: DefaultModelsChange) -> Self {
        match change {
            DefaultModelsChange::SetChatModel { key } => Self::SetChatModel(key),
            DefaultModelsChange::SetAnalyzeModel { key } => Self::SetAnalyzeModel(key),
            DefaultModelsChange::SetTranscriptionModel { model } => Self::SetTranscriptionModel(model.map(Into::into)),
            DefaultModelsChange::SetImageModel { model } => Self::SetImageModel(model.map(Into::into)),
            DefaultModelsChange::SetReadAloud { engine, voice } => Self::SetReadAloud {
                engine: engine.into(),
                voice,
            },
            DefaultModelsChange::SetReadAloudWordTimings { on } => Self::SetReadAloudWordTimings(on),
            DefaultModelsChange::SetChatTitles { on } => Self::SetChatTitles(on),
            DefaultModelsChange::SetFollowUps { on } => Self::SetFollowUps(on),
            DefaultModelsChange::SetChatTool { tool, on } => Self::SetChatTool { tool: tool.into(), on },
            DefaultModelsChange::SetMcpTools { keys, on } => Self::SetMcpTools { keys, on },
        }
    }
}

impl From<OnDeviceSet> for core_defaults::OnDeviceSet {
    fn from(set: OnDeviceSet) -> Self {
        match set {
            OnDeviceSet::Western => Self::Western,
            OnDeviceSet::Indic => Self::Indic,
        }
    }
}

impl From<notification_prefs::NotificationKind> for NotificationKind {
    fn from(kind: notification_prefs::NotificationKind) -> Self {
        use notification_prefs::NotificationKind as Core;
        match kind {
            Core::MeetingReminders => Self::MeetingReminders,
            Core::DetectedCalls => Self::DetectedCalls,
            Core::RecordingReady => Self::RecordingReady,
            Core::HexImports => Self::HexImports,
            Core::ModelDownloads => Self::ModelDownloads,
            Core::ChatReplies => Self::ChatReplies,
            Core::TodoReminders => Self::TodoReminders,
            Core::Dictations => Self::Dictations,
            Core::RoutineResults => Self::RoutineResults,
        }
    }
}

impl From<NotificationKind> for notification_prefs::NotificationKind {
    fn from(kind: NotificationKind) -> Self {
        match kind {
            NotificationKind::MeetingReminders => Self::MeetingReminders,
            NotificationKind::DetectedCalls => Self::DetectedCalls,
            NotificationKind::RecordingReady => Self::RecordingReady,
            NotificationKind::HexImports => Self::HexImports,
            NotificationKind::ModelDownloads => Self::ModelDownloads,
            NotificationKind::ChatReplies => Self::ChatReplies,
            NotificationKind::TodoReminders => Self::TodoReminders,
            NotificationKind::Dictations => Self::Dictations,
            NotificationKind::RoutineResults => Self::RoutineResults,
        }
    }
}

impl From<notification_prefs::NotificationPrefs> for NotificationPrefs {
    fn from(prefs: notification_prefs::NotificationPrefs) -> Self {
        Self {
            meeting_reminders: prefs.meeting_reminders,
            detected_calls: prefs.detected_calls,
            recording_ready: prefs.recording_ready,
            hex_imports: prefs.hex_imports,
            model_downloads: prefs.model_downloads,
            chat_replies: prefs.chat_replies,
            todo_reminders: prefs.todo_reminders,
            dictations: prefs.dictations,
            routine_results: prefs.routine_results,
            meeting_lead_minutes: prefs.meeting_lead_minutes,
        }
    }
}

impl From<roci_api::NotificationSettings> for NotificationSettings {
    fn from(settings: roci_api::NotificationSettings) -> Self {
        Self {
            prefs: settings.prefs.into(),
            kinds: settings
                .kinds
                .into_iter()
                .map(|offer| NotificationKindOffer {
                    kind: offer.kind.into(),
                    available: offer.available,
                })
                .collect(),
            meeting_lead_minutes_options: settings.meeting_lead_minutes_options,
        }
    }
}

impl From<NotificationsChange> for notification_prefs::NotificationsChange {
    fn from(change: NotificationsChange) -> Self {
        match change {
            NotificationsChange::SetKind { kind, on } => Self::SetKind { kind: kind.into(), on },
            NotificationsChange::SetMeetingLeadMinutes { minutes } => Self::SetMeetingLeadMinutes(minutes),
        }
    }
}

impl From<integrations::IntegrationKind> for IntegrationKind {
    fn from(kind: integrations::IntegrationKind) -> Self {
        use integrations::IntegrationKind as Core;
        match kind {
            Core::AppleIntelligence => Self::AppleIntelligence,
            Core::Calendar => Self::Calendar,
            Core::Reminders => Self::Reminders,
            Core::AppleNotes => Self::AppleNotes,
            Core::Spotlight => Self::Spotlight,
            Core::Hex => Self::Hex,
        }
    }
}

impl From<IntegrationKind> for integrations::IntegrationKind {
    fn from(kind: IntegrationKind) -> Self {
        match kind {
            IntegrationKind::AppleIntelligence => Self::AppleIntelligence,
            IntegrationKind::Calendar => Self::Calendar,
            IntegrationKind::Reminders => Self::Reminders,
            IntegrationKind::AppleNotes => Self::AppleNotes,
            IntegrationKind::Spotlight => Self::Spotlight,
            IntegrationKind::Hex => Self::Hex,
        }
    }
}

impl From<integrations::IntegrationSetting> for IntegrationSetting {
    fn from(setting: integrations::IntegrationSetting) -> Self {
        Self {
            enabled: setting.enabled,
            since: setting.since,
            list_id: setting.list_id,
        }
    }
}

impl From<IntegrationChange> for integrations::IntegrationChange {
    fn from(change: IntegrationChange) -> Self {
        match change {
            IntegrationChange::SetEnabled { on } => Self::SetEnabled(on),
            IntegrationChange::SetListId { list_id } => Self::SetListId(list_id),
        }
    }
}

impl From<roci_api::StorageSettings> for StorageSettings {
    fn from(settings: roci_api::StorageSettings) -> Self {
        Self {
            data_folder: settings.data_folder,
            retention: settings
                .retention
                .into_iter()
                .map(|row| RetentionRow {
                    class: row.class.into(),
                    days: row.days,
                    count: row.count,
                    bytes: row.bytes,
                    shorter_days: row.shorter_days,
                })
                .collect(),
            retention_days_options: settings.retention_days_options,
            database_bytes: settings.database_bytes,
            cache_bytes: settings.cache_bytes,
            models_bytes: settings.models_bytes,
            total_bytes: settings.total_bytes,
            index: settings
                .index
                .into_iter()
                .map(|row| IndexRow {
                    meetings: row.meetings,
                    indexed: row.indexed,
                    total: row.total,
                    pieces: row.pieces,
                    synced: row.synced,
                })
                .collect(),
        }
    }
}

impl From<storage_settings::RetentionClass> for RetentionClass {
    fn from(class: storage_settings::RetentionClass) -> Self {
        use storage_settings::RetentionClass as C;
        match class {
            C::Meetings => Self::Meetings,
            C::Recordings => Self::Recordings,
            C::Chats => Self::Chats,
            C::Images => Self::Images,
            C::Dictations => Self::Dictations,
        }
    }
}

impl From<RetentionClass> for storage_settings::RetentionClass {
    fn from(class: RetentionClass) -> Self {
        match class {
            RetentionClass::Meetings => Self::Meetings,
            RetentionClass::Recordings => Self::Recordings,
            RetentionClass::Chats => Self::Chats,
            RetentionClass::Images => Self::Images,
            RetentionClass::Dictations => Self::Dictations,
        }
    }
}

impl From<StorageChange> for storage_settings::StorageChange {
    fn from(change: StorageChange) -> Self {
        match change {
            StorageChange::SetRetention { class, days } => Self::SetRetention {
                class: class.into(),
                days,
            },
        }
    }
}

impl From<hex::HexStatus> for HexStatus {
    fn from(status: hex::HexStatus) -> Self {
        Self {
            running: status.running,
            models: convert_all(status.models),
        }
    }
}

impl From<hex::HexModel> for HexModel {
    fn from(model: hex::HexModel) -> Self {
        Self {
            id: model.id,
            name: model.name,
            installed: model.installed,
        }
    }
}

impl From<roci_api::Capabilities> for Capabilities {
    fn from(capabilities: roci_api::Capabilities) -> Self {
        Self {
            apple_on_device_model: capabilities.apple_on_device_model,
            apple_speech: capabilities.apple_speech,
            voice_conversation: capabilities.voice_conversation,
            device_sound: capabilities.device_sound,
            document_reader: capabilities.document_reader,
            calendar: capabilities.calendar,
            notifications: capabilities.notifications,
            call_detection: capabilities.call_detection,
            llama_server: capabilities.llama_server,
            local_embedding_model: capabilities.local_embedding_model,
            system_audio: capabilities.system_audio,
            mcp: capabilities.mcp,
        }
    }
}

impl From<roci_core::settings::SettingKey> for SettingKey {
    fn from(key: roci_core::settings::SettingKey) -> Self {
        use roci_core::settings::SettingKey as K;
        match key {
            K::ChatModel => Self::ChatModel,
            K::AnalyzeModel => Self::AnalyzeModel,
            K::TranscriptionProvider => Self::TranscriptionProvider,
            K::TranscriptionModel => Self::TranscriptionModel,
            K::ImageProvider => Self::ImageProvider,
            K::ImageModel => Self::ImageModel,
            K::ReadAloudEngine => Self::ReadAloudEngine,
            K::ReadAloudVoice => Self::ReadAloudVoice,
            K::ReadAloudWordTimings => Self::ReadAloudWordTimings,
            K::ChatTitles => Self::ChatTitles,
            K::FollowUps => Self::FollowUps,
            K::RefineSearch => Self::RefineSearch,
            K::ChatTools => Self::ChatTools,
            K::HideToolCalls => Self::HideToolCalls,
            K::ShowModelAvatars => Self::ShowModelAvatars,
            K::DefaultAudioSource => Self::DefaultAudioSource,
            K::LiveTranscription => Self::LiveTranscription,
            K::AutoTranscribe => Self::AutoTranscribe,
            K::JobProcessing => Self::JobProcessing,
            K::ModelIdleMinutes => Self::ModelIdleMinutes,
            K::OnDeviceEngine => Self::OnDeviceEngine,
            K::ModelDirectory => Self::ModelDirectory,
            K::AppleIntelligenceIntegration => Self::AppleIntelligenceIntegration,
            K::CalendarIntegration => Self::CalendarIntegration,
            K::RemindersIntegration => Self::RemindersIntegration,
            K::AppleNotesIntegration => Self::AppleNotesIntegration,
            K::SpotlightIntegration => Self::SpotlightIntegration,
            K::HexIntegration => Self::HexIntegration,
            K::Notifications => Self::Notifications,
            K::Personalization => Self::Personalization,
            K::StorageRetention => Self::StorageRetention,
            K::Onboarding => Self::Onboarding,
            K::Haptics => Self::Haptics,
            K::SilenceCheckMinutes => Self::SilenceCheckMinutes,
            K::Routines => Self::Routines,
            K::PdfMarkup => Self::PdfMarkup,
            K::Pairing => Self::Pairing,
            K::MicSessionMinutes => Self::MicSessionMinutes,
            K::HideStartCards => Self::HideStartCards,
        }
    }
}

impl From<roci_api::SetGroup> for SetGroup {
    fn from(group: roci_api::SetGroup) -> Self {
        match group {
            roci_api::SetGroup::Cloud => Self::Cloud,
            roci_api::SetGroup::Local => Self::Local,
            roci_api::SetGroup::OnDevice => Self::OnDevice,
        }
    }
}

impl From<roci_api::DefaultSetRow> for DefaultSetRow {
    fn from(row: roci_api::DefaultSetRow) -> Self {
        Self {
            provider: row.provider,
            title: row.title,
            set: row.set.map(Into::into),
            group: row.group.into(),
            needs_key: row.needs_key,
            in_use: row.in_use,
            needs_download: row.needs_download,
            chat: row.chat,
            transcription: row.transcription,
            read_aloud: row.read_aloud,
            images: row.images,
        }
    }
}

impl From<roci_api::DefaultSetReview> for DefaultSetReview {
    fn from(review: roci_api::DefaultSetReview) -> Self {
        Self {
            jobs: review
                .jobs
                .into_iter()
                .map(|job| JobReview {
                    job: job.job.into(),
                    model: job.model,
                    name: job.name,
                    gone: job.gone,
                    options: job
                        .options
                        .into_iter()
                        .map(|o| JobOption { id: o.id, name: o.name })
                        .collect(),
                })
                .collect(),
        }
    }
}

impl From<JobChoice> for roci_api::JobChoice {
    fn from(choice: JobChoice) -> Self {
        Self {
            job: choice.job.into(),
            model: choice.model,
        }
    }
}

impl From<core_defaults::OnDeviceSet> for OnDeviceSet {
    fn from(set: core_defaults::OnDeviceSet) -> Self {
        match set {
            core_defaults::OnDeviceSet::Western => Self::Western,
            core_defaults::OnDeviceSet::Indic => Self::Indic,
        }
    }
}

impl From<roci_core::integrations::url_actions::UrlAction> for UrlAction {
    fn from(action: roci_core::integrations::url_actions::UrlAction) -> Self {
        use roci_core::integrations::url_actions::UrlAction as A;
        match action {
            A::Record => Self::Record,
            A::Stop => Self::Stop,
            A::Show => Self::Show,
            A::Settings => Self::Settings,
            A::Ask { question } => Self::Ask { question },
            A::Meeting { id } => Self::Meeting { id },
        }
    }
}

impl From<roci_core::integrations::hex::HexWatchState> for HexWatchState {
    fn from(state: roci_core::integrations::hex::HexWatchState) -> Self {
        use roci_core::integrations::hex::HexWatchState as S;
        match state {
            S::Live => Self::Live,
            S::LabsOff => Self::LabsOff,
            S::Waiting => Self::Waiting,
        }
    }
}

impl From<roci_api::HexSyncState> for HexSyncState {
    fn from(state: roci_api::HexSyncState) -> Self {
        Self {
            watch: state.watch.map(Into::into),
            syncing: state.syncing,
            last_synced_at: state.last_synced_at,
            failed: state.failed,
            error: state.error,
        }
    }
}

impl From<AppleNote> for apple_notes::Note {
    fn from(note: AppleNote) -> Self {
        Self {
            id: note.id,
            title: note.title,
            text: note.text,
        }
    }
}

impl From<NoteWording> for apple_notes::NoteWording {
    fn from(wording: NoteWording) -> Self {
        Self {
            headings: wording.headings.into(),
            date: wording.date,
            open_link: wording.open_link,
        }
    }
}

impl From<calendar::Occurrence> for Occurrence {
    fn from(occurrence: calendar::Occurrence) -> Self {
        Self {
            event_id: occurrence.event_id,
            start_ms: occurrence.start_ms,
            end_ms: occurrence.end_ms,
        }
    }
}

impl From<calendar::EventDraft> for EventDraft {
    fn from(draft: calendar::EventDraft) -> Self {
        Self {
            original: draft.original.map(Into::into),
            title: draft.title,
            start_ms: draft.start_ms,
            end_ms: draft.end_ms,
            is_all_day: draft.is_all_day,
            location: draft.location,
            notes: draft.notes,
            calendar_name: draft.calendar_name,
        }
    }
}

impl From<FoundReminder> for core_reminders::FoundReminder {
    fn from(found: FoundReminder) -> Self {
        Self {
            reminder_id: found.reminder_id,
            url: found.url,
            title: found.title,
            due: found.due.map(Into::into),
            completed: found.completed,
        }
    }
}

impl From<TodoDue> for core_due::TodoDue {
    fn from(due: TodoDue) -> Self {
        Self {
            year: due.year,
            month: due.month,
            day: due.day,
            time: due.time.map(|time| core_due::DueTime {
                hour: time.hour,
                minute: time.minute,
            }),
        }
    }
}

impl From<core_due::TodoDue> for TodoDue {
    fn from(due: core_due::TodoDue) -> Self {
        Self {
            year: due.year,
            month: due.month,
            day: due.day,
            time: due.time.map(|time| DueTime {
                hour: time.hour,
                minute: time.minute,
            }),
        }
    }
}

impl From<core_reminders::ReminderWrite> for ReminderWrite {
    fn from(write: core_reminders::ReminderWrite) -> Self {
        Self {
            todo_id: write.todo_id,
            reminder_id: write.reminder_id,
            title: write.title,
            meeting_title: write.meeting_title,
            url: write.url,
            due: write.due.map(Into::into),
            completed: write.completed,
        }
    }
}

impl From<ReminderWrite> for core_reminders::ReminderWrite {
    fn from(write: ReminderWrite) -> Self {
        Self {
            todo_id: write.todo_id,
            reminder_id: write.reminder_id,
            title: write.title,
            meeting_title: write.meeting_title,
            url: write.url,
            due: write.due.map(Into::into),
            completed: write.completed,
        }
    }
}

impl From<core_reminders::RemindersPlan> for RemindersPlan {
    fn from(plan: core_reminders::RemindersPlan) -> Self {
        Self {
            list_id: plan.list_id,
            writes: plan.writes.into_iter().map(Into::into).collect(),
            deletes: plan.deletes,
        }
    }
}

impl From<roci_core::integrations::url_actions::UrlActionKind> for UrlActionKind {
    fn from(kind: roci_core::integrations::url_actions::UrlActionKind) -> Self {
        use roci_core::integrations::url_actions::UrlActionKind as K;
        match kind {
            K::Record => Self::Record,
            K::Stop => Self::Stop,
            K::Ask => Self::Ask,
            K::Meeting => Self::Meeting,
            K::Show => Self::Show,
            K::Settings => Self::Settings,
        }
    }
}

impl From<NoteHeadings> for roci_core::meetings::export::NoteHeadings {
    fn from(headings: NoteHeadings) -> Self {
        Self {
            summary: headings.summary,
            key_points: headings.key_points,
            decisions: headings.decisions,
            action_items: headings.action_items,
            next_steps: headings.next_steps,
            chapters: headings.chapters,
            transcript: headings.transcript,
        }
    }
}
