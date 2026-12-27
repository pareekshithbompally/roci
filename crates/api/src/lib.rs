//! The one API the apps call: `Backend`, which combines core and ai.

mod activity;
mod apple_notes;
mod calendar;
mod call_offers;
pub mod chat;
mod chat_attachments;
pub mod chat_parts;
mod chat_tools;
mod chat_usage;
mod chat_wait;
mod conversation;
mod device_dictation;
mod engine;
mod error;
pub mod events;
mod excerpt;
mod hex;
mod knowledge;
mod library;
mod logging;
pub mod mcp;
mod mcp_settings;
mod meeting_reminders;
mod meetings;
mod memories;
mod menu_bar;
mod models;
mod notices;
mod overview;
mod pairing;
mod personalization;
mod proposals;
mod providers;
mod recording;
mod recording_check;
mod references;
mod reply_feed;
mod routines;
mod search;
mod sessions;
mod settings;
mod settings_catalog;
mod skills;
mod start_page;
mod storage;
mod tool_activity;
mod transcription;
mod usage;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Weak};

use parking_lot::Mutex;
use roci_ai::providers::apple_on_device::AppleOnDeviceModel;
use roci_ai::providers::audio::CloudAudio;
use roci_ai::providers::{OnDeviceRuntime, ProviderType, Runtimes, get_provider_type};
use roci_ai::structured::find_context_tokens;
use roci_core::events::{Event, Events};
use roci_core::integrations::apple_notes::{NotesStore, NotesWriter};
use roci_core::integrations::calendar::CalendarSource;
use roci_core::integrations::hex::HexWatch;
use roci_core::integrations::notifications::{Notifications, Notifier};
use roci_core::library::DocumentReader;
use roci_core::meetings::imports::ImportQueue;
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::models::registry::{ModelProvider, SettingValues, read_setting_values};
use roci_core::models::{Models, ModelsDev};
use roci_core::search::Indexer;
use roci_core::secrets::Secrets;
use roci_core::settings::notification_prefs::NotificationKind;
use roci_core::settings::personalization::read_personalization;
use roci_core::settings::{SettingKey, read_settings};
use roci_core::speech::duplex::DuplexAudio;
use roci_core::speech::{Speech, VoiceRunner};
use roci_core::store::Store;
use roci_core::transcription::adapters::SpeechEngines;
use roci_core::transcription::dictation_session::DictationSession;
use roci_core::transcription::meeting_live::MeetingLive;
use roci_core::transcription::pipeline::CancelToken;
use roci_core::transcription::{AppleSpeech, Transcription};
use roci_core::{KeychainItem, Paths};
use serde::Serialize;
use tokio::sync::broadcast::error::RecvError;

use crate::personalization::{make_engine_tuning, resolve_saved_tuning};

