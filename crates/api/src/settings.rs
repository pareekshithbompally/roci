//! Settings, storage, and the integrations the Mac app drives: notifications, the calendar, call detection and Hex.
//!
//! Each settings area is read as a typed value and changed by one typed change (`core::settings`); raw JSON text
//! (`list_settings`, `get_setting`, `set_setting`) is for the developer CLI only.

use std::collections::HashMap;

use roci_ai::providers::apple_on_device::{AppleAvailability, read_status};
use roci_ai::providers::fetch_provider_models;
use roci_ai::providers::openai_compatible::detect_local_servers;
use roci_core::integrations::apple_notes::{AppleNote, NoteHeadings, make_apple_note};
use roci_core::integrations::calendar::CalendarEvent;
use roci_core::integrations::hex::{self, HexStatus};
use roci_core::integrations::notifications::{NotificationStatus, Response};
use roci_core::integrations::reminders::{self, FoundReminder, ReminderWrite, RemindersPlan};
use roci_core::meetings::call_detection;
use roci_core::meetings::call_links::fill_call_links;
use roci_core::models::facts::Catalog;
use roci_core::models::registry::ModelProvider;
use roci_core::models::registry::SavedModel;
use roci_core::models::registry::defaults::{
    OnDeviceSet, SetupDefaults, add_default_models, find_defaults, find_offered_defaults, get_on_device_set,
    get_provider_defaults, is_apple_speech, is_defaults_in_use, list_job_models, make_default_settings,
    make_speech_settings,
};
use roci_core::models::registry::keys::ModelRef;
use roci_core::models::registry::report::ListedModel;
use roci_core::models::registry::sources::{
    APPLE_INTELLIGENCE_PROVIDER, ON_DEVICE_PROVIDER, ProviderKind, get_provider_kind, get_provider_title,
    is_default_set_server, is_local_provider, needs_api_key, read_provider_credentials,
};
use roci_core::models::status::ModelStatus;
use roci_core::settings::default_models::{
    DefaultModels, DefaultModelsChange, ModelChoiceJob, list_patches, read_default_models,
};
use roci_core::settings::general::{GeneralChange, GeneralSettings, read_general};
use roci_core::settings::integrations::{IntegrationChange, IntegrationKind, IntegrationSetting, read_integration};
use roci_core::settings::notification_prefs::{
    MEETING_LEAD_MINUTES_OPTIONS, NotificationKind, NotificationPrefs, NotificationsChange, read_notification_prefs,
};
use roci_core::settings::values::{self, SettingsEntry, SettingsSetInput};
use roci_core::settings::{self as core_settings, read_settings, update_settings};
use roci_core::store::retention::{PurgeResult, purge_storage};
use roci_core::store::usage::{StorageUsage, get_storage_usage};

use crate::events::ApiEvent;
use crate::{ApiError, ApiResult, Backend, Capabilities};

/// Where a set's models run, in the screen's order: a cloud provider, a server running here, this Mac's own models.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SetGroup {
    Cloud,
    Local,
    OnDevice,
}

/// A set of default models the user can apply in one step (Default Models › Set up).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultSetRow {
    pub provider: String,
    /// The provider's name; this device's sets are worded by the app from `set`.
    pub title: String,
    pub set: Option<OnDeviceSet>,
    pub group: SetGroup,
    /// A cloud provider with no API key yet: its set is offered once one is added.
    pub needs_key: bool,
    /// The settings hold it now.
    pub in_use: bool,
    /// One of this device's models in it isn't downloaded yet.
    pub needs_download: bool,
    /// The models it holds, by name; None: the job has none in it.
    pub chat: Option<String>,
    pub transcription: Option<String>,
    pub read_aloud: Option<String>,
    pub images: Option<String>,
}

/// The jobs a set's page lists, in order; summaries follow chat.
const SET_JOBS: [ModelChoiceJob; 4] = [
    ModelChoiceJob::Chat,
    ModelChoiceJob::Transcription,
    ModelChoiceJob::ReadAloud,
    ModelChoiceJob::Image,
];

