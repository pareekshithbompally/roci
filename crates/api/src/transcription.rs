//! Transcription: a meeting's transcribe step, dictations, and which speech models can run here.

use roci_ai::providers::audio::get_speech_profile;
use roci_core::events::Event;
use roci_core::integrations::hex::get_hex_status;
use roci_core::meetings::records::find_meeting;
use roci_core::meetings::steps::{Step, StepEnd};
use roci_core::meetings::{self, MeetingId};
use roci_core::models::registry::keys::ModelRef;
use roci_core::models::registry::read_setting_values;
use roci_core::models::registry::records::list_media_records;
use roci_core::models::registry::spine::ModelJob;
use roci_core::recording::permissions::{PermissionKind, PermissionRow, find_missing_permission};
use roci_core::settings::general::read_general;
use roci_core::settings::personalization::{Personalization, read_personalization};
use roci_core::transcription::adapters::{SpeechJob, prepare_speech_job};
use roci_core::transcription::apple::{
    AppleSpeechStatus, get_apple_speech_status, prepare_apple_speech, request_apple_speech_access,
};
use roci_core::transcription::catalog::{
    ModelCredit, SpeechModelOption, SpeechSources, credit_speech_model, list_speech_model_options,
    require_speech_selection,
};
use roci_core::transcription::dictation_session::{
    DictationIntent, DictationLevels, DictationSnapshot, DictationStart,
};
use roci_core::transcription::dictations::{self, DictationId, DictationRow};
use roci_core::transcription::language::choose_apple_language;
use roci_core::transcription::meeting::{StepOutcome, TranscribeFrom, transcribe_meeting};
use roci_core::transcription::pipeline::CancelToken;
use roci_core::transcription::types::SpeechSelection;

use tokio::sync::watch;

use crate::error::describe_failure;
use crate::meetings::RunChoices;
use crate::recording::read_permission;
use crate::{ApiResult, Backend};

impl Backend {
    /// The transcribe step with the chosen speech model, told who and what the meeting is likely to name.
    pub(crate) async fn run_transcribe_step(
        &self,
        id: &MeetingId,
        from: TranscribeFrom,
        choices: &RunChoices,
        cancel: &CancelToken,
    ) -> ApiResult<StepOutcome> {
        let store = self.store();
        let job = match self.prepare_meeting_job(id, choices).await {
            Ok(job) => job,
            Err(error) => {
                if !meetings::begin_step(store, id.clone(), Step::Transcribe).await? {
                    return Ok(StepOutcome::Refused);
                }
                let error: roci_ai::Error = error.into();
                let needs_setup = error.recovery().is_some_and(|recovery| recovery.is_setup());
                let error = describe_failure(&error);
                let end = StepEnd::Failed {
                    error: error.clone(),
                    needs_setup,
                };
                meetings::end_step(store, id.clone(), Step::Transcribe, end).await?;
                return Ok(StepOutcome::Failed { error });
            }
        };
        Ok(transcribe_meeting(store, &job, &self.inner.meeting_live, id, from, cancel).await?)
    }

    /// A meeting's speech model, with the names chosen for this run, else its calendar event's.
    async fn prepare_meeting_job(&self, id: &MeetingId, choices: &RunChoices) -> roci_core::Result<SpeechJob> {
        let names = match &choices.names {
            Some(names) => names.clone(),
            None => {
                let id = id.clone();
                let meeting = self.store().read_blocking(move |conn| find_meeting(conn, &id)).await?;
                meeting.map(|m| m.list_names()).unwrap_or_default()
            }
        };
        Ok(self.prepare_speech_job(choices).await?.with_names(names))
    }

    /// The chosen speech model, ready to run in the languages the user speaks.
    pub(crate) async fn prepare_speech_job(&self, choices: &RunChoices) -> roci_core::Result<SpeechJob> {
        let settings = self.store().read_blocking(read_setting_values).await?;
        let selection = match &choices.model {
            Some(model) => SpeechSelection::new(&model.provider, &model.model),
            None => require_speech_selection(&settings)?,
        };
        let saved = read_personalization(&settings);
        let spoken = choices.languages.as_ref().unwrap_or(&saved.spoken_languages);
        let script = saved.read_speech_script();
        prepare_speech_job(&self.inner.engines, self.store().paths(), &selection, spoken, script).await
    }

    /// The chosen speech model, and Personalization for the languages and script; `SetupRequired` when none is chosen or its engine is off.
    async fn read_speech_choice(&self) -> roci_core::Result<(SpeechSelection, Personalization)> {
        let settings = self.store().read_blocking(read_setting_values).await?;
        let selection = require_speech_selection(&settings)?;
        Ok((selection, read_personalization(&settings)))
    }

    /// Starts a dictation with the chosen speech model; its id, once it is `Starting` and before the model loads.
    pub async fn start_dictation(&self) -> ApiResult<DictationStart> {
        if let Some(PermissionRow { kind, state }) =
            find_missing_permission(&[PermissionKind::Microphone], read_permission)
        {
            return Ok(DictationStart::MissingPermission { kind, state });
        }
        let (selection, saved) = self.read_speech_choice().await?;
        let (engines, paths) = (self.inner.engines.clone(), self.store().paths().clone());
        let load = async move {
            let (spoken, script) = (&saved.spoken_languages, saved.read_speech_script());
            prepare_speech_job(&engines, &paths, &selection, spoken, script).await
        };
        let id = self.inner.dictation.start_dictation(load)?;
        Ok(DictationStart::Started { id: id.0 })
    }

