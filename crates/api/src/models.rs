//! Models: the curated local models (download, delete, memory), AI usage and its cost, and read-aloud voices.

use std::path::PathBuf;
use std::sync::Arc;

use roci_ai::tools::audio::RenderedSpeech;
use roci_core::library::assets::SPEECH_KIND;
use roci_core::library::gallery::AudioFacts;
use roci_core::library::{NewFile, save_file};
use roci_core::models::ModelId;
use roci_core::models::catalog::{self, Kind};
use roci_core::models::read_model_directory;
use roci_core::models::registry::SettingValues;
use roci_core::models::registry::sources::ON_DEVICE_PROVIDER;
use roci_core::models::status::ModelStatus;
use roci_core::models::usage::{self, SessionUsageRow, UsageQuery, UsageSummary};
use roci_core::settings::default_models::{ReadAloud, ReadAloudEngine, read_read_aloud};
use roci_core::settings::patch::Patch;
use roci_core::settings::personalization::read_personalization;
use roci_core::settings::{SettingKey, read_settings, update_settings};
use roci_core::speech::{self, Backup, ReadingVoice, VoiceList, WAV_MEDIA_TYPE, WordTimer, measure_wav_seconds};
use roci_core::transcription::catalog::read_speech_selection;
use roci_core::transcription::language::choose_on_device_language;
use serde::Serialize;

use crate::{ApiResult, Backend};

/// The request id a voice sample's speech events carry (replies are numbered by the app from 0).
pub const SAMPLE_REQUEST_ID: u64 = u64::MAX;

/// One curated local model and its state (`core::models::status::ModelStatus`, with owned text).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct LocalModelInfo {
    pub id: String,
    pub name: String,
    /// Its Hugging Face repository (`org/name`) and that repository's page.
    pub repository: String,
    pub page_url: String,
    pub maker: String,
    pub kind: Kind,
    pub streams: bool,
    pub languages: Vec<String>,
    pub detects_language: bool,
    pub bytes: u64,
    pub installed: bool,
    pub downloading: bool,
    pub partial: bool,
    pub context_tokens: Option<u64>,
    pub tools: Option<bool>,
    pub vision: Option<bool>,
    pub quant: Option<String>,
    pub drafts: bool,
}

impl From<ModelStatus> for LocalModelInfo {
    fn from(model: ModelStatus) -> Self {
        Self {
            id: model.id.into(),
            name: model.name.into(),
            repository: model.repository.into(),
            page_url: model.page_url,
            maker: model.maker.into(),
            kind: model.kind,
            streams: model.streams,
            languages: model.languages.iter().map(|l| (*l).to_string()).collect(),
            detects_language: model.detects_language,
            bytes: model.bytes,
            installed: model.installed,
            downloading: model.downloading,
            partial: model.partial,
            context_tokens: model.context_tokens,
            tools: model.tools,
            vision: model.vision,
            quant: model.quant.map(str::to_string),
            drafts: model.drafts,
        }
    }
}

impl Backend {
    /// Every curated model: downloaded, downloading, or neither.
    pub async fn list_local_models(&self) -> ApiResult<Vec<LocalModelInfo>> {
        let models = self.inner.models.list_models().await?;
        Ok(models.into_iter().map(LocalModelInfo::from).collect())
    }

    /// Starts a download; progress arrives as `ModelDownloadProgressed` and `ModelDownloadFinished`.
    pub fn start_model_download(&self, id: String) -> ApiResult<()> {
        Ok(self.inner.models.start_model_download(&ModelId(id))?)
    }

    /// Stops a download; what arrived is kept and resumed next time.
    pub fn cancel_model_download(&self, id: String) -> ApiResult<()> {
        Ok(self.inner.models.cancel_model_download(&ModelId(id))?)
    }

    /// Deletes a model's files, after its engine lets go of it.
    pub async fn delete_model(&self, id: String) -> ApiResult<()> {
        let id = ModelId(id);
        match catalog::find_model(id.as_str())?.kind {
            Kind::Speech => {
                let transcription = self.inner.transcription.clone();
                let forgotten = id.clone();
                tokio::task::spawn_blocking(move || transcription.forget_model(&forgotten))
                    .await
                    .map_err(roci_core::Error::from)?;
            }
            Kind::Voice => self.inner.speech.forget_model(&id),
            Kind::Embedding | Kind::Reranker | Kind::Chat => {}
        }
        Ok(self.inner.models.delete_model(&id).await?)
    }