pub use calendar::{UpcomingEvent, UpcomingWeek};
pub use chat::{ChatAttachment, ChatEvent, ChatInput, ChatStream};
pub use chat_attachments::{AttachItem, AttachOptions, AttachmentKind};
pub use chat_parts::{ChatMessagePage, ChatMessageView, ChatThread, MessagePart, ToolCallPart, ToolOutput, ToolState};
pub use chat_tools::{BuiltInTool, ChatToolsMenu, McpServerTools, McpToolSwitch};
pub use chat_usage::{ChatUsage, ContextLevel};
pub use conversation::{
    ConversationControl, ConversationEvent, ConversationInput, ConversationStart, ConversationStream,
    DeviceConversation, DevicePiece, DeviceTold, SoundOrder,
};
pub use device_dictation::DeviceWords;
pub use error::{ApiError, ApiResult};
pub use events::{ApiEvent, EventStream};
pub use hex::HexSyncState;
pub use library::{GalleryEntry, KnowledgeHit, KnowledgePage};
pub use logging::start_logging;
pub use mcp::{McpHostView, McpLaunch, run_mcp_relay};
pub use mcp_settings::{McpFailure, McpJsonOutcome, McpServerStatus, McpServerView, McpSettingsView, McpUpdate};
pub use meetings::ImportInput;
pub use meetings::RunChoices;
pub use menu_bar::{MenuItem, MenuModel, MenuRow};
pub use models::LocalModelInfo;
pub use overview::{CalendarReach, NextUp, Overview};
pub use personalization::{
    LanguageView, LanguagesUse, PersonalizationChange, PersonalizationProblem, PersonalizationView, SpeechModelView,
    TemplateView, TuningChange, TuningModelView,
};
pub use proposals::ProposalEdits;
pub use providers::{
    AddServerOutcome, EngineSettingsView, ProviderModel, ProviderScan, ProviderSetting, ProviderSettings,
    ServerAppOption,
};
pub use recording::RecordInput;
pub use recording_check::RecordingNotices;
pub use references::{
    ReferenceGroup, ReferencePage, ReferenceRow, ReferenceSection, ReferenceState, SentReference, ShownReference,
};
pub use roci_ai::prompts::attached::{Reference, ReferenceKind};
pub use routines::needs::{Missing, RoutineBuiltIn, RoutineTools};
pub use routines::{NextRoutineRun, RoutinePage, RoutineRow, RoutineSection, RoutineStatus, RoutinesShow, RunPage};
pub use sessions::SessionItem;
pub use settings::{
    DefaultSetReview, DefaultSetRow, JobChoice, JobOption, JobReview, NotificationKindOffer, NotificationSettings,
    SetGroup,
};
pub use skills::SkillExport;
pub use start_page::{StartCard, StartPage};
pub use storage::{IndexRow, RetentionRow, StorageSettings};
pub use tool_activity::{ToolActivity, ToolArgument, list_arguments};
pub use transcription::{DictationItem, DictationLevelsStream, DictationPage};
pub use usage::{
    PriceRow, PriceSource, UsageMeasure, UsageModelName, UsagePart, UsagePartPage, UsagePeriod, UsageReport,
    UsageReportBucket, UsageSplit,
};

/// Core's types that appear in this API's signatures, so callers (the cli, ffi) need only this crate.
pub mod types {
    pub use roci_core::activity::{
        ActivityAction, ActivityItem, ActivityKind, ActivityStage, ActivityStatus, ActivitySummary, ActivityView, Count,
    };
    pub use roci_core::conversation::ConversationState;
    pub use roci_core::events::Event;
    pub use roci_core::integrations::calendar::RecordAction;
    pub use roci_core::library::assets::NewAsset;
    pub use roci_core::library::gallery::{GalleryItem, GalleryKind, ImageFacts};
    pub use roci_core::memories::MemoryInput;
    pub use roci_core::routines::runs::{Run, RunStatus};
    pub use roci_core::routines::triggers::Trigger;
    pub use roci_core::routines::{Notify, Routine, RoutineContents, RoutineDraft, RoutineId, ToolGrant, ToolGrants};
    pub use roci_core::search::{
        DEFAULT_MODEL, KnowledgeShow, MatchReport, MatchStrength, SearchHit, SourceState, assess_match,
    };
    pub use roci_core::sessions::items::{ItemFilter, ItemKind};
    pub use roci_core::settings::default_models::{ChatTool, DefaultModelsChange};
    pub use roci_core::settings::general::GeneralChange;
    pub use roci_core::settings::providers::ProviderUpsertInput;
    pub use roci_core::settings::routines::{RoutineSettings, RoutineSettingsChange};
    pub use roci_core::transcription::dictation_session::{
        DictationEnding, DictationFailure, DictationIntent, DictationLevels, DictationSnapshot, DictationStart,
        DictationState,
    };
    pub use roci_core::{KeychainItem, Paths};
}

use events::OwnEvents;

/// What the app hands the backend at startup.
pub struct BackendConfig {
    pub paths: Paths,
    pub keychain: KeychainItem,
    pub app_name: String,
    /// The user's Application Support folder, where Hex keeps its files.
    pub hex_data_dir: PathBuf,
    pub apple_on_device: Option<Arc<dyn AppleOnDeviceModel>>,
    pub apple_speech: Option<Arc<dyn AppleSpeech>>,
    /// Sound both ways at once; None: no voice conversations.
    pub duplex_audio: Option<Arc<dyn DuplexAudio>>,
    pub document_reader: Option<Arc<dyn DocumentReader>>,
    pub calendar: Option<Arc<dyn CalendarSource>>,
    pub notes: Option<Arc<dyn NotesStore>>,
    pub notifier: Option<Arc<dyn Notifier>>,
    /// The user's home folder, where coding agents keep their configs.
    pub home_dir: PathBuf,
    /// The app binary coding agents launch with the `mcp` argument (docs/adr/0004); None: registrations are unavailable.
    pub mcp_command: Option<String>,
    /// The app's version, as the MCP client and server introduce themselves.
    pub app_version: String,
}

