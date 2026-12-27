//! Apple's speech model beside core's own: iOS keeps it, one download for each language.

use std::sync::Arc;

use parking_lot::Mutex;
use roci_core::events::{Event, Events};
use roci_core::transcription::apple::{AppleSpeech, AppleSpeechStatus, get_apple_speech_status, prepare_apple_speech};
use roci_core::transcription::catalog::{APPLE_SPEECH_LABEL, APPLE_SPEECH_MODEL};
use roci_core::transcription::language::{
    LanguagesUse, choose_apple_language, find_language_hint, list_base_languages, list_languages,
};
use roci_wire::convert_all;
use tokio::task::JoinHandle;

use crate::speech::{DeviceSpeechModel, SpeechModelState};

pub(crate) struct AppleModel {
    speech: Option<Arc<dyn AppleSpeech>>,
    events: Events,
    /// The download under way.
    download: Arc<Mutex<Option<JoinHandle<()>>>>,
}

impl AppleModel {
    pub(crate) fn new(speech: Option<Arc<dyn AppleSpeech>>, events: Events) -> Self {
        Self {
            speech,
            events,
            download: Arc::default(),
        }
    }

    /// Its row in the list; none on a device it can't run on.
    pub(crate) async fn describe(&self, is_chosen: bool, spoken: &[String]) -> Option<DeviceSpeechModel> {
        let language = self.choose_language(spoken).await?;
        let status = self.read_status(&language).await?;
        let state = match (status.installed, self.download.lock().is_some()) {
            (_, true) => SpeechModelState::Downloading,
            (true, _) => SpeechModelState::Ready,
            _ => SpeechModelState::Missing,
        };
        let languages = list_languages(&list_base_languages(&status.languages), spoken);
        Some(DeviceSpeechModel {
            id: APPLE_SPEECH_MODEL.into(),
            name: APPLE_SPEECH_LABEL.into(),
            maker: String::new(),
            bytes: 0,
            state,
            is_chosen,
            is_told: LanguagesUse::First.is_told(&languages),
            languages: convert_all(languages),
            languages_use: LanguagesUse::First.into(),
            built_in_language: Some(language),
            script: None,
        })
    }

    /// The one language it writes: the first of `spoken` it knows, else the device's; none where it can't run.
    async fn choose_language(&self, spoken: &[String]) -> Option<String> {
        let known = self.list_known(spoken).await?;
        Some(choose_apple_language(self.speech.as_ref(), &known).await)
    }

    /// The language to add to `spoken`, so that it knows one of them; none when it does.
    pub(crate) async fn find_missing_language(&self, spoken: &[String]) -> Option<String> {
        let known = self.list_known(spoken).await?;
        if !known.is_empty() {
            return None;
        }
        Some(choose_apple_language(self.speech.as_ref(), &known).await)
    }

    /// Downloads the model of the language it writes; `ModelDownloadFinished` follows.
    pub(crate) async fn start_download(&self, spoken: &[String]) {
        let Some(language) = self.choose_language(spoken).await else {
            return;
        };
        let mut download = self.download.lock();
        if download.is_some() {
            return;
        }
        let (speech, events, running) = (self.speech.clone(), self.events.clone(), Arc::clone(&self.download));
        *download = Some(tokio::spawn(async move {
            let outcome = prepare_apple_speech(speech.as_ref(), &language).await;
            if running.lock().take().is_some() {
                events.send_event(make_finished(outcome.err().map(|error| error.to_string()), false));
            }
        }));
    }

    /// Stops waiting for the download; iOS may still finish it.
    pub(crate) fn cancel_download(&self) {
        if let Some(download) = self.download.lock().take() {
            download.abort();
            self.events.send_event(make_finished(None, true));
        }
    }

    async fn list_known(&self, spoken: &[String]) -> Option<Vec<String>> {
        let languages = self.read_status("").await?.languages;
        let is_known = |language: &&String| find_language_hint(&languages, language).is_some();
        Some(spoken.iter().filter(is_known).cloned().collect())
    }

