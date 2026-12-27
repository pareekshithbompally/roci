//! Dictating on this device, with or without its computer: core's own models, engine and session, over a small database.

use std::path::PathBuf;
use std::sync::Arc;

use roci_core::events::{Event as CoreEvent, Events};
use roci_core::models::catalog::{PHONE_SPEECH_MODELS, find_model};
use roci_core::models::registry::SettingValues;
use roci_core::models::registry::keys::ModelRef;
use roci_core::models::registry::sources::ON_DEVICE_PROVIDER;
use roci_core::models::status::ModelStatus;
use roci_core::models::{ModelId, Models, ModelsDev, gpu, set_idle_minutes};
use roci_core::recording::permissions::{PermissionKind as Permission, find_missing_permission, get_permission_state};
use roci_core::secrets::Secrets;
use roci_core::settings::default_models::DefaultModelsChange;
use roci_core::settings::keys::SettingKey;
use roci_core::settings::patch::Patch;
use roci_core::settings::personalization::{
    Personalization, RecognitionBoost as CoreBoost, SpeechScript as CoreScript, VocabularyEntry, read_personalization,
};
use roci_core::settings::values::read_setting_values;
use roci_core::settings::{update_default_models, update_settings};
use roci_core::store::Store;
use roci_core::transcription::adapters::SpeechEngines;
use roci_core::transcription::apple;
use roci_core::transcription::catalog::{APPLE_SPEECH_MODEL, APPLE_SPEECH_PROVIDER, read_speech_selection};
use roci_core::transcription::dictation_session::{DictationSession, OpenOutside};
use roci_core::transcription::dictations::{
    DictationId, create_dictation, delete_dictation, list_waiting_dictations, mark_waiting_dictations,
};
use roci_core::transcription::language::{change_spoken, find_language_hint};
use roci_core::transcription::mic_session::{MINUTES, read_mic_minutes};
use roci_core::transcription::{Transcription, follow_vocabulary};
use roci_core::{Error, KeychainItem, Paths};
use roci_wire::*;
use tokio::sync::{Mutex, broadcast, watch};

use crate::apple_model::AppleModel;
use crate::error::convert_core_error;

/// Minutes an unused model stays in a phone's memory.
const IDLE_MINUTES: u64 = 1;

/// Where this device keeps its dictations and models, and the files shipped with the app.
#[derive(Clone, uniffi::Record)]
pub struct DeviceSpeechConfig {
    pub folder: String,
    pub resources: String,
}

/// Where a speech model stands on this device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum SpeechModelState {
    Missing,
    /// Part of it is here; the download continues from there.
    Partial,
    Downloading,
    Ready,
}

/// A speech model this device can run.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct DeviceSpeechModel {
    pub id: String,
    pub name: String,
    pub maker: String,
    pub bytes: u64,
    pub state: SpeechModelState,
    /// Dictations are written by it.
    pub is_chosen: bool,
    /// The languages it knows, those the user speaks marked.
    pub languages: Vec<DeviceLanguage>,
    /// It must be told which languages are spoken.
    pub needs_languages: bool,
    /// Apple's model, which iOS keeps: the one language it writes. None for a model of this app's own.
    pub built_in_language: Option<String>,
    /// How it writes English words among others, for a model that can do both.
    pub script: Option<SpeechScript>,
}

impl DeviceSpeechModel {
    /// Chosen, and here or on its way.
    fn is_in_use(&self) -> bool {
        self.is_chosen && self.state != SpeechModelState::Missing
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DeviceLanguage {
    pub code: String,
    pub is_spoken: bool,
}

/// A dictation its computer hasn't got yet.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct WaitingDictation {
    pub dictation: SpokenDictation,
    /// The key of the computer it is for; None: the one open now.
    pub computer: Option<String>,
}

/// How long the microphone is kept open between dictations, in minutes.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MicMinutes {
    pub chosen: u32,
    pub choices: Vec<u32>,
}

/// The microphone session: open until `ends_at` (Unix ms), or closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct MicSessionState {
    pub ends_at: Option<i64>,
}