/// Which features run here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct Capabilities {
    /// Apple's on-device model (FoundationModels) for chat and summaries.
    pub apple_on_device_model: bool,
    /// Apple speech (SpeechAnalyzer) for transcription.
    pub apple_speech: bool,
    /// Voice conversations: sound both ways, with Roci taken out of the microphone.
    pub voice_conversation: bool,
    /// A paired device's microphone and speaker work through this backend: talking and dictating (docs/adr/0048).
    pub device_sound: bool,
    /// PDFs are read for search.
    pub document_reader: bool,
    /// Calendar events (reminders, call detection's calendar match).
    pub calendar: bool,
    /// System notifications.
    pub notifications: bool,
    /// Calls are detected (macOS, with notifications to offer them).
    pub call_detection: bool,
    /// The app ships llama-server: on-device models run in it; without it they run in this process.
    pub llama_server: bool,
    /// Search's local embedding model is downloaded (search matches meaning, not only words).
    pub local_embedding_model: bool,
    /// The system's audio can be recorded beside the microphone (macOS).
    pub system_audio: bool,
    /// MCP servers and coding-agent registrations.
    pub mcp: bool,
}

/// How long a model still loading or running may hold up quitting: a run in progress can't be stopped.
const QUIT_LIMIT: std::time::Duration = std::time::Duration::from_secs(3);

/// The backend: one per app run. Cheap to clone; every clone is the same backend.
#[derive(Clone)]
pub struct Backend {
    inner: Arc<Inner>,
}

pub(crate) struct Inner {
    pub(crate) app_name: String,
    pub(crate) hex_data_dir: PathBuf,
    pub(crate) events: Events,
    pub(crate) own_events: OwnEvents,
    pub(crate) store: Store,
    pub(crate) indexer: Indexer,
    pub(crate) models: Models,
    pub(crate) models_dev: ModelsDev,
    pub(crate) transcription: Transcription,
    pub(crate) meeting_live: MeetingLive,
    pub(crate) dictation: DictationSession,
    pub(crate) speech: Speech,
    pub(crate) engines: SpeechEngines,
    pub(crate) notifications: Arc<Notifications>,
    pub(crate) apple_on_device: Option<Arc<dyn AppleOnDeviceModel>>,
    pub(crate) apple_speech: Option<Arc<dyn AppleSpeech>>,
    pub(crate) duplex_audio: Option<Arc<dyn DuplexAudio>>,
    pub(crate) conversation: conversation::OpenConversation,
    pub(crate) device_writing: device_dictation::DeviceWriting,
    pub(crate) document_reader: bool,
    pub(crate) calendar: Option<Arc<dyn CalendarSource>>,
    /// Apple Notes, while the app can use it.
    pub(crate) notes: Option<NotesWriter>,
    pub(crate) hex_watch: HexWatch,
    pub(crate) hex_sync: hex::HexSync,
    pub(crate) notifier: bool,
    pub(crate) call_detection: bool,
    /// The step each meeting is running now, to cancel it.
    pub(crate) running: Mutex<HashMap<String, CancelToken>>,
    /// The servers the last scan of this device found (Settings › Providers).
    pub(crate) found_servers: Mutex<Vec<roci_ai::providers::openai_compatible::LocalServer>>,
    /// Chat replies still running (a reply's title and follow-ups run after it finishes), to stop at shutdown.
    pub(crate) replies: Mutex<Vec<chat::RunningReply>>,
    /// Held from reading a chat's saved messages to saving them changed, so no change is lost to another.
    pub(crate) chat_writes: tokio::sync::Mutex<()>,
    pub(crate) declined_memories: Arc<proposals::DeclinedMemories>,
    pub(crate) pasted_keys: proposals::PastedKeys,
    pub(crate) todo_reminders: Arc<meetings::TodoReminders>,
    pub(crate) mcp: mcp::McpParts,
    /// Imported meetings waiting for and running their pipeline (Settings › General › Imports).
    pub(crate) imports: ImportQueue,
    /// The recording's notices now (its dropped sources, the in-app question), kept by the recording check.
    pub(crate) recording_notices: recording_check::NoticeState,
    /// The live work the apps show (the activity popover, the menu bar).
    pub(crate) activity: activity::ActivityState,
    /// Calendar meeting reminders, while there is a calendar to read: held so they run as long as the backend.
    pub(crate) meeting_reminders: Option<Arc<meeting_reminders::MeetingReminders>>,
    pub(crate) routines: routines::worker::RoutineWorker,
}