/// A set's page: each job's model, the default the provider no longer lists, and the provider's own models that can do
/// the job (a cloud provider's live list; none for this Mac's sets).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultSetReview {
    pub jobs: Vec<JobReview>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobReview {
    pub job: ModelChoiceJob,
    /// The model's id and name; None: the set has none for the job.
    pub model: Option<String>,
    pub name: Option<String>,
    /// The default's id when the provider no longer lists it.
    pub gone: Option<String>,
    pub options: Vec<JobOption>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobOption {
    pub id: String,
    pub name: String,
}

/// The user's pick for one job of a set, in place of its default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobChoice {
    pub job: ModelChoiceJob,
    pub model: String,
}

/// A model's name as the user knows it: this device's model's, Apple's, models.dev's, the saved one, else its id.
fn name_model(model: &ModelRef, local: &[ModelStatus], providers: &[ModelProvider], catalog: &Catalog) -> String {
    if let Some(local) = local.iter().find(|m| m.id == model.model) {
        return local.name.to_string();
    }
    if is_apple_speech(Some(model)) {
        return "Apple Speech".into();
    }
    if model.provider == APPLE_INTELLIGENCE_PROVIDER {
        return "Apple Intelligence".into();
    }
    catalog
        .get_catalog_name(&model.provider, &model.model)
        .or_else(|| {
            providers
                .iter()
                .find(|p| p.provider == model.provider)
                .and_then(|p| p.models.iter().find(|m| m.id == model.model))
                .and_then(|m| m.display_name.clone())
        })
        .unwrap_or_else(|| model.model.clone())
}

/// Whether `provider`'s set is a cloud provider's (fetched live), not a server's, this device's or Apple's.
fn is_cloud_set(provider: &str, set: Option<OnDeviceSet>) -> bool {
    set.is_none() && get_provider_kind(provider) == ProviderKind::Cloud
}

/// A saved model as a listed one, with what its list last reported.
fn to_listed(model: &SavedModel) -> ListedModel {
    ListedModel {
        report: model.reported.clone().unwrap_or_default(),
        ..ListedModel::new(&model.id)
    }
}

/// Settings › Notifications: the switches, the kinds this device offers in their order, and the lead times offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationSettings {
    pub prefs: NotificationPrefs,
    pub kinds: Vec<NotificationKindOffer>,
    pub meeting_lead_minutes_options: Vec<u32>,
}

/// A kind of notification, and whether this device can send it (a kind it can't is not shown).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotificationKindOffer {
    pub kind: NotificationKind,
    pub available: bool,
}

/// Whether this device sends `kind`: meeting reminders need a calendar, detected calls call detection, model downloads
/// the on-device engine.
fn is_kind_available(kind: NotificationKind, capabilities: &Capabilities) -> bool {
    match kind {
        NotificationKind::MeetingReminders => capabilities.calendar,
        NotificationKind::DetectedCalls => capabilities.call_detection,
        NotificationKind::ModelDownloads => capabilities.llama_server,
        NotificationKind::RecordingReady
        | NotificationKind::HexImports
        | NotificationKind::ChatReplies
        | NotificationKind::TodoReminders
        | NotificationKind::Dictations => true,
    }
}

impl Backend {
    /// Settings › General.
    pub async fn get_general(&self) -> ApiResult<GeneralSettings> {
        Ok(read_general(&read_settings(self.store()).await?))
    }

    pub async fn update_general(&self, change: GeneralChange) -> ApiResult<()> {
        Ok(core_settings::update_general(self.store(), change).await?)
    }

    /// Settings › Default Models.
    pub async fn get_default_models(&self) -> ApiResult<DefaultModels> {
        let settings = read_settings(self.store()).await?;
        let mut models = read_default_models(&settings);
        models.read_aloud = self.read_read_aloud_from(&settings).await?.0;
        Ok(models)
    }

    pub async fn update_default_models(&self, change: DefaultModelsChange) -> ApiResult<()> {
        Ok(core_settings::update_default_models(self.store(), change).await?)
    }

