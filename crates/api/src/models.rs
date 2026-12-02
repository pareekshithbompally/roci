//! Models: the curated local models (download, delete, memory), AI usage and its cost, and read-aloud voices.

use std::path::PathBuf;

use roci_core::models::catalog::{self, Kind};
use roci_core::models::status::ModelStatus;
use roci_core::models::usage::{self, SessionUsageRow, UsageQuery, UsageSummary};
use roci_core::models::{ModelId, pricing::ModelPrice};
use roci_core::speech::{self, VoiceOption};
use serde::Serialize;

use crate::{ApiResult, Backend};

/// One curated local model and its state (`core::models::status::ModelStatus`, with owned text).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct LocalModelInfo {
    pub id: String,
    pub name: String,
    pub maker: String,
    /// `speech`, `voice`, `embedding` or `chat`.
    pub kind: String,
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
            maker: model.maker.into(),
            kind: kind_name(model.kind).into(),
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

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Speech => "speech",
        Kind::Voice => "voice",
        Kind::Embedding => "embedding",
        Kind::Chat => "chat",
    }
}

/// A voice an engine speaks in (`core::speech::VoiceOption`, with owned text).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct VoiceInfo {
    pub id: String,
    pub name: String,
    pub detail: Option<String>,
}

impl From<VoiceOption> for VoiceInfo {
    fn from(voice: VoiceOption) -> Self {
        Self {
            id: voice.id,
            name: voice.name,
            detail: voice.detail.map(str::to_string),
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

    /// Deletes a model's files. Its own engine lets go of it first: transcription for a speech model, read-aloud for a
    /// voice (the old `local_model_remove` order).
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
            Kind::Embedding | Kind::Chat => {}
        }
        Ok(self.inner.models.delete_model(&id).await?)
    }

    /// The memory llama.cpp projects for a downloaded chat model at a context size and KV cache type, bytes.
    pub async fn get_model_memory(&self, id: String, context_tokens: u32, kv_type: String) -> ApiResult<u64> {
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

    /// Moves where models live (None: the app's own folder); true when it changed. Search catches up when its model
    /// is in the new folder.
    pub async fn set_model_directory(&self, dir: Option<String>) -> ApiResult<bool> {
        let changed = self.inner.models.set_model_directory(dir.map(PathBuf::from)).await?;
        if changed {
            self.inner.indexer.notify_embedder_ready();
        }
        Ok(changed)
    }

    /// AI usage summed over a window, with its trend.
    pub async fn summarize_usage(&self, query: UsageQuery) -> ApiResult<UsageSummary> {
        Ok(usage::summarize_usage(self.store(), query).await?)
    }

    /// The AI calls made for one meeting, chat or dictation.
    pub async fn list_session_usage(&self, session_id: String) -> ApiResult<Vec<SessionUsageRow>> {
        Ok(usage::list_session_usage(self.store(), session_id).await?)
    }

    /// Prices a model's unpriced usage rows at `price`; returns how many were priced.
    pub async fn price_unpriced_usage(&self, provider: String, model: String, price: ModelPrice) -> ApiResult<u64> {
        let priced = usage::price_unpriced_usage(self.store(), provider, model, price).await?;
        Ok(u64::try_from(priced).unwrap_or(u64::MAX))
    }
}

// ── Read aloud ──

impl Backend {
    /// The voices `engine` speaks in, its default first.
    pub fn list_voices(&self, engine: String) -> ApiResult<Vec<VoiceInfo>> {
        Ok(speech::list_voices(&engine)?.into_iter().map(VoiceInfo::from).collect())
    }

    /// Speaks a reply's markdown; `SpeechChunkStarted` and `SpeechFinished` carry `request_id`.
    pub async fn speak_reply(
        &self,
        request_id: u64,
        text: String,
        engine: String,
        voice: Option<String>,
    ) -> ApiResult<()> {
        Ok(self.inner.speech.speak_reply(request_id, &text, &engine, voice).await?)
    }

    /// A reply spoken into a WAV file's bytes, without playing it.
    pub async fn render_speech(&self, text: String, engine: String, voice: Option<String>) -> ApiResult<Vec<u8>> {
        Ok(self.inner.speech.render_speech(&text, &engine, voice).await?)
    }

    pub fn stop_speech(&self) {
        self.inner.speech.stop_speech();
    }
}
