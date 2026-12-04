//! Models: local models, usage and prices, providers and the model pickers.

use roci_ai::providers as ai_providers;
use roci_ai::providers::openai_compatible;
use roci_core::models::registry::{self, profile, records, report, spine};
use roci_core::models::{pricing, usage};
use roci_core::settings::providers as core_providers;

use super::{convert_all, write_json};

/// One curated local model and its state.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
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

impl From<roci_api::LocalModelInfo> for LocalModelInfo {
    fn from(model: roci_api::LocalModelInfo) -> Self {
        Self {
            id: model.id,
            name: model.name,
            maker: model.maker,
            kind: model.kind,
            streams: model.streams,
            languages: model.languages,
            detects_language: model.detects_language,
            bytes: model.bytes,
            installed: model.installed,
            downloading: model.downloading,
            partial: model.partial,
            context_tokens: model.context_tokens,
            tools: model.tools,
            vision: model.vision,
            quant: model.quant,
            drafts: model.drafts,
        }
    }
}

/// A voice an engine speaks in.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct VoiceInfo {
    pub id: String,
    pub name: String,
    pub detail: Option<String>,
}

/// Which usage rows to sum: a time window `[since_at, until_at)` (Unix ms), and the trend's bucket.
#[derive(Debug, Clone, Default, uniffi::Record)]
pub struct UsageQuery {
    pub since_at: Option<i64>,
    pub until_at: Option<i64>,
    pub bucket: Option<UsageBucketSize>,
}

impl From<UsageQuery> for usage::UsageQuery {
    fn from(query: UsageQuery) -> Self {
        Self {
            since_at: query.since_at,
            until_at: query.until_at,
            bucket: query.bucket.map(Into::into),
        }
    }
}

/// Calendar bucket for a usage trend, in the machine's local time zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum UsageBucketSize {
    Day,
    Month,
}