    /// Settings › Default Models › Provider defaults: each set the user can apply, in order (saved providers that are
    /// on and have a set, this device's sets, Apple Intelligence when it can run), with the models it holds and whether
    /// the settings hold it now.
    pub async fn list_default_sets(&self) -> ApiResult<Vec<DefaultSetRow>> {
        let (settings, providers) = self.read_settings_and_providers().await?;
        let local = self.inner.models.list_models().await?;
        let catalog = self.inner.models_dev.get_catalog();
        let has_apple_speech = self.inner.apple_speech.is_some();
        let name_of = |model: &ModelRef| name_model(model, &local, &providers, &catalog);
        // The standard servers set up here that answer now; any other server is picked under Pick your own.
        let servers: Vec<ModelProvider> = providers
            .iter()
            .filter(|p| p.active && is_local_provider(&p.provider) && is_default_set_server(p))
            .cloned()
            .collect();
        let running: Vec<String> = detect_local_servers(&servers, false)
            .await
            .into_iter()
            .filter(|server| server.running)
            .map(|server| server.id)
            .collect();
        let make_row = |provider: &str, set: Option<OnDeviceSet>, saved: &[ListedModel], needs_key: bool| {
            let own = set.map(get_on_device_set);
            let cloud = is_cloud_set(provider, set);
            let mut defaults = find_offered_defaults(&catalog, provider, saved, has_apple_speech, own.as_ref());
            if cloud {
                defaults.adopt_saved(provider, &settings);
            }
            let missing = set.is_some()
                && defaults
                    .list_models()
                    .any(|m| local.iter().any(|l| l.id == m.model && !l.installed));
            DefaultSetRow {
                provider: provider.to_string(),
                title: get_provider_title(provider, &providers),
                set,
                group: if cloud {
                    SetGroup::Cloud
                } else if is_local_provider(provider) {
                    SetGroup::Local
                } else {
                    SetGroup::OnDevice
                },
                needs_key,
                in_use: is_defaults_in_use(&settings, &defaults),
                needs_download: missing,
                chat: defaults.chat.as_ref().map(name_of),
                transcription: defaults.transcription.as_ref().map(name_of),
                read_aloud: defaults.read_aloud.as_ref().map(name_of),
                images: defaults.images.as_ref().map(name_of),
            }
        };
        let mut rows = Vec::new();
        for provider in providers.iter().filter(|p| p.active) {
            let offered = if is_local_provider(&provider.provider) {
                running.contains(&provider.provider)
            } else {
                provider.provider != ON_DEVICE_PROVIDER && get_provider_defaults(&provider.provider).is_some()
            };
            if !offered {
                continue;
            }
            let needs_key = needs_api_key(&provider.provider) && read_provider_credentials(provider).0.is_empty();
            let saved: Vec<ListedModel> = provider.models.iter().map(to_listed).collect();
            rows.push(make_row(&provider.provider, None, &saved, needs_key));
        }
        if self.capabilities().llama_server {
            for set in [OnDeviceSet::Western, OnDeviceSet::Indic] {
                rows.push(make_row(ON_DEVICE_PROVIDER, Some(set), &[], false));
            }
        }
        if read_status(self.inner.apple_on_device.as_deref()).availability == AppleAvailability::Available {
            rows.push(make_row(APPLE_INTELLIGENCE_PROVIDER, None, &[], false));
        }
        // Cloud, local servers, this Mac; within each, the ones ready to use before those waiting on a key.
        rows.sort_by_key(|row| (row.group, row.needs_key));
        Ok(rows)
    }

    /// `provider`'s set (this device's `set`, where it has several) and the models it can use: a cloud provider's from
    /// its live list (unreachable: `network`), with the defaults it no longer lists.
    async fn find_set(
        &self,
        provider: &str,
        set: Option<OnDeviceSet>,
    ) -> ApiResult<(SetupDefaults, Vec<ListedModel>, Vec<ModelProvider>)> {
        let (_, providers) = self.read_settings_and_providers().await?;
        let saved_row = providers.iter().find(|p| p.provider == provider);
        let saved: Vec<ListedModel> = saved_row
            .map(|p| p.models.iter().map(to_listed).collect())
            .unwrap_or_default();
        let is_cloud = saved_row.is_some() && is_cloud_set(provider, set);
        let listed = match saved_row.filter(|_| is_cloud) {
            Some(row) => fetch_provider_models(row).await?,
            None => saved.clone(),
        };
        let own = set.map(get_on_device_set);
        let catalog = self.inner.models_dev.get_catalog();
        let has_apple_speech = self.inner.apple_speech.is_some();
        let defaults = if is_cloud {
            find_defaults(&catalog, provider, &listed, has_apple_speech, own.as_ref())
        } else {
            find_offered_defaults(&catalog, provider, &saved, has_apple_speech, own.as_ref())
        };
        let listed = if is_cloud { listed } else { Vec::new() };
        Ok((defaults, listed, providers))
    }