/// This device's own speech to text.
#[derive(uniffi::Object)]
pub struct DeviceSpeech {
    store: Store,
    models: Models,
    apple: AppleModel,
    engines: SpeechEngines,
    session: DictationSession,
}

impl DeviceSpeech {
    pub(crate) fn subscribe_core_events(&self) -> broadcast::Receiver<CoreEvent> {
        self.store.events().subscribe_events()
    }

    /// Keeps a dictation on this device until the computer has it.
    pub async fn keep_dictation(&self, dictation: SpokenDictation) -> Result<(), ApiError> {
        let kept = self
            .store
            .write_blocking(move |conn| create_dictation(conn, &dictation.into()));
        kept.await.map(drop).map_err(convert_core_error)
    }

    /// What the open computer, `computer`, hasn't got yet, the oldest first.
    pub(crate) async fn list_waiting_for(&self, computer: &str) -> Result<Vec<SpokenDictation>, ApiError> {
        let waiting = self.list_waiting_dictations().await?.into_iter().rev();
        let is_its = |waiting: &WaitingDictation| waiting.computer.as_deref().is_none_or(|key| key == computer);
        Ok(waiting.filter(is_its).map(|waiting| waiting.dictation).collect())
    }

    /// Marks what waits for the open computer as `computer`'s, which is being left.
    pub(crate) async fn mark_waiting(&self, computer: String) -> Result<(), ApiError> {
        let marked = self
            .store
            .write_blocking(move |conn| mark_waiting_dictations(conn, &computer));
        marked.await.map_err(convert_core_error)
    }

    /// Starts a dictation, once the microphone may be used: written by `outside` while it can, else by the chosen model.
    pub(crate) async fn start_written(&self, outside: Option<OpenOutside>) -> Result<DictationStart, ApiError> {
        if let Some((kind, state)) = find_missing_microphone() {
            return Ok(DictationStart::MissingPermission { kind, state });
        }
        let started = match outside {
            Some(outside) => self.session.start_outside_dictation(&self.engines, outside).await,
            None => self.session.start_chosen_dictation(&self.engines).await,
        };
        let id = started.map_err(convert_core_error)?.0;
        Ok(DictationStart::Started { id })
    }

    /// Leaves the microphone and the memory to a conversation.
    pub(crate) fn make_way(&self) {
        self.end_mic_session();
        self.engines.transcription.release_idle_model();
    }

    /// Keeps the computer's vocabulary, for the dictations this device writes itself.
    pub(crate) async fn keep_vocabulary(&self, terms: Vec<VocabularyTerm>, boost: RecognitionBoost) {
        let entries: Vec<VocabularyEntry> = convert_all(terms);
        let boost = CoreBoost::from(boost);
        let kept = update_settings(&self.store, move |_| {
            let key = SettingKey::Personalization;
            Ok(vec![
                Patch::set_at(key, &["vocabulary"], entries),
                Patch::set_at(key, &["recognitionBoost"], boost),
            ])
        });
        if let Err(error) = kept.await {
            tracing::warn!(%error, "the computer's vocabulary wasn't kept");
        }
    }

    /// Loads the chosen model beside what goes on; a dictation meanwhile waits for the same load.
    fn warm_model(&self) {
        let (session, engines) = (self.session.clone(), self.engines.clone());
        tokio::spawn(async move {
            if let Err(error) = session.warm_chosen_model(&engines).await {
                tracing::warn!(%error, "the speech model isn't ready ahead of the next dictation");
            }
        });
    }

    fn describe_model(&self, model: &ModelStatus, chosen: Option<&str>, saved: &Personalization) -> DeviceSpeechModel {
        let state = match (model.installed, model.downloading, model.partial) {
            (true, ..) => SpeechModelState::Ready,
            (_, true, _) => SpeechModelState::Downloading,
            (_, _, true) => SpeechModelState::Partial,
            _ => SpeechModelState::Missing,
        };
        DeviceSpeechModel {
            id: model.id.into(),
            name: model.name.into(),
            maker: model.maker.into(),
            bytes: model.bytes,
            state,
            is_chosen: chosen == Some(model.id),
            languages: mark_spoken(model.languages, &saved.spoken_languages),
            needs_languages: !model.detects_language && model.languages.len() > 1,
            built_in_language: None,
            script: find_model(model.id)
                .is_ok_and(|model| model.speech.mixes_scripts)
                .then(|| saved.read_speech_script().into()),
        }
    }