    /// The memory llama.cpp projects for a downloaded chat model at a context size and KV cache type, bytes.
    pub async fn get_model_memory(
        &self,
        id: String,
        context_tokens: u32,
        kv_type: roci_core::models::tuning::KvType,
    ) -> ApiResult<u64> {
        Ok(self
            .inner
            .models
            .get_model_memory(&ModelId(id), context_tokens, kv_type)
            .await?)
    }

    /// Bytes free for downloads.
    pub async fn get_free_space(&self) -> ApiResult<u64> {
        Ok(self.inner.models.get_free_space().await?)
    }

    /// Moves where models live and saves the choice, so the next launch uses it; true when it changed.
    pub async fn set_model_directory(&self, dir: Option<String>) -> ApiResult<bool> {
        let changed = self
            .inner
            .models
            .set_model_directory(dir.as_ref().map(PathBuf::from))
            .await?;
        update_settings(self.store(), move |_| {
            Ok(vec![Patch::set(SettingKey::ModelDirectory, dir)])
        })
        .await?;
        if changed {
            self.inner.indexer.notify_embedder_ready();
        }
        Ok(changed)
    }

    /// The model directory Settings saved; None: the app's own folder.
    pub async fn get_model_directory(&self) -> ApiResult<Option<String>> {
        let saved = read_settings(self.store()).await?;
        Ok(read_model_directory(&saved).map(|dir| dir.to_string_lossy().into_owned()))
    }

    /// AI usage summed over a window, with its trend.
    pub async fn summarize_usage(&self, query: UsageQuery) -> ApiResult<UsageSummary> {
        Ok(usage::summarize_usage(self.store(), query).await?)
    }

    /// The AI calls made for one meeting, chat or dictation.
    pub async fn list_session_usage(&self, session_id: String) -> ApiResult<Vec<SessionUsageRow>> {
        Ok(usage::list_session_usage(self.store(), session_id).await?)
    }
}

// ── Read aloud ──

impl Backend {
    /// The voices `engine` speaks in, as known now, with the chosen one accounted for. Nothing is fetched.
    pub async fn list_voices(&self, engine: ReadAloudEngine) -> ApiResult<VoiceList> {
        let mut list = self.inner.speech.list_voices(engine.as_stored()).await?;
        let saved = self.read_read_aloud().await?;
        if saved.engine == engine {
            list.mark_chosen(saved.voice.as_deref());
        }
        Ok(list)
    }

    /// Asks the company behind `engine` for its voices when the kept list is over a day old; a failure leaves that list.
    pub async fn refresh_voices(&self, engine: ReadAloudEngine) -> ApiResult<()> {
        Ok(self.inner.speech.refresh_voices(engine.as_stored()).await?)
    }

    /// Speaks a reply in the Read Aloud engine and voice; its speech events carry `request_id`.
    pub async fn speak_reply(&self, request_id: u64, text: String) -> ApiResult<()> {
        let stop = self.inner.speech.begin_reply();
        let (ReadAloud { engine, voice, .. }, timer) = self.read_speaking().await?;
        Ok(self
            .inner
            .speech
            .speak_reply(
                stop,
                request_id,
                &text,
                ReadingVoice::new(engine.as_stored(), voice, Backup::WhenDown),
                timer,
            )
            .await?)
    }

    /// Plays the sample sentence in `engine` and `voice`; returns once it has been spoken or stopped.
    pub async fn speak_sample(&self, engine: ReadAloudEngine, voice: Option<String>) -> ApiResult<()> {
        let stop = self.inner.speech.begin_reply();
        let text = format!(
            "Hi! This is how your replies will sound when {} reads them aloud.",
            self.inner.app_name
        );
        let (_, timer) = self.read_speaking().await?;
        // A sample in another voice would be a lie: this one speaks, or says why it can't.
        let voice = ReadingVoice::new(engine.as_stored(), voice, Backup::Never);
        Ok(self
            .inner
            .speech
            .speak_reply(stop, SAMPLE_REQUEST_ID, &text, voice, timer)
            .await?)
    }