    /// A set's page: each job's model, a default gone from the provider, and the provider's own models for the job.
    pub async fn review_default_set(&self, provider: String, set: Option<OnDeviceSet>) -> ApiResult<DefaultSetReview> {
        let (defaults, listed, providers) = self.find_set(&provider, set).await?;
        let local = self.inner.models.list_models().await?;
        let catalog = self.inner.models_dev.get_catalog();
        let name_of = |model: &ModelRef| name_model(model, &local, &providers, &catalog);
        let jobs = SET_JOBS
            .into_iter()
            .map(|job| JobReview {
                job,
                model: defaults.get(job).map(|m| m.model.clone()),
                name: defaults.get(job).map(name_of),
                gone: defaults.gone.iter().find(|g| g.job == job).map(|g| g.model.clone()),
                options: list_job_models(&catalog, &provider, &listed, job)
                    .into_iter()
                    .map(|id| JobOption {
                        id: id.to_string(),
                        name: name_of(&ModelRef::new(&provider, id)),
                    })
                    .collect(),
            })
            .collect();
        Ok(DefaultSetReview { jobs })
    }

    /// Makes `provider`'s set the default for every job, in one change: chat and summaries, speech, read aloud and
    /// images, each `choices` pick in place of its default. A cloud provider is asked for its models first (unreachable:
    /// `network`; no chat model: `not_found`; nothing changes); it is turned on with the set's models added. This
    /// device's models not yet downloaded start downloading.
    pub async fn apply_default_set(
        &self,
        provider: String,
        set: Option<OnDeviceSet>,
        choices: Vec<JobChoice>,
    ) -> ApiResult<()> {
        let (mut defaults, listed, providers) = self.find_set(&provider, set).await?;
        let catalog = self.inner.models_dev.get_catalog();
        for choice in choices {
            let offered = choice.job != ModelChoiceJob::Summary
                && list_job_models(&catalog, &provider, &listed, choice.job).contains(&choice.model.as_str());
            if !offered {
                return Err(ApiError::new(
                    "invalid_input",
                    format!("{provider} doesn't offer {} for that job", choice.model),
                ));
            }
            defaults.choose(choice.job, ModelRef::new(&provider, &choice.model));
        }
        let saved_row = providers.iter().find(|p| p.provider == provider);
        if defaults.chat.is_none() {
            return Err(ApiError::new(
                "not_found",
                format!("{provider} offers no default chat model"),
            ));
        }
        if saved_row.is_some() {
            let defaults = defaults.clone();
            let id = provider.clone();
            core_settings::edit_provider(self.store(), provider.clone(), move |row| {
                row.active = true;
                let models = add_default_models(&row.read_models(), &defaults, &id, &listed);
                row.set_models(&models)
            })
            .await?;
        }
        let mut values = make_default_settings(&defaults);
        values.extend(make_speech_settings(defaults.transcription.as_ref()));
        update_settings(self.store(), move |_| list_patches(values)).await?;
        if set.is_some() {
            let local = self.inner.models.list_models().await?;
            for model in defaults.list_models() {
                if local
                    .iter()
                    .any(|l| l.id == model.model && !l.installed && !l.downloading)
                {
                    self.start_model_download(model.model.clone())?;
                }
            }
        }
        Ok(())
    }

    /// Settings › Notifications.
    pub async fn get_notifications(&self) -> ApiResult<NotificationSettings> {
        let prefs = read_notification_prefs(&read_settings(self.store()).await?);
        let capabilities = self.capabilities();
        Ok(NotificationSettings {
            prefs,
            kinds: NotificationKind::ALL
                .into_iter()
                .map(|kind| NotificationKindOffer {
                    kind,
                    available: is_kind_available(kind, &capabilities),
                })
                .collect(),
            meeting_lead_minutes_options: MEETING_LEAD_MINUTES_OPTIONS.to_vec(),
        })
    }