    async fn read_settings(&self) -> Result<SettingValues, ApiError> {
        let settings = self.store.read_blocking(read_setting_values).await;
        settings.map_err(convert_core_error)
    }

    async fn list_spoken(&self) -> Result<Vec<String>, ApiError> {
        Ok(read_personalization(&self.read_settings().await?).spoken_languages)
    }

    /// Chooses Apple's model, which then knows at least one of the languages spoken.
    async fn choose_apple(&self) -> Result<(), ApiError> {
        if let Some(language) = self.apple.find_missing_language(&self.list_spoken().await?).await {
            self.set_language_spoken(language, true).await?;
        }
        self.write_choice(ModelRef::new(APPLE_SPEECH_PROVIDER, APPLE_SPEECH_MODEL))
            .await
    }

    async fn write_choice(&self, model: ModelRef) -> Result<(), ApiError> {
        update_default_models(&self.store, DefaultModelsChange::SetTranscriptionModel(Some(model)))
            .await
            .map_err(convert_core_error)
    }
}

/// The languages `codes`, those in `spoken` marked.
pub(crate) fn mark_spoken(codes: &[&str], spoken: &[String]) -> Vec<DeviceLanguage> {
    let is_spoken = |code: &str| spoken.iter().any(|s| find_language_hint(&[code], s).is_some());
    let mark = |code: &&str| DeviceLanguage {
        code: (*code).into(),
        is_spoken: is_spoken(code),
    };
    codes.iter().map(mark).collect()
}

/// Frees the model once a microphone session ends, and after a dictation in the background without one: iOS may
/// suspend the app there before the model's idle time is up.
async fn free_unneeded_model(
    mut ends_at: watch::Receiver<Option<i64>>,
    mut events: broadcast::Receiver<CoreEvent>,
    transcription: Transcription,
) {
    let mut is_open = false;
    loop {
        tokio::select! {
            changed = ends_at.changed() => {
                if changed.is_err() {
                    return;
                }
                let was_open = std::mem::replace(&mut is_open, ends_at.borrow_and_update().is_some());
                if was_open && !is_open {
                    set_idle_minutes(IDLE_MINUTES);
                    transcription.release_idle_model();
                }
            }
            event = events.recv() => match event {
                Ok(CoreEvent::DictationEnded { .. }) if !is_open && gpu::get_place() == gpu::Place::Cpu => {
                    transcription.release_idle_model();
                }
                Err(broadcast::error::RecvError::Closed) => return,
                _ => {}
            },
        }
    }
}

/// The microphone's permission, while it isn't given.
pub(crate) fn find_missing_microphone() -> Option<(PermissionKind, PermissionState)> {
    let missing = find_missing_permission(&[Permission::Microphone], get_permission_state)?;
    Some((missing.kind.into(), missing.state.into()))
}

/// `id` as one of the models a phone offers.
fn check_offered(id: String) -> Result<ModelId, ApiError> {
    if PHONE_SPEECH_MODELS.contains(&id.as_str()) {
        return Ok(ModelId(id));
    }
    Err(convert_core_error(Error::NotFound(format!("no speech model {id}"))))
}