    /// Text spoken in the read-aloud engine and voice, without playing it, with its marks and the voice's name.
    pub(crate) async fn render_read_aloud(&self, text: &str) -> ApiResult<RenderedSpeech> {
        let (ReadAloud { engine, voice, .. }, timer) = self.read_speaking().await?;
        let named = self
            .inner
            .speech
            .describe_voice(engine.as_stored(), voice.as_deref())
            .await;
        let file = self
            .inner
            .speech
            .render_speech(text, engine.as_stored(), voice, timer)
            .await?;
        Ok(RenderedSpeech {
            wav: file.wav,
            marks: file.marks,
            voice: named,
        })
    }

    /// Save audio: a reply spoken in the read-aloud voice, kept in Gallery › Audio; returns its app path.
    pub async fn save_speech(&self, text: String) -> ApiResult<String> {
        let spoken = self.render_read_aloud(&text).await?;
        let file = NewFile {
            kind: SPEECH_KIND,
            bytes: &spoken.wav,
            media_type: WAV_MEDIA_TYPE,
            duration_seconds: measure_wav_seconds(&spoken.wav),
            // Its words as spoken (the reply's Markdown without its marks), for its row.
            meta: serde_json::to_string(&AudioFacts {
                text: Some(speech::text::to_speakable_text(&text)),
                voice: spoken.voice,
                marks: spoken.marks,
            })
            .map_err(roci_core::Error::from)?,
            kept: true,
        };
        let (_, path) = save_file(self.store(), file).await?;
        Ok(path)
    }

    pub(crate) async fn read_read_aloud(&self) -> ApiResult<ReadAloud> {
        Ok(read_read_aloud(&read_settings(self.store()).await?))
    }

    /// Read Aloud as saved, and the word timer when Highlight each word is on and a model can do it.
    async fn read_speaking(&self) -> ApiResult<(ReadAloud, Option<WordTimer>)> {
        self.read_read_aloud_from(&read_settings(self.store()).await?).await
    }

    /// Read Aloud from `settings` with whether Highlight each word can run here, and its timer when it is on.
    pub(crate) async fn read_read_aloud_from(
        &self,
        settings: &SettingValues,
    ) -> ApiResult<(ReadAloud, Option<WordTimer>)> {
        let mut read_aloud = read_read_aloud(settings);
        let saved = read_personalization(settings);
        // A model that can't run until the user says what they speak times nothing yet.
        let timing = self.find_word_timing_model(settings).await?.and_then(|model| {
            let local = catalog::find_model(model.as_str()).ok()?;
            let told = choose_on_device_language(local, &saved.spoken_languages, saved.read_speech_script()).ok()?;
            Some((model, told))
        });
        read_aloud.word_timings.available = timing.is_some();
        let timer = timing.filter(|_| read_aloud.word_timings.on).map(|(model, language)| {
            let paths = Arc::new(self.store().paths().clone());
            WordTimer::new(self.inner.transcription.clone(), paths, model, language)
        });
        Ok((read_aloud, timer))
    }

    /// The model that times words: the chosen on-device transcription model, else any downloaded one; never Hex, Apple or cloud.
    async fn find_word_timing_model(&self, settings: &SettingValues) -> ApiResult<Option<ModelId>> {
        let local = self.inner.models.list_models().await?;
        let mut downloaded = local
            .iter()
            .filter(|m| m.kind == Kind::Speech && m.installed)
            .map(|m| m.id);
        let chosen = read_speech_selection(settings)
            .filter(|selection| selection.provider == ON_DEVICE_PROVIDER)
            .filter(|selection| downloaded.clone().any(|id| id == selection.model))
            .map(|selection| selection.model);
        Ok(chosen.or_else(|| downloaded.next().map(str::to_string)).map(ModelId))
    }

    pub fn stop_speech(&self) {
        self.inner.speech.stop_speech();
    }
}