    /// Stops dictation `id`'s recording: its words are finished, kept, and end it with `intent`. Nothing for another id.
    pub fn stop_dictation(&self, id: String, intent: DictationIntent) {
        self.inner.dictation.stop_dictation(&DictationId(id), intent);
    }

    /// Ends dictation `id` at once; nothing is kept. Nothing for another id.
    pub fn cancel_dictation(&self, id: String) {
        self.inner.dictation.cancel_dictation(&DictationId(id));
    }

    /// The dictation running now and where it is: what a lagged event stream missed.
    pub fn get_dictation_state(&self) -> Option<DictationSnapshot> {
        self.inner.dictation.get_dictation_state()
    }

    /// The running dictation's band levels from now on, newest only.
    pub fn subscribe_dictation_levels(&self) -> DictationLevelsStream {
        DictationLevelsStream {
            receiver: self.inner.dictation.subscribe_dictation_levels(),
        }
    }

    /// A dictation made outside the app couldn't be pasted where it was spoken: says so, and where its words are kept.
    pub async fn note_dictation_unpasted(&self, id: String, text: String) {
        let notice = crate::notices::make_unpasted_dictation_notice(&id, &text);
        self.inner.notifications.post_notice(&notice);
    }

    /// A page of `limit` dictations after `cursor`, newest first, each with the credit for the model that wrote it.
    pub async fn list_dictations(&self, cursor: Option<String>, limit: u32) -> ApiResult<DictationPage> {
        let page = self
            .store()
            .read_blocking(move |conn| dictations::list_dictations(conn, cursor.as_deref(), limit))
            .await?;
        let options = self.list_speech_models().await?;
        let items = page
            .items
            .into_iter()
            .map(|row| {
                let model = row.model.as_deref().and_then(|key| credit_speech_model(key, &options));
                DictationItem { row, model }
            })
            .collect();
        Ok(DictationPage { items, next: page.next })
    }

    pub async fn delete_dictation(&self, id: String) -> ApiResult<()> {
        let dictation = DictationId(id.clone());
        self.store()
            .write_blocking(move |conn| dictations::delete_dictation(conn, &dictation))
            .await?;
        self.store().events().send_event(Event::DictationDeleted { id });
        Ok(())
    }

    /// The speech models the picker offers.
    pub async fn list_speech_models(&self) -> ApiResult<Vec<SpeechModelOption>> {
        let on_device = self.inner.models.list_models().await?;
        let hex = get_hex_status(&self.inner.hex_data_dir)
            .await
            .inspect_err(|error| tracing::warn!("Hex status unreadable: {error}"))
            .ok();
        let apple_speech = match &self.inner.apple_speech {
            Some(_) => Some(self.get_apple_speech_status().await.ok()),
            None => None,
        };
        let (settings, providers) = self.read_settings_and_providers().await?;
        let cloud = list_media_records(&self.inner.models_dev.get_catalog(), &providers, ModelJob::Transcribe);
        let mut options = list_speech_model_options(&SpeechSources {
            on_device: Some(on_device),
            hex: Some(hex),
            apple_speech,
            cloud,
        });
        for option in options.iter_mut().filter(|option| option.sends_audio) {
            option.terms = get_speech_profile(&ModelRef::new(&option.provider, &option.model)).terms;
        }
        if !read_general(&settings).show_model_avatars {
            options.iter_mut().for_each(|option| option.maker = None);
        }
        Ok(options)
    }

    /// Whether Apple speech can run in the language it would be told.
    pub async fn get_apple_speech_status(&self) -> ApiResult<AppleSpeechStatus> {
        let language = self.read_apple_language().await?;
        Ok(get_apple_speech_status(self.inner.apple_speech.as_ref(), &language).await?)
    }

    /// Downloads Apple's speech model for the user's language when it is missing.
    pub async fn prepare_apple_speech(&self) -> ApiResult<()> {
        let language = self.read_apple_language().await?;
        Ok(prepare_apple_speech(self.inner.apple_speech.as_ref(), &language).await?)
    }

    /// The language Apple speech is told.
    async fn read_apple_language(&self) -> ApiResult<String> {
        let settings = self.store().read_blocking(read_setting_values).await?;
        let spoken = read_personalization(&settings).spoken_languages;
        Ok(choose_apple_language(self.inner.apple_speech.as_ref(), &spoken).await)
    }

    /// The Speech Recognition prompt (only while undecided); whether it's granted.
    pub async fn request_apple_speech_access(&self) -> ApiResult<bool> {
        Ok(request_apple_speech_access(self.inner.apple_speech.as_ref()).await?)
    }
}

/// A dictation's band levels as they're measured.
pub struct DictationLevelsStream {
    receiver: watch::Receiver<Option<DictationLevels>>,
}

impl DictationLevelsStream {
    /// The next reading newer than the last one read; None once the backend is gone.
    pub async fn next_levels(&mut self) -> Option<DictationLevels> {
        loop {
            self.receiver.changed().await.ok()?;
            if let Some(levels) = self.receiver.borrow_and_update().clone() {
                return Some(levels);
            }
        }
    }
}

/// A dictation as the Dictations list shows it: its stored row and the credit for the model that wrote it.
#[derive(Debug)]
pub struct DictationItem {
    pub row: DictationRow,
    pub model: Option<ModelCredit>,
}

/// One page of dictations and the opaque cursor of the next (none at the end).
#[derive(Debug)]
pub struct DictationPage {
    pub items: Vec<DictationItem>,
    pub next: Option<String>,
}