#[uniffi::export(async_runtime = "tokio")]
impl DeviceSpeech {
    #[uniffi::constructor]
    pub async fn open(
        config: DeviceSpeechConfig,
        apple_speech: Option<Arc<dyn AppleSpeech>>,
    ) -> Result<Arc<Self>, ApiError> {
        let folder = PathBuf::from(config.folder);
        let paths = Paths {
            database: folder.join("dictations.db"),
            resources: config.resources.into(),
            logs: folder.join("logs"),
            downloads: folder.join("downloads"),
            app_data: folder,
            llama_server: None,
        };
        let events = Events::new();
        // No API key is ever kept here, so no Keychain item is named.
        let secrets = Secrets::new(KeychainItem {
            service: String::new(),
            account: String::new(),
        });
        let store = Store::open_store(paths.clone(), events.clone(), secrets)
            .await
            .map_err(convert_core_error)?;
        set_idle_minutes(IDLE_MINUTES);
        follow_vocabulary(&store);
        let models = Models::new(paths.clone(), events.clone());
        let transcription = Transcription::default();
        models.watch_memory_pressure({
            let transcription = transcription.clone();
            move || transcription.release_idle_model()
        });
        let apple_speech =
            apple_speech.map(|speech| Arc::new(AppleSpeechAdapter(speech)) as Arc<dyn apple::AppleSpeech>);
        let apple = AppleModel::new(apple_speech.clone(), events.clone());
        let engines = SpeechEngines {
            transcription,
            apple_speech,
            hex_data_dir: PathBuf::new(),
            models_dev: ModelsDev::new(&paths, events),
            cloud: None,
        };
        let session = DictationSession::new(store.clone());
        #[cfg(target_os = "ios")]
        session.watch_audio_session();
        tokio::spawn(free_unneeded_model(
            session.mic_session().subscribe_end(),
            store.events().subscribe_events(),
            engines.transcription.clone(),
        ));
        Ok(Arc::new(Self {
            store,
            models,
            apple,
            engines,
            session,
        }))
    }

    // Models

    pub async fn list_models(&self) -> Result<Vec<DeviceSpeechModel>, ApiError> {
        let listed = self.models.list_models().await.map_err(convert_core_error)?;
        let settings = self.read_settings().await?;
        let chosen = read_speech_selection(&settings).map(|selection| selection.model);
        let saved = read_personalization(&settings);
        let is_apple_chosen = chosen.as_deref() == Some(APPLE_SPEECH_MODEL);
        let own = PHONE_SPEECH_MODELS
            .iter()
            .filter_map(|id| listed.iter().find(|model| model.id == *id))
            .map(|model| self.describe_model(model, chosen.as_deref(), &saved));
        let apple = self.apple.describe(is_apple_chosen, &saved.spoken_languages).await;
        Ok(apple.into_iter().chain(own).collect())
    }

    pub async fn choose_model(&self, id: String) -> Result<(), ApiError> {
        if id == APPLE_SPEECH_MODEL {
            return self.choose_apple().await;
        }
        self.write_choice(ModelRef::new(ON_DEVICE_PROVIDER, check_offered(id)?.as_str()))
            .await
    }

    pub async fn set_language_spoken(&self, code: String, is_spoken: bool) -> Result<(), ApiError> {
        let written = update_settings(&self.store, move |settings| {
            let spoken = change_spoken(&read_personalization(settings).spoken_languages, code, is_spoken);
            Ok(vec![Patch::set_at(
                SettingKey::Personalization,
                &["spokenLanguage"],
                spoken,
            )])
        });
        written.await.map(drop).map_err(convert_core_error)
    }

    /// How this device's own model writes English words among others.
    pub async fn set_speech_script(&self, script: SpeechScript) -> Result<(), ApiError> {
        let script = CoreScript::from(script);
        let written = update_settings(&self.store, move |_| {
            Ok(vec![Patch::set_at(
                SettingKey::Personalization,
                &["speechScript"],
                script,
            )])
        });
        written.await.map(drop).map_err(convert_core_error)
    }

    /// Starts or continues a download; `ModelDownloadProgressed` and `ModelDownloadFinished` follow it.
    pub async fn start_model_download(&self, id: String) -> Result<(), ApiError> {
        // The first model asked for is the one dictations use; so is a new one once the chosen one was deleted.
        if !self.list_models().await?.iter().any(DeviceSpeechModel::is_in_use) {
            self.choose_model(id.clone()).await?;
        }
        if id == APPLE_SPEECH_MODEL {
            self.apple.start_download(&self.list_spoken().await?).await;
            return Ok(());
        }
        let id = check_offered(id)?;
        self.models.start_model_download(&id).map_err(convert_core_error)
    }

