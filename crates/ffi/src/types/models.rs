//! Models: local models, usage and prices, providers and the model pickers.

use roci_ai::providers as ai_providers;
use roci_core::models::registry::{self, profile, records, report, sources, spine};
use roci_core::models::{pricing, usage};
use roci_core::settings::{engine as core_engine, providers as core_providers};

use super::convert_all;

/// One curated local model and its state.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LocalModelInfo {
    pub id: String,
    pub name: String,
    /// Its Hugging Face repository (`org/name`) and that repository's page.
    pub repository: String,
    pub page_url: String,
    pub maker: String,
    pub kind: LocalModelKind,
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
            repository: model.repository,
            page_url: model.page_url,
            maker: model.maker,
            kind: model.kind.into(),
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

impl From<pricing::ModelPrice> for ModelPrice {
    fn from(price: pricing::ModelPrice) -> Self {
        Self {
            input_per_1m: price.input_per_1m,
            output_per_1m: price.output_per_1m,
            per_minute: price.per_minute,
            cache_read_per_1m: price.cache_read_per_1m,
            cache_write_per_1m: price.cache_write_per_1m,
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
    /// Can run now; otherwise listed under "Needs setup" with what it needs.
    pub ready: bool,
    pub step: Option<SetupStep>,
    /// The Hugging Face org that made it, for its icon; None while Model Icons is off.
    pub maker: Option<String>,
    /// Its provider's logo tile; None: the neutral server glyph.
    pub logo: Option<String>,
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
            step: choice.step.map(Into::into),
            maker: choice.maker,
            logo: choice.logo,
            profile: choice.profile.map(Into::into),
        }
    }
}

/// What a model that can't run yet needs first; the app words it and runs it where it can.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum SetupStep {
    /// Its provider has no API key.
    AddApiKey { provider: String, title: String },
    /// A model on this device, not downloaded yet.
    Download { model: String, bytes: u64 },
    /// Speech Recognition access, not granted yet.
    AllowSpeechRecognition,
    /// Apple's speech model for the spoken language, not downloaded yet.
    DownloadSpeechLanguage,
    /// Hex isn't running.
    OpenHex,
    /// Hex runs but has no speech model.
    DownloadInHex,
    /// This Mac can't run it.
    Unavailable,
}

impl From<records::SetupStep> for SetupStep {
    fn from(step: records::SetupStep) -> Self {
        use records::SetupStep as S;
        match step {
            S::AddApiKey { provider, title } => Self::AddApiKey { provider, title },
            S::Download { model, bytes } => Self::Download { model, bytes },
            S::AllowSpeechRecognition => Self::AllowSpeechRecognition,
            S::DownloadSpeechLanguage => Self::DownloadSpeechLanguage,
            S::OpenHex => Self::OpenHex,
            S::DownloadInHex => Self::DownloadInHex,
            S::Unavailable => Self::Unavailable,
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

// ── Settings › Providers ──

/// Settings › Providers: the cloud catalog (then remote Ollama, then other saved services), and the servers.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ProviderSettings {
    pub providers: Vec<ProviderSetting>,
    pub servers: Vec<ProviderSetting>,
    /// The apps a server can be named as, in order.
    pub server_apps: Vec<ServerAppOption>,
}

/// An app a server can be named as.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ServerAppOption {
    pub id: String,
    pub title: String,
    /// None: the neutral server glyph.
    pub logo: Option<String>,
}

impl From<roci_api::ProviderSettings> for ProviderSettings {
    fn from(settings: roci_api::ProviderSettings) -> Self {
        Self {
            providers: convert_all(settings.providers),
            servers: convert_all(settings.servers),
            server_apps: settings
                .server_apps
                .into_iter()
                .map(|app| ServerAppOption {
                    id: app.id,
                    title: app.title,
                    logo: app.logo,
                })
                .collect(),
        }
    }
}

/// One provider as Settings › Providers shows it: the catalog's facts, its saved row read, and its status.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ProviderSetting {
    pub provider: String,
    pub kind: ProviderKind,
    pub title: String,
    /// Its logo tile's key; nil: the neutral server glyph.
    pub logo: Option<String>,
    /// A server's `host:port`.
    pub host: Option<String>,
    /// A server's app id, fixed for a known port's server.
    pub server_app: Option<String>,
    /// A known app's port: its app can't be changed.
    pub known_server: bool,
    /// It has a saved row.
    pub saved: bool,
    pub active: bool,
    /// The saved key, opened.
    pub api_key: Option<String>,
    /// The base URL as saved; nil: the default.
    pub base_url: Option<String>,
    /// A known server's own address.
    pub default_base_url: Option<String>,
    pub needs_key: bool,
    pub testable: bool,
    pub browse_url: Option<String>,
    /// Where the user gets an API key.
    pub keys_url: Option<String>,
    pub status: ProviderStatus,
    pub check: Option<ConnectionCheck>,
    pub models: Vec<ProviderModel>,
}