    async fn read_status(&self, language: &str) -> Option<AppleSpeechStatus> {
        let status = get_apple_speech_status(self.speech.as_ref(), language).await;
        status.ok().filter(|status| status.available)
    }
}

fn make_finished(error: Option<String>, cancelled: bool) -> Event {
    Event::ModelDownloadFinished {
        model_id: APPLE_SPEECH_MODEL.into(),
        error,
        cancelled,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use roci_core::transcription::apple::AppleSpeechError;
    use roci_core::transcription::{LiveText, Timed};

    use super::*;

    /// Apple speech that knows English and Spanish.
    #[derive(Default)]
    struct FakeSpeech {
        installed: AtomicBool,
    }

    impl AppleSpeech for FakeSpeech {
        fn get_status(&self, _language: String) -> Result<AppleSpeechStatus, AppleSpeechError> {
            Ok(AppleSpeechStatus {
                available: true,
                authorization: "authorized".into(),
                installed: self.installed.load(Ordering::SeqCst),
                languages: ["es-ES", "en-US", "en-GB"].map(String::from).to_vec(),
            })
        }
        fn request_access(&self) -> Result<bool, AppleSpeechError> {
            Ok(true)
        }
        fn prepare_language(&self, _language: String) -> Result<(), AppleSpeechError> {
            self.installed.store(true, Ordering::SeqCst);
            Ok(())
        }
        fn transcribe_file(&self, _path: String, _language: String) -> Result<Timed, AppleSpeechError> {
            Err(AppleSpeechError::Timeout)
        }
        fn start_live(&self, _stream_id: u32, _language: String) -> Result<(), AppleSpeechError> {
            Err(AppleSpeechError::Timeout)
        }
        fn feed_live(&self, _stream_id: u32, _pcm: Vec<f32>) -> Result<LiveText, AppleSpeechError> {
            Err(AppleSpeechError::Timeout)
        }
        fn finish_live(&self, _stream_id: u32) -> Result<String, AppleSpeechError> {
            Err(AppleSpeechError::Timeout)
        }
        fn cancel_live(&self, _stream_id: u32) {}
    }

    fn make_model() -> AppleModel {
        AppleModel::new(Some(Arc::new(FakeSpeech::default())), Events::new())
    }

    fn speak(codes: &[&str]) -> Vec<String> {
        codes.iter().map(|code| (*code).to_string()).collect()
    }

    #[tokio::test]
    async fn it_writes_the_first_language_it_knows() {
        let model = make_model();
        let listed = model.describe(true, &speak(&["te", "es", "en-IN"])).await.unwrap();
        assert_eq!(listed.built_in_language.as_deref(), Some("es"));
        let codes: Vec<_> = listed
            .languages
            .iter()
            .map(|l| (l.code.as_str(), l.supported))
            .collect();
        assert_eq!(codes, [("te", false), ("es", true), ("en", true)]);
    }

    #[tokio::test]
    async fn only_languages_it_lacks_ask_for_one_more() {
        let model = make_model();
        assert!(model.find_missing_language(&speak(&["te"])).await.is_some());
        assert_eq!(model.find_missing_language(&speak(&["te", "es"])).await, None);
    }

    #[tokio::test]
    async fn a_download_ends_with_the_model_ready() {
        let model = make_model();
        let mut events = model.events.subscribe_events();
        let spoken = speak(&["en"]);
        assert_eq!(
            model.describe(true, &spoken).await.unwrap().state,
            SpeechModelState::Missing
        );
        model.start_download(&spoken).await;
        let finished = events.recv().await.unwrap();
        assert!(matches!(
            finished,
            Event::ModelDownloadFinished {
                error: None,
                cancelled: false,
                ..
            }
        ));
        assert_eq!(
            model.describe(true, &spoken).await.unwrap().state,
            SpeechModelState::Ready
        );
    }
}