    pub async fn update_notifications(&self, change: NotificationsChange) -> ApiResult<()> {
        Ok(core_settings::update_notifications(self.store(), change).await?)
    }

    /// An integration's switch and the fields it carries.
    pub async fn get_integration(&self, kind: IntegrationKind) -> ApiResult<IntegrationSetting> {
        Ok(read_integration(&read_settings(self.store()).await?, kind))
    }

    pub async fn update_integration(&self, kind: IntegrationKind, change: IntegrationChange) -> ApiResult<()> {
        Ok(core_settings::update_integration(self.store(), kind, change).await?)
    }

    /// One Reminders sync of `found` (the list as the Mac app read it); `scheme` tags each reminder with its to-do.
    pub async fn sync_reminders(
        &self,
        found: Vec<FoundReminder>,
        scheme: String,
        pull_only: bool,
    ) -> ApiResult<Option<RemindersPlan>> {
        let setting = self.get_integration(IntegrationKind::Reminders).await?;
        Ok(reminders::sync_reminders(self.store(), &setting, found, &scheme, pull_only).await?)
    }

    /// The reminder writes the app saved: their to-dos count as synced, as written.
    pub async fn confirm_reminders_written(&self, written: Vec<ReminderWrite>) -> ApiResult<()> {
        Ok(reminders::confirm_reminders_written(self.store(), written).await?)
    }

    /// The to-dos the Mac app had marked as sent to Reminders (its old state), handed over once.
    pub async fn import_reminders_sent(&self, todo_ids: Vec<String>) -> ApiResult<()> {
        Ok(reminders::import_sent_todos(self.store(), todo_ids).await?)
    }

    /// The Apple Notes note for a saved meeting, when the Notes switch exports it (on, and the meeting created after it
    /// went on); the Mac app writes it.
    pub async fn make_apple_note(&self, meeting_id: String, headings: NoteHeadings) -> ApiResult<Option<AppleNote>> {
        let setting = self.get_integration(IntegrationKind::AppleNotes).await?;
        if !setting.enabled {
            return Ok(None);
        }
        let meeting = self.get_meeting(meeting_id).await?;
        Ok(make_apple_note(&meeting, &setting, &self.inner.app_name, &headings))
    }
}

impl Backend {
    /// Every saved setting, its value as JSON text (the developer CLI).
    pub async fn list_settings(&self) -> ApiResult<Vec<SettingsEntry>> {
        Ok(self.store().read_blocking(values::list_settings).await?)
    }

    /// A setting's value as JSON text (the developer CLI).
    pub async fn get_setting(&self, key: String) -> ApiResult<Option<String>> {
        Ok(self
            .store()
            .read_blocking(move |conn| values::get_setting(conn, &key))
            .await?)
    }

    /// Saves a setting's raw JSON text and announces it (`SettingChanged`): the developer CLI only.
    pub async fn set_setting(&self, key: String, value: String) -> ApiResult<()> {
        Ok(roci_core::settings::set_setting(self.store(), SettingsSetInput { key, value }).await?)
    }

    /// What the app keeps on disk, by kind.
    pub async fn get_storage_usage(&self) -> ApiResult<StorageUsage> {
        Ok(get_storage_usage(self.store()).await?)
    }

    /// Deletes what is older than each class's days (Settings › Storage).
    pub async fn purge_storage(&self, keep_days: HashMap<String, u32>) -> ApiResult<PurgeResult> {
        Ok(purge_storage(self.store(), keep_days).await?)
    }
}

// ── Notifications ──

impl Backend {
    pub fn get_notification_status(&self) -> NotificationStatus {
        self.inner.notifications.get_status()
    }

    /// Raises the system prompt when undecided; blocks until it's answered.
    pub async fn request_notification_permission(&self) -> ApiResult<NotificationStatus> {
        let notifications = self.inner.notifications.clone();
        Ok(tokio::task::spawn_blocking(move || notifications.request_permission())
            .await
            .map_err(roci_core::Error::from)??)
    }

    /// The user answered a notification (the Mac app calls this): it reaches its handlers and goes out as
    /// `NotificationAnswered`.
    pub fn answer_notification(&self, response: Response) {
        self.inner.notifications.receive_response(&response);
    }
}

// ── Calendar and call detection ──