impl From<roci_api::ProviderSetting> for ProviderSetting {
    fn from(setting: roci_api::ProviderSetting) -> Self {
        Self {
            provider: setting.provider,
            kind: setting.kind.into(),
            title: setting.title,
            logo: setting.logo,
            host: setting.host,
            server_app: setting.server_app,
            known_server: setting.known_server,
            saved: setting.saved,
            active: setting.active,
            api_key: setting.api_key,
            base_url: setting.base_url,
            default_base_url: setting.default_base_url,
            needs_key: setting.needs_key,
            testable: setting.testable,
            browse_url: setting.browse_url,
            keys_url: setting.keys_url,
            status: setting.status.into(),
            check: setting.check.map(Into::into),
            models: convert_all(setting.models),
        }
    }
}

/// Where a provider runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ProviderKind {
    Cloud,
    /// An OpenAI-compatible server the user runs.
    Server,
    OnDevice,
}

impl From<sources::ProviderKind> for ProviderKind {
    fn from(kind: sources::ProviderKind) -> Self {
        match kind {
            sources::ProviderKind::Cloud => Self::Cloud,
            sources::ProviderKind::Server => Self::Server,
            sources::ProviderKind::OnDevice => Self::OnDevice,
        }
    }
}

/// A provider's state; the app words and colours it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ProviderStatus {
    Off,
    NeedsKey,
    NeedsBaseUrl,
    CantConnect,
    On,
    NotRunning,
    Models {
        count: u64,
    },
    /// Not probed this time: keep the last probe's status.
    Unchecked,
}

impl From<core_providers::ProviderStatus> for ProviderStatus {
    fn from(status: core_providers::ProviderStatus) -> Self {
        use core_providers::ProviderStatus as S;
        match status {
            S::Off => Self::Off,
            S::NeedsKey => Self::NeedsKey,
            S::NeedsBaseUrl => Self::NeedsBaseUrl,
            S::CantConnect => Self::CantConnect,
            S::On => Self::On,
            S::NotRunning => Self::NotRunning,
            S::Models { count } => Self::Models { count },
            S::Unchecked => Self::Unchecked,
        }
    }
}

/// The last Test Connection: when (Unix ms), and how many models it listed or why it failed.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ConnectionCheck {
    pub ok: bool,
    pub at: i64,
    pub models: Option<u64>,
    pub failure: Option<ConnectionFailure>,
}

impl From<core_providers::ConnectionCheck> for ConnectionCheck {
    fn from(check: core_providers::ConnectionCheck) -> Self {
        Self {
            ok: check.ok,
            at: check.at,
            models: check.models,
            failure: check.failure.map(Into::into),
        }
    }
}

/// Why Test Connection failed.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum ConnectionFailure {
    Unauthorized,
    Forbidden,
    NotFound,
    Network {
        base_url: String,
    },
    /// In the provider's words.
    Other {
        message: String,
    },
}

impl From<core_providers::ConnectionFailure> for ConnectionFailure {
    fn from(failure: core_providers::ConnectionFailure) -> Self {
        use core_providers::ConnectionFailure as F;
        match failure {
            F::Unauthorized => Self::Unauthorized,
            F::Forbidden => Self::Forbidden,
            F::NotFound => Self::NotFound,
            F::Network { base_url } => Self::Network { base_url },
            F::Other { message } => Self::Other { message },
        }
    }
}