impl From<UsageBucketSize> for usage::UsageBucketSize {
    fn from(size: UsageBucketSize) -> Self {
        match size {
            UsageBucketSize::Day => Self::Day,
            UsageBucketSize::Month => Self::Month,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct UsageSummary {
    pub total_cost: f64,
    pub total_input_tokens: i64,
    pub total_output_tokens: i64,
    pub total_cache_read_tokens: i64,
    pub total_calls: i64,
    /// Calls whose cost is unknown; left out of `total_cost`.
    pub unpriced_calls: i64,
    /// Earliest record in the window (Unix ms).
    pub first_at: Option<i64>,
    pub by_provider_model: Vec<ProviderModelBreakdown>,
    pub by_category: Vec<CategoryBreakdown>,
    /// The AI's tool calls in chats, most used first.
    pub by_tool: Vec<ToolBreakdown>,
    /// Totals per local day or month, oldest first; empty unless a bucket was asked for.
    pub trend: Vec<UsageBucket>,
    pub trend_by_model: Vec<UsageBucketPart>,
    pub trend_by_use_case: Vec<UsageBucketPart>,
    /// Each model's totals per use case, costliest first.
    pub by_model_use_case: Vec<ModelUseCase>,
}

impl From<usage::UsageSummary> for UsageSummary {
    fn from(summary: usage::UsageSummary) -> Self {
        Self {
            total_cost: summary.total_cost,
            total_input_tokens: summary.total_input_tokens,
            total_output_tokens: summary.total_output_tokens,
            total_cache_read_tokens: summary.total_cache_read_tokens,
            total_calls: summary.total_calls,
            unpriced_calls: summary.unpriced_calls,
            first_at: summary.first_at,
            by_provider_model: convert_all(summary.by_provider_model),
            by_category: convert_all(summary.by_category),
            by_tool: convert_all(summary.by_tool),
            trend: convert_all(summary.trend),
            trend_by_model: convert_all(summary.trend_by_model),
            trend_by_use_case: convert_all(summary.trend_by_use_case),
            by_model_use_case: convert_all(summary.by_model_use_case),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ProviderModelBreakdown {
    pub provider: String,
    pub model: String,
    pub calls: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub cache_write_tokens: i64,
    pub reasoning_tokens: i64,
    pub estimated_cost: f64,
    pub unpriced_calls: i64,
    pub audio_seconds: f64,
}

impl From<usage::ProviderModelBreakdown> for ProviderModelBreakdown {
    fn from(row: usage::ProviderModelBreakdown) -> Self {
        Self {
            provider: row.provider,
            model: row.model,
            calls: row.calls,
            input_tokens: row.input_tokens,
            output_tokens: row.output_tokens,
            cache_read_tokens: row.cache_read_tokens,
            cache_write_tokens: row.cache_write_tokens,
            reasoning_tokens: row.reasoning_tokens,
            estimated_cost: row.estimated_cost,
            unpriced_calls: row.unpriced_calls,
            audio_seconds: row.audio_seconds,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct CategoryBreakdown {
    pub category: String,
    pub calls: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub estimated_cost: f64,
    pub unpriced_calls: i64,
}

impl From<usage::CategoryBreakdown> for CategoryBreakdown {
    fn from(row: usage::CategoryBreakdown) -> Self {
        Self {
            category: row.category,
            calls: row.calls,
            input_tokens: row.input_tokens,
            output_tokens: row.output_tokens,
            estimated_cost: row.estimated_cost,
            unpriced_calls: row.unpriced_calls,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ToolBreakdown {
    pub tool: String,
    pub calls: i64,
    pub failed: i64,
    pub avg_ms: Option<f64>,
    pub last_used_at: i64,
}

impl From<usage::ToolBreakdown> for ToolBreakdown {
    fn from(row: usage::ToolBreakdown) -> Self {
        Self {
            tool: row.tool,
            calls: row.calls,
            failed: row.failed,
            avg_ms: row.avg_ms,
            last_used_at: row.last_used_at,
        }
    }
}

/// One trend bucket: `key` is the local date (`YYYY-MM-DD`) or month (`YYYY-MM`).
#[derive(Debug, Clone, uniffi::Record)]
pub struct UsageBucket {
    pub key: String,
    pub calls: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub estimated_cost: f64,
}

impl From<usage::UsageBucket> for UsageBucket {
    fn from(row: usage::UsageBucket) -> Self {
        Self {
            key: row.key,
            calls: row.calls,
            input_tokens: row.input_tokens,
            output_tokens: row.output_tokens,
            cache_read_tokens: row.cache_read_tokens,
            estimated_cost: row.estimated_cost,
        }
    }
}

/// What one model or use case added to a trend bucket.
#[derive(Debug, Clone, uniffi::Record)]
pub struct UsageBucketPart {
    pub key: String,
    pub part: String,
    pub calls: i64,
    pub tokens: i64,
    pub estimated_cost: f64,
}

impl From<usage::UsageBucketPart> for UsageBucketPart {
    fn from(row: usage::UsageBucketPart) -> Self {
        Self {
            key: row.key,
            part: row.part,
            calls: row.calls,
            tokens: row.tokens,
            estimated_cost: row.estimated_cost,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ModelUseCase {
    pub provider: String,
    pub model: String,
    pub category: String,
    pub calls: i64,
    pub tokens: i64,
    pub estimated_cost: f64,
}

impl From<usage::ModelUseCase> for ModelUseCase {
    fn from(row: usage::ModelUseCase) -> Self {
        Self {
            provider: row.provider,
            model: row.model,
            category: row.category,
            calls: row.calls,
            tokens: row.tokens,
            estimated_cost: row.estimated_cost,
        }
    }
}

/// One AI call made for a session, newest first.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SessionUsageRow {
    pub category: String,
    pub provider: String,
    pub model: String,
    pub input_tokens: i64,
    pub output_tokens: i64,
    /// None when the call's price is unknown.
    pub estimated_cost: Option<f64>,
    pub audio_seconds: f64,
    pub created_at: i64,
}

impl From<usage::SessionUsageRow> for SessionUsageRow {
    fn from(row: usage::SessionUsageRow) -> Self {
        Self {
            category: row.category,
            provider: row.provider,
            model: row.model,
            input_tokens: row.input_tokens,
            output_tokens: row.output_tokens,
            estimated_cost: row.estimated_cost,
            audio_seconds: row.audio_seconds,
            created_at: row.created_at,
        }
    }
}

/// A model's price in USD: per million tokens, and per minute of audio for speech billed by the minute.
#[derive(Debug, Clone, Copy, PartialEq, Default, uniffi::Record)]
pub struct ModelPrice {
    pub input_per_1m: f64,
    pub output_per_1m: f64,
    pub per_minute: Option<f64>,
    pub cache_read_per_1m: Option<f64>,
    pub cache_write_per_1m: Option<f64>,
}

impl From<ModelPrice> for pricing::ModelPrice {
    fn from(price: ModelPrice) -> Self {
        Self {
            input_per_1m: price.input_per_1m,
            output_per_1m: price.output_per_1m,
            per_minute: price.per_minute,
            cache_read_per_1m: price.cache_read_per_1m,
            cache_write_per_1m: price.cache_write_per_1m,
        }
    }
}

/// A saved provider, its API key opened. `data` is its settings as JSON text.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ProviderRow {
    pub provider: String,
    pub active: bool,
    pub api_key: Option<String>,
    pub base_url: Option<String>,
    pub data: Option<String>,
    pub updated_at: i64,
}

impl From<core_providers::ProviderRow> for ProviderRow {
    fn from(row: core_providers::ProviderRow) -> Self {
        Self {
            provider: row.provider,
            active: row.active,
            api_key: row.api_key,
            base_url: row.base_url,
            data: row.data,
            updated_at: row.updated_at,
        }
    }
}

/// A provider to save. `data` is its settings as JSON text.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ProviderUpsertInput {
    pub provider: String,
    pub active: Option<bool>,
    pub api_key: Option<String>,
    pub base_url: Option<String>,
    pub data: Option<String>,
}

impl From<ProviderUpsertInput> for core_providers::ProviderUpsertInput {
    fn from(input: ProviderUpsertInput) -> Self {
        Self {
            provider: input.provider,
            active: input.active,
            api_key: input.api_key,
            base_url: input.base_url,
            data: input.data,
        }
    }
}

/// One model a provider's list names.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ListedModel {
    pub id: String,
    pub report: ModelReport,
    /// In memory now; only servers that say so set it.
    pub loaded: Option<bool>,
}

impl From<report::ListedModel> for ListedModel {
    fn from(model: report::ListedModel) -> Self {
        Self {
            id: model.id,
            report: model.report.into(),
            loaded: model.loaded,
        }
    }
}

/// What one source says about a model; a fact it doesn't state stays unset.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ModelReport {
    pub input: Option<Vec<Modality>>,
    pub output: Option<Vec<Modality>>,
    pub tools: Option<bool>,
    pub reasoning: Option<bool>,
    pub context_tokens: Option<u64>,
}

impl From<report::ModelReport> for ModelReport {
    fn from(report: report::ModelReport) -> Self {
        Self {
            input: report.input.map(convert_all),
            output: report.output.map(convert_all),
            tools: report.tools,
            reasoning: report.reasoning,
            context_tokens: report.context_tokens,
        }
    }
}

/// What goes in or comes out of a model; `vector` is an embedding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Modality {
    Text,
    Audio,
    Image,
    Video,
    Pdf,
    Vector,
}

impl From<spine::Modality> for Modality {
    fn from(modality: spine::Modality) -> Self {
        match modality {
            spine::Modality::Text => Self::Text,
            spine::Modality::Audio => Self::Audio,
            spine::Modality::Image => Self::Image,
            spine::Modality::Video => Self::Video,
            spine::Modality::Pdf => Self::Pdf,
            spine::Modality::Vector => Self::Vector,
        }
    }
}

/// What a model picker is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ModelJob {
    Chat,
    Transcribe,
    Speak,
    Image,
    Embed,
}

impl From<ModelJob> for spine::ModelJob {
    fn from(job: ModelJob) -> Self {
        match job {
            ModelJob::Chat => Self::Chat,
            ModelJob::Transcribe => Self::Transcribe,
            ModelJob::Speak => Self::Speak,
            ModelJob::Image => Self::Image,
            ModelJob::Embed => Self::Embed,
        }
    }
}

/// One row of the Local list: a detected server, a saved provider, or both.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LocalRow {
    pub server: LocalServer,
    pub saved: Option<ModelProvider>,
}

impl From<openai_compatible::LocalRow> for LocalRow {
    fn from(row: openai_compatible::LocalRow) -> Self {
        Self {
            server: row.server.into(),
            saved: row.saved.map(Into::into),
        }
    }
}

/// A server found at an address, and what it lists.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LocalServer {
    pub id: String,
    pub base_url: String,
    pub running: bool,
    pub models: Vec<ListedModel>,
}

impl From<openai_compatible::LocalServer> for LocalServer {
    fn from(server: openai_compatible::LocalServer) -> Self {
        Self {
            id: server.id,
            base_url: server.base_url,
            running: server.running,
            models: convert_all(server.models),
        }
    }
}

/// A provider with its saved models. `settings` are its settings fields, each as JSON text.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ModelProvider {
    pub provider: String,
    pub active: bool,
    pub api_key: Option<String>,
    pub base_url: Option<String>,
    pub settings: Vec<String>,
    pub models: Vec<SavedModel>,
    /// A server's app the user named it as.
    pub server_app: Option<String>,
}

impl From<registry::ModelProvider> for ModelProvider {
    fn from(provider: registry::ModelProvider) -> Self {
        Self {
            provider: provider.provider,
            active: provider.active,
            api_key: provider.api_key,
            base_url: provider.base_url,
            settings: provider.settings.iter().map(write_json).collect(),
            models: convert_all(provider.models),
            server_app: provider.server_app,
        }
    }
}

/// One model saved on a provider. `rest` is the fields not named here, as a JSON object's text.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct SavedModel {
    pub id: String,
    pub name: Option<String>,
    /// The user's rename.
    pub display_name: Option<String>,
    pub reported: Option<ModelReport>,
    pub overrides: Option<ModelOverrides>,
    /// The price the user set.
    pub price: Option<SavedPrice>,
    pub rest: String,
}

impl From<registry::SavedModel> for SavedModel {
    fn from(model: registry::SavedModel) -> Self {
        Self {
            id: model.id,
            name: model.name,
            display_name: model.display_name,
            reported: model.reported.map(Into::into),
            overrides: model.overrides.map(Into::into),
            price: model.price.map(Into::into),
            rest: write_json(&serde_json::Value::Object(model.rest)),
        }
    }
}

/// The user's corrections from a model's menu; each one set wins over every source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ModelOverrides {
    pub vision: Option<bool>,
    pub audio: Option<bool>,
    pub pdf: Option<bool>,
    pub tools: Option<bool>,
    pub reasoning: Option<bool>,
}

impl From<registry::ModelOverrides> for ModelOverrides {
    fn from(overrides: registry::ModelOverrides) -> Self {
        Self {
            vision: overrides.vision,
            audio: overrides.audio,
            pdf: overrides.pdf,
            tools: overrides.tools,
            reasoning: overrides.reasoning,
        }
    }
}

/// A price the user set: per million tokens, and per minute of audio.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct SavedPrice {
    pub input_per_1m: f64,
    pub output_per_1m: f64,
    pub per_minute: Option<f64>,
}

impl From<registry::SavedPrice> for SavedPrice {
    fn from(price: registry::SavedPrice) -> Self {
        Self {
            input_per_1m: price.input_per_1m,
            output_per_1m: price.output_per_1m,
            per_minute: price.per_minute,
        }
    }
}

/// A model picker: usable models by provider, then one "Needs setup" list.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GroupedChoices {
    /// Each provider with its ready choices, in the order the providers first appear.
    pub groups: Vec<ModelChoiceGroup>,
    pub needs_setup: Vec<ModelChoice>,
}

impl From<ai_providers::GroupedChoices> for GroupedChoices {
    fn from(choices: ai_providers::GroupedChoices) -> Self {
        Self {
            groups: choices
                .groups
                .into_iter()
                .map(|group| ModelChoiceGroup {
                    provider: group.provider,
                    title: group.title,
                    choices: convert_all(group.choices),
                })
                .collect(),
            needs_setup: convert_all(choices.needs_setup),
        }
    }
}

/// One provider's ready choices, under its name as the app shows it.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ModelChoiceGroup {
    pub provider: String,
    pub title: String,
    pub choices: Vec<ModelChoice>,
}