impl Backend {
    /// Calendar events between two Unix-ms times, each with its video-call link filled in.
    pub async fn list_calendar_events(&self, start_at: i64, end_at: i64) -> ApiResult<Vec<CalendarEvent>> {
        let calendar = self
            .inner
            .calendar
            .clone()
            .ok_or_else(|| ApiError::unavailable("no calendar on this device"))?;
        let events = tokio::task::spawn_blocking(move || calendar.list_events(start_at, end_at))
            .await
            .map_err(roci_core::Error::from)??;
        Ok(fill_call_links(events))
    }

    /// The calendar's events changed (EventKit's change notification, in the Mac app): `CalendarChanged` goes out so
    /// whatever shows or schedules from them reads them again.
    pub fn report_calendar_changed(&self) {
        self.inner.own_events.send_event(ApiEvent::CalendarChanged);
    }

    /// A calendar reminder was answered: its call (one of `keys`) isn't offered again before `until_ms`.
    pub fn snooze_calendar_call(&self, keys: Vec<String>, until_ms: i64) {
        call_detection::snooze_calendar_call(keys, until_ms);
    }

    /// Mutes or unmutes call detection directly (it also follows Settings › Notifications' detected-calls switch).
    pub fn set_call_detection_muted(&self, muted: bool) {
        call_detection::set_call_detection_muted(muted);
    }
}

// ── Hex ──

impl Backend {
    /// Whether Hex is running, and its models.
    pub async fn get_hex_status(&self) -> ApiResult<HexStatus> {
        Ok(hex::get_hex_status(&self.inner.hex_data_dir).await?)
    }
}

#[cfg(test)]
mod tests {
    use roci_core::recording::CaptureSource;
    use roci_core::settings::default_models::ReadAloudEngine;
    use roci_core::settings::general::Transcribe;

    use super::*;
    use crate::testing::{eventually, start_test_backend};

    // T1: the transcribe choice or capture source never reaches a new recording.
    #[tokio::test]
    async fn the_transcribe_choice_and_capture_source_reach_recording() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_test_backend(dir.path()).await;
        let plan = backend.read_recording_plan(None).await.unwrap();
        assert_eq!(plan.source, CaptureSource::SystemAndMicrophone);
        assert_eq!(plan.transcribe, Transcribe::Manual);

        backend
            .update_general(GeneralChange::SetTranscribe(Transcribe::Live))
            .await
            .unwrap();
        backend
            .update_general(GeneralChange::SetCaptureSource(CaptureSource::Microphone))
            .await
            .unwrap();
        let plan = backend.read_recording_plan(None).await.unwrap();
        assert!(plan.transcribe.is_live() && plan.transcribe.transcribes_on_stop());
        assert_eq!(plan.source, CaptureSource::Microphone);
        // The caller's source wins over the setting's.
        let plan = backend.read_recording_plan(Some(CaptureSource::System)).await.unwrap();
        assert_eq!(plan.source, CaptureSource::System);