/// A model saved on a provider, as its row shows it.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ProviderModel {
    pub id: String,
    /// The name shown.
    pub name: String,
    /// The user's rename.
    pub display_name: Option<String>,
    pub features: Vec<ShownFeature>,
    pub overrides: ModelOverrides,
}

impl From<roci_api::ProviderModel> for ProviderModel {
    fn from(model: roci_api::ProviderModel) -> Self {
        Self {
            id: model.id,
            name: model.name,
            display_name: model.display_name,
            features: convert_all(model.features),
            overrides: model.overrides.into(),
        }
    }
}

/// What a model can do beyond text in and out (chips, menu lines).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ModelFeature {
    Vision,
    Audio,
    Video,
    Pdf,
    Tools,
    Thinking,
}

impl From<profile::ModelFeature> for ModelFeature {
    fn from(feature: profile::ModelFeature) -> Self {
        use profile::ModelFeature as F;
        match feature {
            F::Vision => Self::Vision,
            F::Audio => Self::Audio,
            F::Video => Self::Video,
            F::Pdf => Self::Pdf,
            F::Tools => Self::Tools,
            F::Thinking => Self::Thinking,
        }
    }
}

impl From<ModelFeature> for profile::ModelFeature {
    fn from(feature: ModelFeature) -> Self {
        match feature {
            ModelFeature::Vision => Self::Vision,
            ModelFeature::Audio => Self::Audio,
            ModelFeature::Video => Self::Video,
            ModelFeature::Pdf => Self::Pdf,
            ModelFeature::Tools => Self::Tools,
            ModelFeature::Thinking => Self::Thinking,
        }
    }
}

/// A feature a model has, marked when it rests on a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ShownFeature {
    pub feature: ModelFeature,
    pub guessed: bool,
}

impl From<profile::ShownFeature> for ShownFeature {
    fn from(shown: profile::ShownFeature) -> Self {
        Self {
            feature: shown.feature.into(),
            guessed: shown.guessed,
        }
    }
}

/// One change to a provider (Settings › Providers); the rest of its row is kept.
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum ProviderChange {
    SetActive {
        provider: String,
        on: bool,
    },
    /// The first key turns the provider on; an empty key removes it. Clears the connection check.
    SetApiKey {
        provider: String,
        key: String,
    },
    /// nil or empty: the default. Clears the connection check.
    SetBaseUrl {
        provider: String,
        url: Option<String>,
    },
    /// A server's app id; nil: unnamed.
    SetServerApp {
        provider: String,
        app: Option<String>,
    },
    AddModel {
        provider: String,
        model: String,
    },
    RemoveModel {
        provider: String,
        model: String,
    },
    /// nil or empty: its own name again.
    RenameModel {
        provider: String,
        model: String,
        name: Option<String>,
    },
    /// nil: back to what the sources say.
    SetModelOverride {
        provider: String,
        model: String,
        feature: ModelFeature,
        value: Option<bool>,
    },
    /// The user's price for a model, per million tokens and per minute of audio; all three nil clears it. A set price
    /// also prices the model's earlier calls.
    SetModelPrice {
        provider: String,
        model: String,
        input_per_1m: Option<f64>,
        output_per_1m: Option<f64>,
        per_minute: Option<f64>,
    },
}

impl From<ProviderChange> for core_providers::ProviderChange {
    fn from(change: ProviderChange) -> Self {
        match change {
            ProviderChange::SetActive { provider, on } => Self::SetActive { provider, on },
            ProviderChange::SetApiKey { provider, key } => Self::SetApiKey { provider, key },
            ProviderChange::SetBaseUrl { provider, url } => Self::SetBaseUrl { provider, url },
            ProviderChange::SetServerApp { provider, app } => Self::SetServerApp { provider, app },
            ProviderChange::AddModel { provider, model } => Self::AddModel { provider, model },
            ProviderChange::RemoveModel { provider, model } => Self::RemoveModel { provider, model },
            ProviderChange::RenameModel { provider, model, name } => Self::RenameModel { provider, model, name },
            ProviderChange::SetModelOverride {
                provider,
                model,
                feature,
                value,
            } => Self::SetModelOverride {
                provider,
                model,
                feature: feature.into(),
                value,
            },
            ProviderChange::SetModelPrice {
                provider,
                model,
                input_per_1m,
                output_per_1m,
                per_minute,
            } => Self::SetModelPrice {
                provider,
                model,
                input_per_1m,
                output_per_1m,
                per_minute,
            },
        }
    }
}