    /// Stops a download; what arrived is kept.
    pub fn cancel_model_download(&self, id: String) -> Result<(), ApiError> {
        if id == APPLE_SPEECH_MODEL {
            self.apple.cancel_download();
            return Ok(());
        }
        let id = check_offered(id)?;
        self.models.cancel_model_download(&id).map_err(convert_core_error)
    }

    pub async fn delete_model(&self, id: String) -> Result<(), ApiError> {
        let id = check_offered(id)?;
        let forgotten = self.engines.transcription.forget_model(&id).await;
        forgotten.map_err(convert_core_error)?;
        self.models.delete_model(&id).await.map_err(convert_core_error)
    }

    // Dictating

    /// Starts a dictation with the chosen model, once the microphone may be used.
    pub async fn start_dictation(&self) -> Result<DictationStart, ApiError> {
        self.start_written(None).await
    }

    /// Finishes the words of dictation `id`, which is kept, and sent to the computer when it can be reached.
    pub fn stop_dictation(&self, id: String, intent: DictationIntent) {
        self.session.stop_dictation(&DictationId(id), intent.into());
    }

    pub fn cancel_dictation(&self, id: String) {
        self.session.cancel_dictation(&DictationId(id));
    }

    /// How long the microphone is kept open for the keyboard, and the times to pick from; 0: only while dictating.
    pub async fn get_mic_minutes(&self) -> Result<MicMinutes, ApiError> {
        Ok(MicMinutes {
            chosen: read_mic_minutes(&self.read_settings().await?),
            choices: MINUTES.to_vec(),
        })
    }

    pub async fn set_mic_minutes(&self, minutes: u32) -> Result<(), ApiError> {
        let patch = Patch::set(SettingKey::MicSessionMinutes, minutes);
        let written = update_settings(&self.store, move |_| Ok(vec![patch])).await;
        written.map_err(convert_core_error)?;
        if minutes == 0 {
            self.end_mic_session();
        }
        Ok(())
    }

    /// Opens the microphone for the time chosen, and gets the model ready; does nothing when the user keeps it closed.
    pub async fn start_mic_session(&self) -> Result<(), ApiError> {
        let minutes = self.get_mic_minutes().await?.chosen;
        if minutes == 0 || find_missing_microphone().is_some() {
            return Ok(());
        }
        let started = self.session.start_mic_session(minutes).await;
        started.map_err(convert_core_error)?;
        set_idle_minutes(minutes.into());
        self.warm_model();
        Ok(())
    }

    pub fn end_mic_session(&self) {
        self.session.mic_session().close();
    }

    pub fn subscribe_mic_session(&self) -> Arc<MicSessionStream> {
        let mut ends_at = self.session.mic_session().subscribe_end();
        ends_at.mark_changed();
        Arc::new(MicSessionStream {
            ends_at: Mutex::new(ends_at),
            cancelled: watch::channel(false).0,
        })
    }

    pub fn get_dictation_state(&self) -> Option<DictationSnapshot> {
        self.session.get_dictation_state().map(Into::into)
    }

    pub fn subscribe_levels(&self) -> Arc<DeviceLevelsStream> {
        Arc::new(DeviceLevelsStream::new(self.session.subscribe_dictation_levels()))
    }

    pub fn subscribe_events(&self) -> Arc<DeviceEventStream> {
        Arc::new(DeviceEventStream {
            events: Mutex::new(self.subscribe_core_events()),
            cancelled: watch::channel(false).0,
        })
    }

    // Dictations the computer hasn't got yet