impl std::fmt::Debug for Backend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Backend")
            .field("paths", self.inner.store.paths())
            .finish_non_exhaustive()
    }
}

impl Backend {
    /// Opens the database and starts everything that runs in the background. Call it inside a tokio runtime.
    pub async fn start(config: BackendConfig) -> ApiResult<Backend> {
        let BackendConfig {
            paths,
            keychain,
            app_name,
            hex_data_dir,
            apple_on_device,
            apple_speech,
            duplex_audio,
            document_reader,
            calendar,
            notes,
            notifier,
            home_dir,
            mcp_command,
            app_version,
        } = config;

        // Subscribed before the store opens, or the indexer misses `StoreOpened` and launch indexing never runs.
        let events = Events::new();
        let indexer_events = events.subscribe_events();
        let store = Store::open_store(paths.clone(), events.clone(), Secrets::new(keychain)).await?;
        // Before anything lists, loads or indexes a model.
        store
            .write_blocking(|conn| roci_core::models::apply_saved_model_directory(conn))
            .await?;
        store
            .write_blocking(|conn| roci_core::skills::write_app_skills(conn, roci_core::now_ms()))
            .await?;
        let models = Models::new(paths.clone(), events.clone());
        let indexer = roci_core::search::start_search(store.clone(), indexer_events, &models, document_reader.clone());

        // models.dev's catalog loads behind startup: model facts and prices use the seed until it is in.
        let models_dev = ModelsDev::new(&paths, events.clone());
        tokio::spawn({
            let models_dev = models_dev.clone();
            async move { models_dev.ensure_loaded().await }
        });

        let transcription = Transcription::default();
        let meeting_live = MeetingLive::new(events.clone());
        let dictation = DictationSession::new(store.clone());
        let voices = if paths.llama_server.is_some() {
            VoiceRunner::Server
        } else {
            VoiceRunner::InProcess(models.engine().clone())
        };
        let cloud_audio = Arc::new(CloudAudio {
            store: store.clone(),
            models_dev: models_dev.clone(),
        });
        let speech = Speech::new(
            Arc::new(paths.clone()),
            events.clone(),
            voices,
            Some(cloud_audio.clone()),
        );
        let engines = SpeechEngines {
            transcription: transcription.clone(),
            apple_speech: apple_speech.clone(),
            hex_data_dir: hex_data_dir.clone(),
            models_dev: models_dev.clone(),
            cloud: Some(cloud_audio),
        };
        models.watch_memory_pressure({
            let transcription = transcription.clone();
            move || transcription.release_idle_model()
        });

        let notifications = Arc::new(Notifications::new(notifier.clone(), events.clone()));
        let call_detection = cfg!(target_os = "macos") && notifier.is_some();
        if let Err(error) = notifications.reload_muted_kinds(&store).await {
            tracing::error!("muted notification kinds not read: {error}");
        }
        follow_notification_setting(&store, &notifications);
        notices::follow_notices(&store, &notifications);
        storage::follow_retention(&store);
        roci_core::transcription::follow_vocabulary(&store);
        engine::follow_engine_settings(&store);
        let imports = ImportQueue::new(1);
        imports.follow_settings(&store);

        let own_events = OwnEvents::new();
        let routines = routines::worker::RoutineWorker::default();
        let meeting_reminders = meeting_reminders::MeetingReminders::start(
            &store,
            calendar.clone(),
            &notifications,
            &own_events,
            routines.wake.clone(),
        );
        if call_detection {
            call_offers::follow_call_offers(
                &store,
                &notifications,
                &own_events,
                meeting_reminders.clone(),
                &app_name,
            );
            start_call_detection(&store, &notifications);
        }
        let todo_reminders = Arc::new(meetings::TodoReminders {
            store: store.clone(),
            notifications: notifications.clone(),
        });
        meetings::follow_todo_reminders(&todo_reminders);
        let notes = notes.map(|notes| NotesWriter::new(store.clone(), notes, app_name.clone()));
        if let Some(notes) = &notes {
            apple_notes::follow_meetings(&store, notes);
        }
        let mcp = mcp::start_mcp(mcp::McpStart {
            store: &store,
            indexer: &indexer,
            meeting_live: &meeting_live,
            events: &events,
            reminders: todo_reminders.clone(),
            app_name: &app_name,
            app_version: &app_version,
            home_dir,
            mcp_command,
        })?;
        let backend = Backend {
            inner: Arc::new(Inner {
                app_name,
                hex_data_dir,
                events,
                own_events,
                store,
                indexer,
                models,
                models_dev,
                transcription,
                meeting_live,
                dictation,
                speech,
                engines,
                notifications,
                apple_on_device,
                apple_speech,
                duplex_audio,
                conversation: conversation::OpenConversation::default(),
                device_writing: device_dictation::DeviceWriting::default(),
                document_reader: document_reader.is_some(),
                calendar,
                notes,
                hex_watch: HexWatch::default(),
                hex_sync: hex::HexSync::default(),
                notifier: notifier.is_some(),
                call_detection,
                running: Mutex::default(),
                replies: Mutex::default(),
                found_servers: Mutex::default(),
                chat_writes: tokio::sync::Mutex::default(),
                declined_memories: Arc::default(),
                pasted_keys: proposals::PastedKeys::default(),
                todo_reminders,
                mcp,
                imports,
                meeting_reminders,
                routines,
                recording_notices: recording_check::NoticeState::default(),
                activity: activity::ActivityState::default(),
            }),
        };
        hex::follow_hex(&backend);
        recording_check::follow_recording_check(&backend);
        activity::follow_activity(&backend);
        routines::worker::start_routines(&backend).await?;
        Ok(backend)
    }