/// What Add Server did.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum AddServerOutcome {
    /// Saved (or saved already): its provider id.
    Saved { provider: String },
    /// Not an address.
    Invalid,
    /// Plain http to another computer.
    NeedsHttps,
    /// Nothing answered at the address.
    NoAnswer { base_url: String },
}

impl From<roci_api::AddServerOutcome> for AddServerOutcome {
    fn from(outcome: roci_api::AddServerOutcome) -> Self {
        use roci_api::AddServerOutcome as O;
        match outcome {
            O::Saved { provider } => Self::Saved { provider },
            O::Invalid => Self::Invalid,
            O::NeedsHttps => Self::NeedsHttps,
            O::NoAnswer { base_url } => Self::NoAnswer { base_url },
        }
    }
}

/// Settings › Providers › On this device › Memory: each value with the options offered (0 idle minutes: never;
/// 0 cache: off; 0 models: as many as fit).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EngineSettings {
    pub idle_minutes: u64,
    pub memory_margin_mib: u32,
    pub cache_ram_mib: u32,
    pub models_max: u32,
    pub idle_minutes_options: Vec<u64>,
    pub memory_margin_mib_options: Vec<u32>,
    pub cache_ram_mib_options: Vec<u32>,
    pub models_max_options: Vec<u32>,
    /// The engine runs with older settings: Restart applies them.
    pub restart_pending: bool,
}

impl From<roci_api::EngineSettingsView> for EngineSettings {
    fn from(view: roci_api::EngineSettingsView) -> Self {
        Self {
            idle_minutes: view.idle_minutes,
            memory_margin_mib: view.memory_margin_mib,
            cache_ram_mib: view.cache_ram_mib,
            models_max: view.models_max,
            idle_minutes_options: view.idle_minutes_options,
            memory_margin_mib_options: view.memory_margin_mib_options,
            cache_ram_mib_options: view.cache_ram_mib_options,
            models_max_options: view.models_max_options,
            restart_pending: view.restart_pending,
        }
    }
}

/// One change to the engine's settings; each value one of its options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum EngineChange {
    SetIdleMinutes { minutes: u64 },
    SetMemoryMarginMib { mib: u32 },
    SetCacheRamMib { mib: u32 },
    SetModelsMax { count: u32 },
}

impl From<EngineChange> for core_engine::EngineChange {
    fn from(change: EngineChange) -> Self {
        match change {
            EngineChange::SetIdleMinutes { minutes } => Self::SetIdleMinutes(minutes),
            EngineChange::SetMemoryMarginMib { mib } => Self::SetMemoryMarginMib(mib),
            EngineChange::SetCacheRamMib { mib } => Self::SetCacheRamMib(mib),
            EngineChange::SetModelsMax { count } => Self::SetModelsMax(count),
        }
    }
}

/// How much `list_provider_settings` probes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ProviderScan {
    /// Nothing: instant (after a change); servers come back `Unchecked`.
    None,
    /// The saved servers.
    Saved,
    /// The saved servers and this device's known ports (Rescan).
    ThisDevice,
}

impl From<ProviderScan> for roci_api::ProviderScan {
    fn from(scan: ProviderScan) -> Self {
        match scan {
            ProviderScan::None => Self::None,
            ProviderScan::Saved => Self::Saved,
            ProviderScan::ThisDevice => Self::ThisDevice,
        }
    }
}

/// What an on-device model is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum LocalModelKind {
    /// Speech to text.
    Speech,
    /// Text to speech.
    Voice,
    /// Search's embeddings.
    Embedding,
    Chat,
}

impl From<roci_core::models::catalog::Kind> for LocalModelKind {
    fn from(kind: roci_core::models::catalog::Kind) -> Self {
        use roci_core::models::catalog::Kind as K;
        match kind {
            K::Speech => Self::Speech,
            K::Voice => Self::Voice,
            K::Embedding => Self::Embedding,
            K::Chat => Self::Chat,
        }
    }
}

