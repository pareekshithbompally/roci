//! Models: local models, providers and the model pickers.

use roci_ai::providers as ai_providers;
use roci_core::models::registry::{records, sources, spine};
use roci_core::settings::{engine as core_engine, providers as core_providers};
use roci_core::speech::marks;

use super::{Capability, CapabilityToggle, ModelProfile, ShownCapabilities, convert_all};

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

/// What a read-aloud mark covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MarkUnit {
    Sentence,
    Word,
}

/// A stretch of spoken text and when it starts (ms from its chunk's start, or a saved file's).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SpeechMark {
    pub text: String,
    /// Where `text` starts in its chunk's text, in characters (a sentence: 0).
    pub offset: u32,
    pub at_ms: u64,
    pub unit: MarkUnit,
    /// Timed by the voice itself, not measured afterwards.
    pub native: bool,
}

impl From<marks::SpeechMark> for SpeechMark {
    fn from(mark: marks::SpeechMark) -> Self {
        Self {
            text: mark.text,
            offset: mark.offset,
            at_ms: mark.at_ms,
            unit: match mark.unit {
                marks::MarkUnit::Sentence => MarkUnit::Sentence,
                marks::MarkUnit::Word => MarkUnit::Word,
            },
            native: mark.source == marks::MarkSource::Native,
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

/// A model picker: each provider with its ready models and the ones that need setup.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GroupedChoices {
    /// Each provider, in the order the providers first appear.
    pub groups: Vec<ModelChoiceGroup>,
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
                    needs_setup: convert_all(group.needs_setup),
                })
                .collect(),
        }
    }
}

/// One provider's choices, under its name as the app shows it: the ready ones and those that need setup.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ModelChoiceGroup {
    pub provider: String,
    pub title: String,
    pub choices: Vec<ModelChoice>,
    pub needs_setup: Vec<ModelChoice>,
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
    pub capabilities: ShownCapabilities,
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
            capabilities: choice.capabilities.into(),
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
    pub capabilities: ShownCapabilities,
    /// Its ⋯ menu's corrections, each with whether the model has it now.
    pub corrections: Vec<CapabilityToggle>,
}

impl From<roci_api::ProviderModel> for ProviderModel {
    fn from(model: roci_api::ProviderModel) -> Self {
        Self {
            id: model.id,
            name: model.name,
            display_name: model.display_name,
            capabilities: model.capabilities.into(),
            corrections: convert_all(model.corrections),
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
        capability: Capability,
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
                capability,
                value,
            } => Self::SetModelOverride {
                provider,
                model,
                capability: capability.into(),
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
    /// Search's reranker (Refine results).
    Reranker,
    Chat,
}

impl From<roci_core::models::catalog::Kind> for LocalModelKind {
    fn from(kind: roci_core::models::catalog::Kind) -> Self {
        use roci_core::models::catalog::Kind as K;
        match kind {
            K::Speech => Self::Speech,
            K::Voice => Self::Voice,
            K::Embedding => Self::Embedding,
            K::Reranker => Self::Reranker,
            K::Chat => Self::Chat,
        }
    }
}