    /// The backend behind a follower's weak handle, while it runs.
    pub(crate) fn upgrade(inner: &Weak<Inner>) -> Option<Self> {
        inner.upgrade().map(|inner| Self { inner })
    }

    /// Before the app quits: running meeting steps stop, llama-server and the MCP servers' processes end.
    /// False when a model was still at work: Metal's teardown aborts on its buffers, so the process must end without it.
    pub async fn shutdown(&self) -> bool {
        // The run at work goes on at the next launch.
        self.inner.routines.close();
        // A dictation in progress releases the microphone and keeps nothing.
        if let Some(id) = self.inner.dictation.get_current_dictation_id() {
            self.inner.dictation.cancel_dictation(&id);
        }
        self.inner.conversation.close().await;
        for (_, cancel) in self.inner.running.lock().drain() {
            cancel.cancel();
        }
        // Replies still running (their title and follow-ups use the reply's model) stop and end before models are freed.
        let replies = std::mem::take(&mut *self.inner.replies.lock());
        for reply in &replies {
            reply.cancel.cancel();
        }
        for reply in replies {
            if tokio::time::timeout(std::time::Duration::from_secs(10), reply.task)
                .await
                .is_err()
            {
                tracing::warn!("a chat reply didn't stop within 10 s of shutdown");
            }
        }
        self.inner.speech.stop_speech();
        self.inner.mcp.client.reap_processes();
        let stopped = tokio::task::spawn_blocking(|| {
            roci_core::models::llama_server::stop_server();
            #[cfg(target_os = "macos")]
            roci_core::recording::abandon_recording();
        })
        .await;
        if let Err(error) = stopped {
            tracing::error!("shutdown cleanup failed: {error}");
        }
        let freed = tokio::time::timeout(QUIT_LIMIT, self.free_models()).await;
        let is_free = matches!(freed, Ok(Ok(true)));
        if !is_free {
            tracing::warn!("a model was still at work at shutdown");
        }
        is_free
    }

