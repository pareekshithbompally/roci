//! Transcription: a meeting's transcribe step, dictations, and which speech models can run here.

use roci_core::integrations::hex::get_hex_status;
use roci_core::meetings::steps::{Step, StepEnd};
use roci_core::meetings::{self, MeetingId};
use roci_core::models::LANGUAGE;
use roci_core::models::registry::read_setting_values;
use roci_core::settings::general::read_general;
use roci_core::transcription::adapters::{SpeechJob, prepare_speech_job};
use roci_core::transcription::apple::{AppleSpeechStatus, get_apple_speech_status, request_apple_speech_access};
use roci_core::transcription::catalog::{
    SpeechModelOption, SpeechSources, list_speech_model_options, read_spoken_language, require_speech_selection,
};
use roci_core::transcription::dictation_session::DictationIntent;
use roci_core::transcription::dictations::{self, DictationId, DictationRow, DictationsListResult};
use roci_core::transcription::meeting::{StepOutcome, TranscribeFrom, transcribe_meeting};
use roci_core::transcription::pipeline::CancelToken;

use crate::error::describe_failure;
use crate::{ApiResult, Backend};

impl Backend {
    /// Runs only the transcribe step, from the recording (Transcribe, Re-transcribe); the summary is `summarize_meeting`,
    /// or `run_meeting` for both.
    pub async fn transcribe_meeting(&self, id: String) -> ApiResult<StepOutcome> {
        let id = MeetingId(id);
        let cancel = self.begin_running(&id);
        let outcome = self.run_transcribe_step(&id, TranscribeFrom::Recording, &cancel).await;
        self.end_running(&id);
        outcome
    }

    /// The transcribe step with the chosen speech model. With none that can run, the step fails with why, as the old
    /// pipeline's did.
    pub(crate) async fn run_transcribe_step(
        &self,
        id: &MeetingId,
        from: TranscribeFrom,
        cancel: &CancelToken,
    ) -> ApiResult<StepOutcome> {
        let store = self.store();
        let job = match self.prepare_speech_job().await {
            Ok(job) => job,
            Err(error) => {
                if !meetings::begin_step(store, id.clone(), Step::Transcribe).await? {
                    return Ok(StepOutcome::Refused);
                }
                let error = describe_failure(&error.into());
                let end = StepEnd::Failed { error: error.clone() };
                meetings::end_step(store, id.clone(), Step::Transcribe, end).await?;
                return Ok(StepOutcome::Failed { error });
            }
        };
        Ok(transcribe_meeting(store, &job, &self.inner.meeting_live, id, from, cancel).await?)
    }

    /// The chosen speech model, ready to run in the spoken language Settings names.
    pub(crate) async fn prepare_speech_job(&self) -> roci_core::Result<SpeechJob> {
        let store = self.store();
        let settings = store.run_blocking(|conn| read_setting_values(conn)).await?;
        let selection = require_speech_selection(&settings)?;
        let language = read_spoken_language(&settings, LANGUAGE);
        prepare_speech_job(&self.inner.engines, store.paths(), &selection, &language).await
    }

    /// Starts a dictation with the chosen speech model; its id. Refused while a recording or another dictation has the
    /// microphone (`mic_busy_meeting`, `mic_busy_dictation`), without microphone access (`mic_denied`), or with no
    /// speech model that runs (`setup_required`). What follows arrives as `Dictation*` events.
    pub async fn start_dictation(&self) -> ApiResult<String> {
        Ok(self.inner.dictation.start_dictation(self.prepare_speech_job()).await?.0)
    }

    /// Stops the dictation's recording: its words are finished, kept, and end it with `intent`.
    pub fn stop_dictation(&self, intent: DictationIntent) {
        self.inner.dictation.stop_dictation(intent);
    }

    /// Ends the dictation at once; nothing is kept.
    pub fn cancel_dictation(&self) {
        self.inner.dictation.cancel_dictation();
    }

    /// A dictation made outside the app couldn't be pasted where it was spoken: says so, and where its words are kept.
    pub fn note_dictation_unpasted(&self, id: String, text: String) {
        let notice = crate::notices::make_unpasted_dictation_notice(&id, &text);
        self.inner.notifications.post_notice(&notice);
    }

    pub async fn list_dictations(&self, limit: Option<u32>, offset: Option<u32>) -> ApiResult<DictationsListResult> {
        Ok(self
            .store()
            .run_blocking(move |conn| dictations::list_dictations(conn, limit, offset))
            .await?)
    }

    pub async fn create_dictation(&self, dictation: DictationRow) -> ApiResult<()> {
        Ok(self
            .store()
            .run_blocking(move |conn| dictations::create_dictation(conn, &dictation))
            .await?)
    }

    pub async fn delete_dictation(&self, id: String) -> ApiResult<()> {
        let id = DictationId(id);
        Ok(self
            .store()
            .run_blocking(move |conn| dictations::delete_dictation(conn, &id))
            .await?)
    }

    /// The speech models the picker offers: Apple speech (when the Mac app gave it), the curated local models, and
    /// Hex's, each ready or with its next step.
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
        let settings = self.store().run_blocking(|conn| read_setting_values(conn)).await?;
        let mut options = list_speech_model_options(&SpeechSources {
            on_device: Some(on_device),
            hex: Some(hex),
            apple_speech,
        });
        if !read_general(&settings).show_model_avatars {
            options.iter_mut().for_each(|option| option.maker = None);
        }
        Ok(options)
    }

    /// Whether Apple speech can run for the spoken language.
    pub async fn get_apple_speech_status(&self) -> ApiResult<AppleSpeechStatus> {
        let settings = self.store().run_blocking(|conn| read_setting_values(conn)).await?;
        let language = read_spoken_language(&settings, LANGUAGE);
        Ok(get_apple_speech_status(self.inner.apple_speech.as_ref(), &language).await?)
    }

    /// The Speech Recognition prompt (only while undecided); whether it's granted.
    pub async fn request_apple_speech_access(&self) -> ApiResult<bool> {
        Ok(request_apple_speech_access(self.inner.apple_speech.as_ref()).await?)
    }
}