impl From<usage::UsageBucketSize> for UsageBucketSize {
    fn from(size: usage::UsageBucketSize) -> Self {
        match size {
            usage::UsageBucketSize::Day => Self::Day,
            usage::UsageBucketSize::Month => Self::Month,
        }
    }
}

/// Which stretch of time the usage report covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum UsagePeriod {
    Week,
    Month,
    All,
}

impl From<UsagePeriod> for roci_api::UsagePeriod {
    fn from(period: UsagePeriod) -> Self {
        match period {
            UsagePeriod::Week => Self::Week,
            UsagePeriod::Month => Self::Month,
            UsagePeriod::All => Self::All,
        }
    }
}

/// What the report's parts are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum UsageSplit {
    Model,
    UseCase,
}

impl From<UsageSplit> for roci_api::UsageSplit {
    fn from(split: UsageSplit) -> Self {
        match split {
            UsageSplit::Model => Self::Model,
            UsageSplit::UseCase => Self::UseCase,
        }
    }
}

/// What the report leads with: cost when anything was priced, else requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum UsageMeasure {
    Cost,
    Requests,
}

/// A model's provider and name, as the app shows them.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct UsageModelName {
    /// `provider/model`: the model's id in the report and in Prices.
    pub key: String,
    pub provider: String,
    pub provider_title: String,
    pub model: String,
    pub label: String,
}

/// One model (`provider/model`) or use case in the report.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct UsagePart {
    pub key: String,
    /// None for a use case.
    pub model: Option<UsageModelName>,
    pub cost: f64,
    pub calls: i64,
    pub tokens: i64,
    /// Its lead measure (cost or requests).
    pub value: f64,
    /// Among the five named (coloured) parts; the rest add up to Other.
    pub named: bool,
}

/// One bucket: a local day, or a month for all time.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct UsageReportBucket {
    pub start_at: i64,
    pub started: bool,
    pub cost: f64,
    pub calls: i64,
    pub tokens: i64,
    /// The bucket's lead measure.
    pub value: f64,
    /// The lead measure of each named part, in the parts' order.
    pub named: Vec<f64>,
    pub other: f64,
}

/// Settings › Analytics: the usage report for one period.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct UsageReport {
    pub measure: UsageMeasure,
    pub bucket_size: UsageBucketSize,
    pub since_at: Option<i64>,
    pub until_at: i64,
    pub buckets: Vec<UsageReportBucket>,
    pub parts: Vec<UsagePart>,
    pub total: f64,
    pub average: f64,
    /// A fraction; None for all time or when the period before had none.
    pub change: Option<f64>,
    pub total_cost: f64,
    pub total_calls: i64,
    pub unpriced_calls: i64,
    pub calls_average: f64,
    pub busiest: Option<u32>,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cached_share: f64,
    pub tokens_average: f64,
    pub tools: u32,
    /// Models with no known price.
    pub unpriced_models: u32,
    pub never_used: bool,
}

impl From<roci_api::UsageReport> for UsageReport {
    fn from(report: roci_api::UsageReport) -> Self {
        Self {
            measure: report.measure.into(),
            bucket_size: report.bucket_size.into(),
            since_at: report.since_at,
            until_at: report.until_at,
            buckets: report
                .buckets
                .into_iter()
                .map(|bucket| UsageReportBucket {
                    start_at: bucket.start_at,
                    started: bucket.started,
                    cost: bucket.cost,
                    calls: bucket.calls,
                    tokens: bucket.tokens,
                    value: bucket.value,
                    named: bucket.named,
                    other: bucket.other,
                })
                .collect(),
            parts: report.parts.into_iter().map(Into::into).collect(),
            total: report.total,
            average: report.average,
            change: report.change,
            total_cost: report.total_cost,
            total_calls: report.total_calls,
            unpriced_calls: report.unpriced_calls,
            calls_average: report.calls_average,
            busiest: report.busiest.and_then(|index| u32::try_from(index).ok()),
            input_tokens: report.input_tokens,
            output_tokens: report.output_tokens,
            cached_share: report.cached_share,
            tokens_average: report.tokens_average,
            tools: u32::try_from(report.tools).unwrap_or(u32::MAX),
            unpriced_models: u32::try_from(report.unpriced_models).unwrap_or(u32::MAX),
            never_used: report.never_used,
        }
    }
}