/// One entry in a model picker.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ModelChoice {
    /// What the setting stores (`provider::model`).
    pub value: String,
    pub provider: String,
    pub model_id: String,
    pub label: String,
    /// Can run now; otherwise listed under "Needs setup" with `hint`.
    pub ready: bool,
    pub hint: Option<String>,
    pub profile: Option<ModelProfile>,
}

impl From<records::ModelChoice> for ModelChoice {
    fn from(choice: records::ModelChoice) -> Self {
        Self {
            value: choice.value,
            provider: choice.provider,
            model_id: choice.model_id,
            label: choice.label,
            ready: choice.ready,
            hint: choice.hint,
            profile: choice.profile.map(Into::into),
        }
    }
}

/// What a model takes, gives and can do.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ModelProfile {
    pub input: Vec<Modality>,
    pub output: Vec<Modality>,
    pub tools: bool,
    pub reasoning: bool,
    /// Context window in tokens; None when no source states it.
    pub context_tokens: Option<u64>,
    /// Something other than its provider's default states its modalities.
    pub known: bool,
    pub source_of: FactSources,
    /// Inputs the user turned on or off.
    pub corrected_inputs: Vec<Modality>,
}

impl From<profile::ModelProfile> for ModelProfile {
    fn from(profile: profile::ModelProfile) -> Self {
        Self {
            input: convert_all(profile.input),
            output: convert_all(profile.output),
            tools: profile.tools,
            reasoning: profile.reasoning,
            context_tokens: profile.context_tokens,
            known: profile.known,
            source_of: profile.source_of.into(),
            corrected_inputs: convert_all(profile.corrected_inputs),
        }
    }
}

/// Where each fact of a profile came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct FactSources {
    pub input: FactSource,
    pub output: FactSource,
    pub tools: FactSource,
    pub reasoning: FactSource,
    pub context_tokens: FactSource,
}

impl From<profile::FactSources> for FactSources {
    fn from(sources: profile::FactSources) -> Self {
        Self {
            input: sources.input.into(),
            output: sources.output.into(),
            tools: sources.tools.into(),
            reasoning: sources.reasoning.into(),
            context_tokens: sources.context_tokens.into(),
        }
    }
}

/// Where a fact came from; `similar_name`, `name_rule` and `default` are guesses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FactSource {
    User,
    Provider,
    Catalog,
    SimilarName,
    NameRule,
    Default,
}

impl From<profile::FactSource> for FactSource {
    fn from(source: profile::FactSource) -> Self {
        match source {
            profile::FactSource::User => Self::User,
            profile::FactSource::Provider => Self::Provider,
            profile::FactSource::Catalog => Self::Catalog,
            profile::FactSource::SimilarName => Self::SimilarName,
            profile::FactSource::NameRule => Self::NameRule,
            profile::FactSource::Default => Self::Default,
        }
    }
}