    /// Frees the models loaded in this process; false when the speech model was busy.
    async fn free_models(&self) -> ApiResult<bool> {
        let is_free = self.inner.transcription.leave_gpu(QUIT_LIMIT).await?;
        let engine = self.inner.models.engine().clone();
        tokio::task::spawn_blocking(move || engine.free_all_models("shutdown"))
            .await
            .map_err(|error| ApiError::new("internal", error.to_string()))?;
        Ok(is_free)
    }

    /// The app came forward: reminders macOS refused go out if it allows them now, and Hex catches up when due.
    pub async fn note_app_active(&self) -> ApiResult<()> {
        let notifications = self.inner.notifications.clone();
        tokio::task::spawn_blocking(move || notifications.send_held_back())
            .await
            .map_err(roci_core::Error::from)?;
        self.sync_hex_if_due().await
    }

    /// Which features run here.
    pub fn capabilities(&self) -> Capabilities {
        let inner = &self.inner;
        let paths = inner.store.paths();
        let local_embedding_model = roci_core::models::catalog::find_search_embedder()
            .is_ok_and(|model| roci_core::models::storage::is_installed(paths, model));
        Capabilities {
            apple_on_device_model: inner.apple_on_device.is_some(),
            apple_speech: inner.apple_speech.is_some(),
            voice_conversation: inner.duplex_audio.is_some(),
            device_sound: true,
            document_reader: inner.document_reader,
            calendar: inner.calendar.is_some(),
            notifications: inner.notifier,
            call_detection: inner.call_detection,
            llama_server: paths.llama_server.as_ref().is_some_and(|path| path.exists()),
            local_embedding_model,
            system_audio: cfg!(target_os = "macos"),
            mcp: true,
        }
    }

    /// Every event from now on: core's and the API's own.
    pub fn subscribe_events(&self) -> EventStream {
        EventStream::new(self.inner.events.subscribe_events(), &self.inner.own_events)
    }

    pub(crate) fn store(&self) -> &Store {
        &self.inner.store
    }

    /// The saved settings (each value parsed) and providers, as the model registry reads them.
    pub(crate) async fn read_settings_and_providers(&self) -> roci_core::Result<(SettingValues, Vec<ModelProvider>)> {
        let settings = self.store().read_blocking(read_setting_values).await?;
        let providers = roci_core::settings::list_providers(self.store())
            .await?
            .iter()
            .map(ModelProvider::from_row)
            .collect();
        Ok((settings, providers))
    }

    /// `resolved`'s context window in tokens, None when it isn't known: the one lookup for replies, summaries and the ring.
    pub(crate) fn read_context_tokens(&self, resolved: &ResolvedModel, settings: &SettingValues) -> Option<u64> {
        let tuned = resolve_saved_tuning(&read_personalization(settings), &resolved.model_id);
        let catalog = self.inner.models_dev.get_catalog();
        find_context_tokens(
            resolved,
            &catalog,
            self.inner.apple_on_device.as_deref(),
            tuned.ctx_size,
        )
    }

    /// What a model that doesn't call an API runs on: Apple's model, llama-server, or the engine in this process.
    pub(crate) async fn build_runtimes(&self, resolved: &ResolvedModel) -> roci_core::Result<Runtimes> {
        let paths = self.store().paths().clone();
        let on_device = match get_provider_type(&resolved.provider) {
            ProviderType::OnDevice if paths.llama_server.is_some() => {
                let address =
                    tokio::task::spawn_blocking(move || roci_core::models::llama_server::get_server_address(&paths))
                        .await??;
                Some(OnDeviceRuntime::Server {
                    base_url: format!("{address}/v1"),
                })
            }
            ProviderType::OnDevice => Some(OnDeviceRuntime::InProcess {
                engine: self.inner.models.engine().clone(),
                tuning: make_engine_tuning(&read_personalization(&read_settings(self.store()).await?)),
            }),
            _ => None,
        };
        Ok(Runtimes {
            apple: self.inner.apple_on_device.clone(),
            on_device,
        })
    }
}