        backend
            .update_general(GeneralChange::SetTranscribe(Transcribe::After))
            .await
            .unwrap();
        let plan = backend.read_recording_plan(None).await.unwrap();
        assert!(!plan.transcribe.is_live() && plan.transcribe.transcribes_on_stop());
        assert_eq!(backend.get_general().await.unwrap().transcribe, Transcribe::After);
    }

    // T2: Imports at once is saved but the queue keeps its old limit.
    #[tokio::test]
    async fn imports_at_once_reaches_the_import_queue() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_test_backend(dir.path()).await;
        let imports = backend.inner.imports.clone();
        assert!(eventually(|| imports.get_limit() == 1).await);
        backend
            .update_general(GeneralChange::SetImportsAtOnce(3))
            .await
            .unwrap();
        assert!(eventually(|| imports.get_limit() == 3).await);
        assert_eq!(backend.get_general().await.unwrap().imports_at_once(), 3);
        backend
            .update_general(GeneralChange::SetImportsAtOnce(1))
            .await
            .unwrap();
        assert!(eventually(|| imports.get_limit() == 1).await);
    }

    // T3: a switched-off notification kind still posts.
    #[tokio::test]
    async fn a_muted_kind_reaches_the_notifications() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_test_backend(dir.path()).await;
        let notifications = backend.inner.notifications.clone();
        assert!(!notifications.is_muted(NotificationKind::RecordingReady.as_str()));
        backend
            .update_notifications(NotificationsChange::SetKind {
                kind: NotificationKind::RecordingReady,
                on: false,
            })
            .await
            .unwrap();
        assert!(eventually(|| notifications.is_muted(NotificationKind::RecordingReady.as_str())).await);
        let settings = backend.get_notifications().await.unwrap();
        assert!(!settings.prefs.recording_ready);
        assert_eq!(settings.meeting_lead_minutes_options, vec![1, 2, 5, 10]);
        // No calendar and no call detection here: those kinds aren't offered; the rest are, in order.
        let offered: Vec<(NotificationKind, bool)> = settings.kinds.iter().map(|k| (k.kind, k.available)).collect();
        assert_eq!(offered[0], (NotificationKind::MeetingReminders, false));
        assert_eq!(offered[1], (NotificationKind::DetectedCalls, false));
        assert_eq!(offered[2], (NotificationKind::RecordingReady, true));
        assert_eq!(offered.len(), NotificationKind::ALL.len());
    }

    // T4: a chosen model folder isn't saved or isn't announced.
    #[tokio::test]
    async fn the_model_directory_is_saved_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_test_backend(dir.path()).await;
        assert_eq!(backend.get_model_directory().await.unwrap(), None);
        let folder = dir.path().join("my-models").to_string_lossy().into_owned();
        let set = backend.set_model_directory(Some(folder.clone())).await;
        // The directory in use is process-wide: back to the app's own before anything else can fail.
        let reset = backend.set_model_directory(None).await;
        set.unwrap();
        reset.unwrap();
        let mut events = backend.store().events().subscribe_events();
        backend.set_model_directory(Some(folder.clone())).await.unwrap();
        let saved = backend.get_model_directory().await;
        backend.set_model_directory(None).await.unwrap();
        assert_eq!(saved.unwrap(), Some(folder));
        assert_eq!(
            events.try_recv().unwrap(),
            roci_core::events::Event::SettingChanged {
                key: roci_core::settings::SettingKey::ModelDirectory
            }
        );
        assert_eq!(backend.get_model_directory().await.unwrap(), None);
    }

    // T5: the read-aloud engine or voice chosen isn't what speech uses.
    #[tokio::test]
    async fn the_read_aloud_choice_reaches_speech() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_test_backend(dir.path()).await;
        assert_eq!(
            backend.read_read_aloud().await.unwrap().engine,
            ReadAloudEngine::SystemVoices
        );
        let soprano = ReadAloudEngine::Model { id: "soprano".into() };
        backend
            .update_default_models(DefaultModelsChange::SetReadAloudEngine(soprano.clone()))
            .await
            .unwrap();
        backend
            .update_default_models(DefaultModelsChange::SetReadAloudVoice(Some("tara".into())))
            .await
            .unwrap();
        let read = backend.read_read_aloud().await.unwrap();
        assert_eq!(read.engine, soprano);
        assert_eq!(read.voice.as_deref(), Some("tara"));
    }

    // T6: applying a default set misses a job or wipes fields of the keys it touches.
    #[tokio::test]
    async fn a_default_set_is_applied_in_one_change_keeping_unknown_fields() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_test_backend(dir.path()).await;
        backend
            .set_setting(
                "appleIntelligenceIntegration".into(),
                r#"{"enabled":false,"zzUnknown":1}"#.into(),
            )
            .await
            .unwrap();
        backend.apply_default_set("gemini".into(), None, vec![]).await.unwrap();
        let models = backend.get_default_models().await.unwrap();
        assert_eq!(models.chat_model, "gemini::gemini-4-hydrogen");
        assert_eq!(models.analyze_model, "gemini::gemini-4-hydrogen");
        assert_eq!(
            models.image,
            Some(roci_core::models::registry::keys::ModelRef::new(
                "gemini",
                "gemini-3.1-flash-lite-image"
            ))
        );
        let saved = backend
            .get_setting("appleIntelligenceIntegration".into())
            .await
            .unwrap();
        assert!(saved.unwrap().contains("zzUnknown"));
        assert!(
            backend
                .apply_default_set("no-such-provider".into(), None, vec![])
                .await
                .is_err()
        );
    }
}