    /// Every computer's, the newest first.
    pub async fn list_waiting_dictations(&self) -> Result<Vec<WaitingDictation>, ApiError> {
        let listed = self.store.read_blocking(list_waiting_dictations).await;
        let waiting = listed.map_err(convert_core_error)?.into_iter();
        let convert = |waiting: roci_core::transcription::dictations::WaitingDictation| WaitingDictation {
            dictation: waiting.dictation.into(),
            computer: waiting.computer,
        };
        Ok(waiting.map(convert).collect())
    }

    /// Removes a dictation from this device: the computer has it, or the user deleted it.
    pub async fn delete_waiting_dictation(&self, id: String) -> Result<(), ApiError> {
        let dictation = DictationId(id.clone());
        let deleted = self
            .store
            .write_blocking(move |conn| delete_dictation(conn, &dictation));
        match deleted.await {
            // Deleted here while it was being sent, or the other way round: it is gone either way.
            Ok(()) | Err(Error::NotFound(_)) => {}
            Err(error) => return Err(convert_core_error(error)),
        }
        self.store.events().send_event(CoreEvent::DictationDeleted { id });
        Ok(())
    }

    // The app's place

    /// The app goes to the background: returns once nothing of it runs on the GPU.
    pub async fn leave_front(&self) -> Result<(), ApiError> {
        let left = self.engines.transcription.leave_gpu().await;
        left.map_err(convert_core_error)?;
        // The keyboard's next dictation finds its model ready, now on the CPU.
        let is_open = self.session.mic_session().subscribe_end().borrow().is_some();
        if is_open {
            self.warm_model();
        }
        Ok(())
    }

    pub fn return_to_front(&self) {
        gpu::return_to_gpu();
    }
}

/// A dictation's levels, the newest only. `cancel` ends it.
#[derive(uniffi::Object)]
pub struct DeviceLevelsStream {
    levels: Mutex<watch::Receiver<Option<roci_core::transcription::dictation_session::DictationLevels>>>,
    cancelled: watch::Sender<bool>,
}

