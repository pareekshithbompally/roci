//! Models: local models, providers and the model pickers.

use serde::{Deserialize, Serialize};

use crate::{Capability, CapabilityToggle, ModelProfile, ShownCapabilities};

/// One curated local model and its state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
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

/// A voice an engine speaks in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct VoiceInfo {
    pub id: String,
    pub name: String,
    /// A quality note (Premium, Enhanced) where the system reports one.
    pub detail: Option<String>,
    /// The languages it is made for (`en-US`, `hi`); empty when its list doesn't say.
    pub languages: Vec<String>,
    pub origin: VoiceOrigin,
}

/// How a voice came to be listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum VoiceOrigin {
    Listed,
    /// The user made it at the company.
    Own,
    /// The user typed its id: it isn't in Roci's list.
    Typed,
}

/// Who says which voices there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum VoiceSource {
    /// This Mac: all there are.
    Device,
    /// Roci's own list, as the company has none to ask for: another id may work too.
    BuiltIn,
    /// The company, asked at `fetched_at` (Unix ms); none: not yet, so only its default is known.
    Company { fetched_at: Option<i64> },
}

/// The voices an engine speaks in, its default first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct VoiceList {
    pub voices: Vec<VoiceInfo>,
    pub source: VoiceSource,
    /// The chosen voice, when it is no longer offered: it is kept until the user picks another.
    pub gone: Option<VoiceInfo>,
}

/// What a read-aloud mark covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum MarkUnit {
    Sentence,
    Word,
}

/// A stretch of spoken text and when it starts (ms from its chunk's start, or a saved file's).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct SpeechMark {
    pub text: String,
    /// Where `text` starts in its chunk's text, in characters (a sentence: 0).
    pub offset: u32,
    pub at_ms: u64,
    pub unit: MarkUnit,
    /// Timed by the voice itself, not measured afterwards.
    pub native: bool,
}

/// What a model picker is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ModelJob {
    Chat,
    Transcribe,
    Speak,
    Image,
    Embed,
}

/// A model picker: each provider with its ready models and the ones that need setup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct GroupedChoices {
    /// Each provider, in the order the providers first appear.
    pub groups: Vec<ModelChoiceGroup>,
}

/// One provider's choices, under its name as the app shows it: the ready ones and those that need setup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ModelChoiceGroup {
    pub provider: String,
    pub title: String,
    /// Where it runs; None from a computer too old to say.
    #[serde(default)]
    pub kind: Option<ProviderKind>,
    pub choices: Vec<ModelChoice>,
    pub needs_setup: Vec<ModelChoice>,
}

/// One entry in a model picker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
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

/// What a model that can't run yet needs first; the app words it and runs it where it can.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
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

// ── Settings › Providers ──

/// Settings › Providers: the cloud catalog (then remote Ollama, then other saved services), and the servers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ProviderSettings {
    pub providers: Vec<ProviderSetting>,
    pub servers: Vec<ProviderSetting>,
    /// The apps a server can be named as, in order.
    pub server_apps: Vec<ServerAppOption>,
}

/// An app a server can be named as.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ServerAppOption {
    pub id: String,
    pub title: String,
    /// None: the neutral server glyph.
    pub logo: Option<String>,
}

/// One provider as Settings › Providers shows it: the catalog's facts, its saved row read, and its status.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ProviderSetting {
    pub provider: String,
    pub kind: ProviderKind,
    pub title: String,
    /// Its logo tile's key; nil: the neutral server glyph.
    pub logo: Option<String>,
    /// A server's `host:port`.
    pub host: Option<String>,
    /// A server's app id.
    pub server_app: Option<String>,
    /// Its port or its own answers prove its app: the user has nothing to choose.
    pub app_is_proven: bool,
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

/// Where a provider runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ProviderKind {
    Cloud,
    /// An OpenAI-compatible server the user runs.
    Server,
    OnDevice,
}

/// A provider's state; the app words and colours it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ProviderStatus {
    /// Off, and without what it needs to be switched on.
    NotSetUp,
    /// Set up, and switched off.
    Off,
    NeedsKey,
    NeedsBaseUrl,
    CantConnect,
    On,
}

/// The last Test Connection: when (Unix ms), and how many models it listed or why it failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ConnectionCheck {
    pub ok: bool,
    pub at: i64,
    pub models: Option<u64>,
    pub failure: Option<ConnectionFailure>,
}

/// Why Test Connection failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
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

/// A model saved on a provider, as its row shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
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

/// One change to a provider (Settings › Providers); the rest of its row is kept.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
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
    /// The user's price for a model, per million tokens and per minute of audio; all three nil clears it.
    SetModelPrice {
        provider: String,
        model: String,
        input_per_1m: Option<f64>,
        output_per_1m: Option<f64>,
        per_minute: Option<f64>,
    },
}

/// What Add Server did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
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

/// Settings › Providers › On this device › Memory: each value with the options offered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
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

/// One change to the engine's settings; each value one of its options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum EngineChange {
    SetIdleMinutes { minutes: u64 },
    SetMemoryMarginMib { mib: u32 },
    SetCacheRamMib { mib: u32 },
    SetModelsMax { count: u32 },
}

/// How much `list_provider_settings` probes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ProviderScan {
    /// Nothing: instant (after a change); servers come back `Unchecked`.
    None,
    /// The saved servers.
    Saved,
    /// The saved servers and this device's known ports (Rescan).
    ThisDevice,
}

/// What an on-device model is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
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