/// Starts call detection, then gives it its Notifications switch: one sent before it runs would be lost.
fn start_call_detection(store: &Store, notifications: &Arc<Notifications>) {
    if let Err(error) = roci_core::meetings::call_detection::start_call_detection(store) {
        tracing::error!("call detection not started: {error}");
        return;
    }
    let watched = Arc::downgrade(notifications);
    notifications.on_muted_changed(move || apply_call_detection_mute(&watched));
    apply_call_detection_mute(&Arc::downgrade(notifications));
}

/// The Notifications switch for detected calls reaches call detection, once Settings has given the switches.
fn apply_call_detection_mute(notifications: &Weak<Notifications>) {
    let Some(notifications) = notifications.upgrade() else {
        return;
    };
    if notifications.is_muted_known() {
        roci_core::meetings::call_detection::set_call_detection_muted(
            notifications.is_muted(NotificationKind::DetectedCalls.as_str()),
        );
    }
}

/// Reads the muted kinds again whenever Settings › Notifications is saved (and after missed events, in case it was).
fn follow_notification_setting(store: &Store, notifications: &Arc<Notifications>) {
    let mut events = store.events().subscribe_events();
    let store = store.clone();
    let notifications = Arc::downgrade(notifications);
    tokio::spawn(async move {
        loop {
            let reload = match events.recv().await {
                Ok(Event::SettingChanged { key }) => key == SettingKey::Notifications,
                Ok(_) => false,
                Err(RecvError::Lagged(_)) => true,
                Err(RecvError::Closed) => return,
            };
            if !reload {
                continue;
            }
            let Some(notifications) = notifications.upgrade() else {
                return;
            };
            if let Err(error) = notifications.reload_muted_kinds(&store).await {
                tracing::error!("muted notification kinds not read: {error}");
            }
        }
    });
}

#[cfg(test)]
pub(crate) mod testing {
    use std::cell::Cell;
    use std::path::Path;

    use roci_core::recording::permissions::{PermissionKind, PermissionState};

    use super::{Backend, BackendConfig};

    thread_local! {
        /// How every permission stands for this test's thread (the Mac's own answer can't be set from a test).
        static PERMISSIONS: Cell<PermissionState> = const { Cell::new(PermissionState::Ready) };
    }

    /// Every permission reads `state` on this test's thread.
    pub(crate) fn set_permissions(state: PermissionState) {
        PERMISSIONS.set(state);
    }

    /// The permission read Record and Dictate use in tests.
    pub(crate) fn read_permission(_kind: PermissionKind) -> PermissionState {
        PERMISSIONS.get()
    }

    /// Waits for a follower to apply a change (it runs on its own task).
    pub(crate) async fn eventually(check: impl Fn() -> bool) -> bool {
        for _ in 0..100 {
            if check() {
                return true;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        false
    }

    /// A backend on `dir` with none of the Apple frameworks, a Keychain item of its own.
    pub(crate) async fn start_test_backend(dir: &Path) -> Backend {
        let app_data = dir.join("app");
        std::fs::create_dir_all(&app_data).unwrap();
        let catalog = serde_json::json!({
            "fetchedAt": roci_core::now_ms(),
            "data": { "test": { "id": "test", "name": "Test", "models": {} } },
        });
        std::fs::write(app_data.join("models-dev.json"), catalog.to_string()).unwrap();
        let paths = roci_core::Paths {
            database: app_data.join("test.db"),
            resources: dir.join("resources"),
            logs: dir.join("logs"),
            downloads: dir.join("downloads"),
            llama_server: None,
            app_data,
        };
        Backend::start(BackendConfig {
            paths,
            keychain: roci_core::KeychainItem {
                service: "api-tests".into(),
                account: "api-tests".into(),
            },
            app_name: "TestApp".into(),
            hex_data_dir: dir.join("hex"),
            apple_on_device: None,
            apple_speech: None,
            duplex_audio: None,
            document_reader: None,
            calendar: None,
            notes: None,
            notifier: None,
            home_dir: dir.join("home"),
            mcp_command: None,
            app_version: "0.0.0".into(),
        })
        .await
        .unwrap()
    }
}