impl DeviceLevelsStream {
    pub(crate) fn new(
        levels: watch::Receiver<Option<roci_core::transcription::dictation_session::DictationLevels>>,
    ) -> Self {
        Self {
            levels: Mutex::new(levels),
            cancelled: watch::channel(false).0,
        }
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl DeviceLevelsStream {
    pub async fn next(&self) -> Option<DictationLevels> {
        let mut cancelled = self.cancelled.subscribe();
        let mut levels = self.levels.lock().await;
        loop {
            tokio::select! {
                biased;
                _ = cancelled.wait_for(|cancelled| *cancelled) => return None,
                changed = levels.changed() => changed.ok()?,
            }
            if let Some(now) = levels.borrow_and_update().clone() {
                return Some(now.into());
            }
        }
    }

    pub fn cancel(&self) {
        self.cancelled.send_replace(true);
    }
}

/// The microphone session now, then each change. `cancel` ends it.
#[derive(uniffi::Object)]
pub struct MicSessionStream {
    ends_at: Mutex<watch::Receiver<Option<i64>>>,
    cancelled: watch::Sender<bool>,
}

#[uniffi::export(async_runtime = "tokio")]
impl MicSessionStream {
    pub async fn next(&self) -> Option<MicSessionState> {
        let mut cancelled = self.cancelled.subscribe();
        let mut ends_at = self.ends_at.lock().await;
        tokio::select! {
            biased;
            _ = cancelled.wait_for(|cancelled| *cancelled) => return None,
            changed = ends_at.changed() => changed.ok()?,
        }
        let ends_at = *ends_at.borrow_and_update();
        Some(MicSessionState { ends_at })
    }

    pub fn cancel(&self) {
        self.cancelled.send_replace(true);
    }
}

/// What happens on this device: its downloads and dictations. `cancel` ends it.
#[derive(uniffi::Object)]
pub struct DeviceEventStream {
    events: Mutex<broadcast::Receiver<CoreEvent>>,
    cancelled: watch::Sender<bool>,
}

#[uniffi::export(async_runtime = "tokio")]
impl DeviceEventStream {
    pub async fn next(&self) -> Option<ApiEvent> {
        let mut cancelled = self.cancelled.subscribe();
        let mut events = self.events.lock().await;
        loop {
            let received = tokio::select! {
                biased;
                _ = cancelled.wait_for(|cancelled| *cancelled) => return None,
                received = events.recv() => received,
            };
            match received {
                Ok(event) => {
                    if let Some(event) = convert_event(event) {
                        return Some(ApiEvent::Core { event });
                    }
                }
                Err(broadcast::error::RecvError::Lagged(missed)) => return Some(ApiEvent::Lagged { missed }),
                Err(broadcast::error::RecvError::Closed) => return None,
            }
        }
    }

    pub fn cancel(&self) {
        self.cancelled.send_replace(true);
    }
}

/// The events a device's own screens follow.
fn convert_event(event: CoreEvent) -> Option<Event> {
    use CoreEvent as Core;
    Some(match event {
        Core::ModelDownloadProgressed {
            model_id,
            downloaded_bytes,
            total_bytes,
        } => Event::ModelDownloadProgressed {
            model_id,
            downloaded_bytes,
            total_bytes,
        },
        Core::ModelDownloadFinished {
            model_id,
            error,
            cancelled,
        } => Event::ModelDownloadFinished {
            model_id,
            error,
            cancelled,
        },
        Core::DictationSaved { id } => Event::DictationSaved { id },
        Core::DictationDeleted { id } => Event::DictationDeleted { id },
        Core::DictationStateChanged { id, state, changed_at } => Event::DictationStateChanged {
            id,
            state: state.into(),
            changed_at,
        },
        Core::DictationTextChanged {
            id,
            committed,
            tentative,
        } => Event::DictationTextChanged {
            id,
            committed,
            tentative,
        },
        Core::DictationLiveLost { id } => Event::DictationLiveLost { id },
        Core::DictationTakenOver { id, is_midway } => Event::DictationTakenOver { id, is_midway },
        Core::DictationEnded {
            id,
            ending,
            failure,
            text,
        } => Event::DictationEnded {
            id,
            ending: ending.into(),
            failure: failure.map(Into::into),
            text,
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::saved::Saved;

    /// What a computer's folder holds of its personalization, with `term` its one word.
    fn save_term(folder: &std::path::Path, term: &str) -> Saved {
        std::fs::create_dir_all(folder).unwrap();
        let saved = serde_json::json!({
            "length": "Balanced", "tone": "Default", "format": "Auto", "custom_instructions": "", "templates": [],
            "memory_enabled": true, "vocabulary": [{ "term": term, "sounds_like": [] }],
            "recognition_boost": "Strong", "languages": [], "speech": null,
        });
        std::fs::write(folder.join("personalization.json"), saved.to_string()).unwrap();
        Saved::new(folder.into())
    }

    async fn list_terms(speech: &DeviceSpeech) -> Vec<String> {
        let saved = read_personalization(&speech.read_settings().await.unwrap());
        saved.vocabulary.into_iter().map(|entry| entry.term).collect()
    }

    // The words this device spells by are the open computer's, without a connection; one left can't put its own back.
    #[tokio::test]
    async fn the_vocabulary_is_the_open_computers() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let config = DeviceSpeechConfig {
            folder: dir.join("speech").display().to_string(),
            resources: dir.display().to_string(),
        };
        let speech = DeviceSpeech::open(config, None).await.unwrap();
        let (work, home) = (
            save_term(&dir.join("work"), "Kasset"),
            save_term(&dir.join("home"), "Priya"),
        );
        work.restore_vocabulary(&speech).await;
        assert_eq!(list_terms(&speech).await, ["Kasset"]);

        work.close(Some(&speech)).await;
        assert!(list_terms(&speech).await.is_empty());
        home.restore_vocabulary(&speech).await;
        work.restore_vocabulary(&speech).await;
        assert_eq!(list_terms(&speech).await, ["Priya"]);

        home.close(Some(&speech)).await;
        std::fs::create_dir_all(dir.join("new")).unwrap();
        Saved::new(dir.join("new")).restore_vocabulary(&speech).await;
        assert!(list_terms(&speech).await.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