/// Where a model's price comes from, in the order that decides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum PriceSource {
    /// It runs on this Mac or a server the user runs.
    Free,
    Yours,
    /// models.dev's.
    Catalog,
    None,
}

/// One model in Settings › Analytics › Prices.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PriceRow {
    pub name: UsageModelName,
    pub source: PriceSource,
    pub yours: Option<ModelPrice>,
    pub catalog: Option<ModelPrice>,
    /// Still saved on its provider, and not free: a price can be set.
    pub editable: bool,
}

impl From<roci_api::PriceRow> for PriceRow {
    fn from(row: roci_api::PriceRow) -> Self {
        Self {
            name: row.name.into(),
            source: match row.source {
                roci_api::PriceSource::Free => PriceSource::Free,
                roci_api::PriceSource::Yours => PriceSource::Yours,
                roci_api::PriceSource::Catalog => PriceSource::Catalog,
                roci_api::PriceSource::None => PriceSource::None,
            },
            yours: row.yours.map(Into::into),
            catalog: row.catalog.map(Into::into),
            editable: row.editable,
        }
    }
}

impl From<roci_api::UsageModelName> for UsageModelName {
    fn from(name: roci_api::UsageModelName) -> Self {
        Self {
            key: name.key,
            provider: name.provider,
            provider_title: name.provider_title,
            model: name.model,
            label: name.label,
        }
    }
}

/// Why a price can't be saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum PriceProblem {
    /// A rate is negative or not a number.
    NegativeRate,
    /// Only one of the input and output rates was given.
    RatesApart,
}

/// One bucket of a part page: when it starts, whether it has begun, and the part's lead measure in it.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct UsagePartBucket {
    pub start_at: i64,
    pub started: bool,
    pub value: f64,
}

/// Settings › Analytics › a model or use case in the period.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct UsagePartPage {
    pub measure: UsageMeasure,
    pub bucket_size: UsageBucketSize,
    pub buckets: Vec<UsagePartBucket>,
    pub total: f64,
    pub average: f64,
    /// Its use cases (a model) or its models (a use case), largest first.
    pub pairs: Vec<UsagePart>,
    pub calls: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub audio_seconds: f64,
    pub cost: f64,
    pub unpriced_calls: i64,
    /// The cost of a priced call; None when no call was priced.
    pub cost_per_request: Option<f64>,
    /// A model's price row; None for a use case.
    pub price: Option<PriceRow>,
}

impl From<roci_api::UsageMeasure> for UsageMeasure {
    fn from(measure: roci_api::UsageMeasure) -> Self {
        match measure {
            roci_api::UsageMeasure::Cost => Self::Cost,
            roci_api::UsageMeasure::Requests => Self::Requests,
        }
    }
}

impl From<roci_api::UsagePart> for UsagePart {
    fn from(part: roci_api::UsagePart) -> Self {
        Self {
            key: part.key,
            model: part.model.map(Into::into),
            cost: part.cost,
            calls: part.calls,
            tokens: part.tokens,
            value: part.value,
            named: part.named,
        }
    }
}

impl From<roci_api::UsagePartPage> for UsagePartPage {
    fn from(page: roci_api::UsagePartPage) -> Self {
        Self {
            measure: page.measure.into(),
            bucket_size: page.bucket_size.into(),
            buckets: page
                .buckets
                .into_iter()
                .map(|(start_at, started, value)| UsagePartBucket {
                    start_at,
                    started,
                    value,
                })
                .collect(),
            total: page.total,
            average: page.average,
            pairs: page.pairs.into_iter().map(Into::into).collect(),
            calls: page.calls,
            input_tokens: page.input_tokens,
            output_tokens: page.output_tokens,
            audio_seconds: page.audio_seconds,
            cost: page.cost,
            unpriced_calls: page.unpriced_calls,
            cost_per_request: page.cost_per_request,
            price: page.price.map(Into::into),
        }
    }
}
