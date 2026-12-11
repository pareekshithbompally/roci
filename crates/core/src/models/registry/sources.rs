//! Model sources: the saved providers plus the built-in ones (Apple Intelligence while on, chat models on this device),
//! a saved selection resolved to the provider and model to call with its key and base URL, and provider names.

use reqwest::Url;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::keys::parse_model_key;
use super::report::ModelReport;
use super::spine::Modality;
use super::{ModelProvider, SavedModel, SettingValues};
use crate::models::catalog::Kind;
use crate::models::status::ModelStatus;
use crate::settings::SettingKey;
use crate::settings::integrations::{IntegrationKind, is_integration_on};

/// The on-device provider: every model on this device belongs to it, in Providers and every picker.
pub const ON_DEVICE_PROVIDER: &str = "on-device";
/// Its name in Providers and every picker.
const ON_DEVICE_TITLE: &str = "On this device";
/// What a server you run (Ollama, LM Studio …) has its provider id start with.
pub const LOCAL_PROVIDER_PREFIX: &str = "local:";

/// Apple Intelligence as a provider: no key, one model.
pub const APPLE_INTELLIGENCE_PROVIDER: &str = "apple-intelligence";
pub const APPLE_INTELLIGENCE_MODEL: &str = "apple-intelligence";
const APPLE_INTELLIGENCE_NAME: &str = "Apple Intelligence";
/// Apple Intelligence exists on Apple's platforms only.
const HAS_APPLE_INTELLIGENCE: bool = cfg!(any(target_os = "macos", target_os = "ios"));

// ── The provider catalog ────────────────────────────────────────
// Every provider the app offers, with what Settings › Providers shows and the rules each follows. Help text and labels
// are the app's (docs/adr/0007); titles here are names, the same in every language.

/// Where a provider runs, as Settings › Providers groups it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    /// A hosted service reached with the user's key.
    Cloud,
    /// An OpenAI-compatible server the user runs (`local:…`).
    Server,
    /// Models on this device.
    OnDevice,
}

/// One provider of the catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderEntry {
    pub id: &'static str,
    pub title: &'static str,
    /// Its logo tile's key.
    pub logo: &'static str,
    pub kind: ProviderKind,
    /// Its API's base URL: fixed (any other endpoint is added as a server).
    pub default_base_url: Option<&'static str>,
    /// Calls need an API key.
    pub needs_key: bool,
    /// Where its models are browsed (Browse Models).
    pub browse_url: Option<&'static str>,
    /// Where the user gets an API key (the key field's help).
    pub keys_url: Option<&'static str>,
    /// Test Connection lists its models.
    pub testable: bool,
}

/// Ollama's hosted API (Ollama (Remote)); Ollama on this device is a local server, `local:ollama`.
pub const REMOTE_OLLAMA_PROVIDER: &str = "ollama";

const fn cloud(
    id: &'static str,
    title: &'static str,
    default_base_url: &'static str,
    browse_url: &'static str,
    keys_url: &'static str,
) -> ProviderEntry {
    ProviderEntry {
        id,
        title,
        logo: id,
        kind: ProviderKind::Cloud,
        default_base_url: Some(default_base_url),
        needs_key: true,
        browse_url: Some(browse_url),
        keys_url: Some(keys_url),
        testable: true,
    }
}

/// The catalog in Settings' order.
pub const PROVIDERS: &[ProviderEntry] = &[
    cloud(
        "openai",
        "OpenAI",
        "https://api.openai.com/v1",
        "https://developers.openai.com/api/docs/models",
        "https://platform.openai.com/account/api-keys",
    ),
    cloud(
        "anthropic",
        "Anthropic",
        "https://api.anthropic.com/v1",
        "https://platform.claude.com/docs/en/models/overview",
        "https://console.anthropic.com/settings/keys",
    ),
    cloud(
        "gemini",
        "Gemini",
        "https://generativelanguage.googleapis.com/v1beta",
        "https://aistudio.google.com/docs/models",
        "https://aistudio.google.com/apikey",
    ),
    cloud(
        "openrouter",
        "OpenRouter",
        "https://openrouter.ai/api/v1",
        "https://openrouter.ai/models",
        "https://openrouter.ai/settings/keys",
    ),
    cloud(
        "mistral",
        "Mistral AI",
        "https://api.mistral.ai/v1",
        "https://docs.mistral.ai/models",
        "https://console.mistral.ai/api-keys/",
    ),
    cloud(
        "groq",
        "Groq",
        "https://api.groq.com/openai/v1",
        "https://console.groq.com/docs/models",
        "https://console.groq.com/keys",
    ),
    // Ollama's hosted models through its OpenAI-compatible API (docs.ollama.com/api/openai-compatibility). Ollama on
    // this device, or on another computer, is a server (`local:…`).
    ProviderEntry {
        logo: "ollama",
        ..cloud(
            REMOTE_OLLAMA_PROVIDER,
            "Ollama (Remote)",
            "https://ollama.com/v1",
            "https://ollama.com/search?c=cloud",
            "https://ollama.com/settings/keys",
        )
    },
];

/// A catalog provider by id.
/// This Mac's logo tile, for on-device models.
const ON_DEVICE_LOGO: &str = "device-mac";

/// A provider's logo tile key: its catalog entry's, its server app's, this Mac's; None for a server no app names (the
/// neutral server glyph).
pub fn get_provider_logo(provider: &str, providers: &[ModelProvider]) -> Option<String> {
    if is_local_provider(provider) {
        let named = providers
            .iter()
            .find(|p| p.provider == provider)
            .and_then(|p| p.server_app.as_deref());
        return find_server_app(provider, named)
            .and_then(|app| app.logo)
            .map(str::to_string);
    }
    if provider == ON_DEVICE_PROVIDER {
        return Some(ON_DEVICE_LOGO.into());
    }
    Some(
        find_provider_entry(provider)
            .map_or(provider, |entry| entry.logo)
            .to_string(),
    )
}

/// Whether a provider's calls need an API key: not on this Mac, not a server the user runs (a key there is optional),
/// not a catalog provider that works without one.
pub fn needs_api_key(provider: &str) -> bool {
    ![APPLE_INTELLIGENCE_PROVIDER, ON_DEVICE_PROVIDER].contains(&provider)
        && !is_local_provider(provider)
        && find_provider_entry(provider).is_none_or(|entry| entry.needs_key)
}

pub fn find_provider_entry(provider: &str) -> Option<&'static ProviderEntry> {
    PROVIDERS.iter().find(|entry| entry.id == provider)
}

/// Where a provider runs: the catalog's kind, a server for `local:…`, on this device for the built-in ones, else a
/// cloud service the app doesn't list (saved by the old app).
pub fn get_provider_kind(provider: &str) -> ProviderKind {
    if let Some(entry) = find_provider_entry(provider) {
        return entry.kind;
    }
    if is_local_provider(provider) {
        return ProviderKind::Server;
    }
    match provider {
        ON_DEVICE_PROVIDER | APPLE_INTELLIGENCE_PROVIDER => ProviderKind::OnDevice,
        _ => ProviderKind::Cloud,
    }
}

/// Speech services on hold (docs/adr/0016): their saved rows stay in the database, untouched, and are never shown.
pub const HIDDEN_PROVIDERS: &[&str] = &["deepgram", "elevenlabs"];

/// An app that serves models (Ollama, LM Studio, llama.cpp …).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerApp {
    pub id: &'static str,
    pub title: &'static str,
    /// Its logo tile's key; None: the neutral server glyph.
    pub logo: Option<&'static str>,
    /// Takes a JSON schema but some of its models don't hold replies to it: the schema also goes into the instructions.
    pub ignores_schema: bool,
}

const fn server_app(id: &'static str, title: &'static str, logo: Option<&'static str>) -> ServerApp {
    ServerApp {
        id,
        title,
        logo,
        ignores_schema: false,
    }
}

/// Every server app a user can name their server as, in picker order.
pub const SERVER_APPS: &[ServerApp] = &[
    server_app("llama", "Llama", Some("meta")),
    server_app("llamacpp", "llama.cpp", Some("llamacpp")),
    // Its cloud and MLX-engine models ignore a schema; its docs advise putting the schema in the prompt too.
    ServerApp {
        ignores_schema: true,
        ..server_app("ollama", "Ollama", Some("ollama"))
    },
    server_app("lmstudio", "LM Studio", Some("lmstudio")),
    server_app("vllm", "vLLM", Some("vllm")),
    server_app("jan", "Jan", Some("jan")),
    server_app("koboldcpp", "KoboldCpp", None),
    server_app("sglang", "SGLang", Some("sglang")),
];

/// The server apps that get a default set when set up and running: llama.cpp's llama-server, Ollama, LM Studio.
pub const DEFAULT_SET_SERVER_APPS: &[&str] = &["llamacpp", "ollama", "lmstudio"];

/// Whether a saved server runs on this Mac and is one of `DEFAULT_SET_SERVER_APPS` (by its known port or named app).
pub fn is_default_set_server(provider: &ModelProvider) -> bool {
    let here = Url::parse(&read_provider_credentials(provider).1)
        .ok()
        .and_then(|url| url.host_str().map(is_loopback))
        .unwrap_or(false);
    here && find_server_app(&provider.provider, provider.server_app.as_deref())
        .is_some_and(|app| DEFAULT_SET_SERVER_APPS.contains(&app.id))
}

/// A known server app on its default port, scanned on this device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalServerEntry {
    pub id: &'static str,
    pub server_app: &'static str,
    pub port: u16,
    /// GET path only this engine serves; None when the port alone identifies it, or its own list format proves it.
    pub fingerprint: Option<&'static str>,
}

impl LocalServerEntry {
    /// Its API base URL on this device.
    pub fn base_url(&self) -> String {
        format!("http://{LOCAL_SERVER_HOST}:{}{LOCAL_SERVER_API_PATH}", self.port)
    }
}

// Default ports from each engine's docs. llama.cpp's llama-server port is also LocalAI's and MLX's; anything else
// answering there shows as a generic local server.
/// Ollama on this device (its known port).
pub const LOCAL_OLLAMA_PROVIDER: &str = "local:ollama";

pub const LOCAL_SERVERS: &[LocalServerEntry] = &[
    LocalServerEntry {
        id: LOCAL_OLLAMA_PROVIDER,
        server_app: "ollama",
        port: 11434,
        fingerprint: None,
    },
    LocalServerEntry {
        id: "local:lmstudio",
        server_app: "lmstudio",
        port: 1234,
        fingerprint: None,
    },
    LocalServerEntry {
        id: "local:vllm",
        server_app: "vllm",
        port: 8000,
        fingerprint: Some("/version"),
    },
    LocalServerEntry {
        id: "local:jan",
        server_app: "jan",
        port: 1337,
        fingerprint: None,
    },
    LocalServerEntry {
        id: "local:llamacpp",
        server_app: "llamacpp",
        port: 8080,
        fingerprint: Some("/props"),
    },
    LocalServerEntry {
        id: "local:koboldcpp",
        server_app: "koboldcpp",
        port: 5001,
        fingerprint: Some("/api/extra/version"),
    },
];

/// A known server by its provider id.
pub fn find_local_server(provider: &str) -> Option<&'static LocalServerEntry> {
    LOCAL_SERVERS.iter().find(|entry| entry.id == provider)
}

/// A server app by id.
pub fn find_server_app_by_id(id: &str) -> Option<&'static ServerApp> {
    SERVER_APPS.iter().find(|app| app.id == id)
}

/// A local server's app: fixed for a known port's server, else the one the user named it as (`server_app`); none for
/// any other provider.
pub fn find_server_app(provider: &str, server_app: Option<&str>) -> Option<&'static ServerApp> {
    if !is_local_provider(provider) {
        return None;
    }
    find_server_app_by_id(find_local_server(provider).map(|s| s.server_app).or(server_app)?)
}

// ── Server addresses ────────────────────────────────────────────

const LOCAL_SERVER_HOST: &str = "127.0.0.1";
/// OpenAI-compatible API path served by every supported engine.
const LOCAL_SERVER_API_PATH: &str = "/v1";
/// This device's own addresses: the only ones reached over plain http.
const LOOPBACK_HOSTS: &[&str] = &["localhost", "127.0.0.1", "[::1]"];

/// Whether `hostname` is this device.
pub fn is_loopback(hostname: &str) -> bool {
    LOOPBACK_HOSTS.contains(&hostname)
}

/// A host a server can be at: `localhost`, an IP address, or a name with a dot (a bare word is a typo, not a host).
fn is_server_host(hostname: &str) -> bool {
    hostname == "localhost" || hostname.contains('.') || hostname.contains(':') || hostname.starts_with('[')
}

/// A plain-http address of another computer: servers elsewhere are reached only over https.
pub fn needs_https(base_url: &str) -> bool {
    Url::parse(base_url).is_ok_and(|url| url.scheme() == "http" && !url.host_str().is_some_and(is_loopback))
}

/// A typed server address as a base URL (`localhost:9000` → `http://localhost:9000/v1`, `my-mac.ts.net` →
/// `https://my-mac.ts.net/v1`: no scheme means http for this device, https for any other); None if not an address.
pub fn normalize_local_url(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let typed_scheme = trimmed.starts_with("http://") || trimmed.starts_with("https://");
    let mut url = if typed_scheme {
        Url::parse(trimmed)
    } else {
        Url::parse(&format!("http://{trimmed}"))
    }
    .ok()?;
    let host = url.host_str()?.to_string();
    if !is_server_host(&host) {
        return None;
    }
    if !typed_scheme && !is_loopback(&host) {
        url.set_scheme("https").ok()?;
    }
    let path = url.path().trim_end_matches('/');
    let path = if path.is_empty() { LOCAL_SERVER_API_PATH } else { path };
    Some(format!("{}{path}", url.origin().ascii_serialization()))
}

/// Why a server address can't be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AddressProblem {
    /// Not an address.
    Invalid,
    /// Plain http to another computer.
    NeedsHttps,
}

/// A server address (Add Server, a server's or remote Ollama's base URL) as the base URL to save, or why it can't be.
pub fn check_server_address(input: &str) -> Result<String, AddressProblem> {
    let base_url = normalize_local_url(input).ok_or(AddressProblem::Invalid)?;
    if needs_https(&base_url) {
        return Err(AddressProblem::NeedsHttps);
    }
    Ok(base_url)
}

/// Where a server is (`http://localhost:9931/v1` → `localhost:9931`), shown under its name.
pub fn get_server_host(base_url: &str) -> Option<String> {
    let url = Url::parse(base_url).ok()?;
    let host = url.host_str()?;
    Some(match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_string(),
    })
}

/// The Hugging Face org that made a model on this device or on a server (`hf.co/unsloth/Qwen3-8B-GGUF` → `unsloth`),
/// for its icon; None for a cloud model or an id with no org.
pub fn find_model_maker(provider: &str, model_id: &str) -> Option<String> {
    if provider == ON_DEVICE_PROVIDER {
        return crate::models::catalog::find_model(model_id)
            .ok()
            .map(|m| m.maker.to_string());
    }
    if !is_local_provider(provider) {
        return None;
    }
    let repo = ["hf.co/", "huggingface.co/"]
        .iter()
        .find_map(|host| model_id.strip_prefix(host))
        .unwrap_or(model_id);
    let org = repo.split_once('/')?.0.trim_start_matches('~');
    (!org.is_empty()).then(|| org.to_string())
}

/// Servers the user runs (`local:ollama`, `local:mac-mini.tailnet.ts.net`), on this Mac or another computer.
pub fn is_local_provider(provider: &str) -> bool {
    provider.starts_with(LOCAL_PROVIDER_PREFIX)
}

/// An Ollama server's name (`local:ollama` and any server named as Ollama), apart from Ollama (Remote).
const LOCAL_OLLAMA_TITLE: &str = "Ollama (Local)";

/// A provider's name as the user reads it; `providers` names a server's app.
pub fn get_provider_title(provider: &str, providers: &[ModelProvider]) -> String {
    if provider.is_empty() {
        return "Unknown".into();
    }
    if let Some(server) = provider.strip_prefix(LOCAL_PROVIDER_PREFIX) {
        let named = providers
            .iter()
            .find(|p| p.provider == provider)
            .and_then(|p| p.server_app.as_deref());
        return match find_server_app(provider, named) {
            // Beside Ollama (Remote), Ollama on a server is told apart.
            Some(app) if app.id == "ollama" => LOCAL_OLLAMA_TITLE.to_string(),
            Some(app) => app.title.to_string(),
            None => server.to_string(),
        };
    }
    if let Some(entry) = find_provider_entry(provider) {
        return entry.title.into();
    }
    match provider {
        ON_DEVICE_PROVIDER => ON_DEVICE_TITLE.into(),
        APPLE_INTELLIGENCE_PROVIDER => APPLE_INTELLIGENCE_NAME.into(),
        // Hidden, but named where earlier use shows them.
        "deepgram" => "Deepgram".into(),
        "elevenlabs" => "ElevenLabs".into(),
        _ => {
            let mut chars = provider.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().chain(chars).collect())
                .unwrap_or_default()
        }
    }
}

/// The provider settings field that holds its base URL (`settings[]`, as the old app saved it).
pub const BASE_URL_SETTING: &str = "base-url";

/// A provider's API key and base URL: the settings rows win over the stored fields; a catalog provider's base URL is
/// its fixed one.
pub fn read_provider_credentials(provider: &ModelProvider) -> (String, String) {
    let value_of = |key: &str| {
        provider
            .settings
            .iter()
            .find(|s| s["key"].as_str() == Some(key))
            .map(|s| &s["controller_props"]["value"])
            .filter(|v| is_truthy(v))
            .and_then(Value::as_str)
    };
    let api_key = value_of(crate::secrets::KEY_SETTING).or(provider.api_key.as_deref().filter(|k| !k.is_empty()));
    // A catalog provider's endpoint is fixed; a server's (or a service the catalog doesn't list) is the one saved.
    let base_url = get_default_base_url(&provider.provider)
        .or_else(|| value_of(BASE_URL_SETTING))
        .or(provider.base_url.as_deref().filter(|u| !u.is_empty()));
    (
        api_key.unwrap_or_default().to_string(),
        base_url.unwrap_or_default().to_string(),
    )
}

/// JavaScript's truthiness for a settings value (`value || fallback`).
fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// A model resolved to call: its provider, key and base URL.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ResolvedModel {
    pub model_id: String,
    pub provider: String,
    pub api_key: String,
    pub base_url: String,
    pub model: SavedModel,
    pub provider_config: ModelProvider,
}

impl ResolvedModel {
    /// Whether calls need an API key.
    pub fn requires_api_key(&self) -> bool {
        needs_api_key(&self.provider)
    }
}

/// A saved selection (`provider::model`) resolved on its own provider; None when that provider is off or no longer lists
/// it.
pub fn resolve_model(key: Option<&str>, providers: &[ModelProvider]) -> Option<ResolvedModel> {
    let selected = key.and_then(parse_model_key)?;
    let provider = providers.iter().find(|p| p.active && p.provider == selected.provider)?;
    let model = provider.models.iter().find(|m| m.id == selected.model)?;
    let (api_key, base_url) = read_provider_credentials(provider);
    Some(ResolvedModel {
        model_id: model.id.clone(),
        provider: provider.provider.clone(),
        api_key,
        base_url,
        model: model.clone(),
        provider_config: provider.clone(),
    })
}

/// The catalog's base URL for a provider that has one.
pub fn get_default_base_url(provider: &str) -> Option<&'static str> {
    find_provider_entry(provider)?.default_base_url
}

/// A model on one named provider (provider + model selections); the model need not be in the provider's list.
pub fn resolve_provider_model(provider_id: &str, model_id: &str, providers: &[ModelProvider]) -> Option<ResolvedModel> {
    let provider = providers.iter().find(|p| p.active && p.provider == provider_id)?;
    if model_id.is_empty() {
        return None;
    }
    let (api_key, base_url) = read_provider_credentials(provider);
    Some(ResolvedModel {
        model_id: model_id.to_string(),
        provider: provider_id.to_string(),
        api_key,
        base_url,
        model: provider
            .models
            .iter()
            .find(|m| m.id == model_id)
            .cloned()
            .unwrap_or_else(|| SavedModel::new(model_id)),
        provider_config: provider.clone(),
    })
}

/// Whether a model on an active provider can run now (a key where one is needed), with the next step when not.
pub fn read_readiness(
    provider: &ModelProvider,
    model: &SavedModel,
    providers: &[ModelProvider],
) -> (bool, Option<super::records::SetupStep>) {
    // The model need not be in the provider's list (a suggested model): the provider and its key decide.
    let resolved = resolve_provider_model(&provider.provider, &model.id, std::slice::from_ref(provider));
    let ready = resolved.is_some_and(|r| !r.requires_api_key() || !r.api_key.is_empty());
    (
        ready,
        (!ready).then(|| super::records::SetupStep::AddApiKey {
            provider: provider.provider.clone(),
            title: get_provider_title(&provider.provider, providers),
        }),
    )
}

/// Whether the Apple Intelligence integration's switch is on, on a device that has it.
pub fn is_apple_intelligence_enabled(settings: &SettingValues) -> bool {
    HAS_APPLE_INTELLIGENCE && is_integration_on(settings, IntegrationKind::AppleIntelligence)
}

/// Apple Intelligence as a provider entry (no key, one model).
fn make_apple_intelligence_provider() -> ModelProvider {
    ModelProvider {
        provider: APPLE_INTELLIGENCE_PROVIDER.into(),
        active: true,
        models: vec![SavedModel {
            name: Some(APPLE_INTELLIGENCE_NAME.into()),
            ..SavedModel::new(APPLE_INTELLIGENCE_MODEL)
        }],
        ..Default::default()
    }
}

/// A downloaded chat model as a provider's model; it reports what it can do, as a server does: tool calling from its chat
/// template, images when it ships a vision encoder, the context window from its config.
pub fn make_on_device_chat_model(model: &ModelStatus) -> SavedModel {
    let vision = model.vision.unwrap_or(false);
    SavedModel {
        name: Some(model.name.to_string()),
        reported: Some(ModelReport {
            input: Some(if vision {
                vec![Modality::Text, Modality::Image]
            } else {
                vec![Modality::Text]
            }),
            output: Some(vec![Modality::Text]),
            tools: Some(model.tools.unwrap_or(false)),
            reasoning: None,
            context_tokens: model.context_tokens.filter(|&n| n != 0),
        }),
        ..SavedModel::new(model.id)
    }
}

/// Chat models on this device that pass `include` as one provider entry (no key); None when there are none.
fn make_on_device_chat_provider(
    local: &[ModelStatus],
    include: impl Fn(&ModelStatus) -> bool,
) -> Option<ModelProvider> {
    let models: Vec<SavedModel> = local
        .iter()
        .filter(|m| m.kind == Kind::Chat && include(m))
        .map(make_on_device_chat_model)
        .collect();
    (!models.is_empty()).then(|| ModelProvider {
        provider: ON_DEVICE_PROVIDER.into(),
        active: true,
        models,
        ..Default::default()
    })
}

/// Every model source: the saved providers, Apple Intelligence while on, chat models downloaded to this device (`local`:
/// the curated models' state, `Models::list_models`).
pub fn list_model_sources(
    providers: &[ModelProvider],
    settings: &SettingValues,
    local: &[ModelStatus],
) -> Vec<ModelProvider> {
    let apple = is_apple_intelligence_enabled(settings).then(make_apple_intelligence_provider);
    let on_device = make_on_device_chat_provider(local, |m| m.installed);
    providers.iter().cloned().chain(apple).chain(on_device).collect()
}

/// Every source a saved selection may name: as `list_model_sources`, plus chat models still on their way to this device.
pub fn list_selectable_sources(
    providers: &[ModelProvider],
    settings: &SettingValues,
    local: &[ModelStatus],
) -> Vec<ModelProvider> {
    let on_the_way = make_on_device_chat_provider(local, |m| m.downloading || m.partial);
    list_model_sources(providers, settings, local)
        .into_iter()
        .chain(on_the_way)
        .collect()
}

/// The Summary model (Settings › Default Models), falling back to the chat model, resolved against every model source.
pub fn resolve_summary_model(settings: &SettingValues, sources: &[ModelProvider]) -> Option<ResolvedModel> {
    resolve_model(read_summary_key(settings), sources)
}

/// The Summary model's saved key: `analyzeModel`, else `chatModel` (an empty one counts as unset).
pub fn read_summary_key(settings: &SettingValues) -> Option<&str> {
    let text = |key| super::get_setting_text(settings, key).filter(|s| !s.is_empty());
    text(SettingKey::AnalyzeModel).or_else(|| text(SettingKey::ChatModel))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    pub(crate) fn make_provider(provider: &str, active: bool, ids: &[&str]) -> ModelProvider {
        ModelProvider {
            provider: provider.into(),
            active,
            api_key: Some("test-key".into()),
            base_url: Some("https://api.test.com".into()),
            settings: vec![
                json!({ "key": "api-key", "controller_props": { "value": "settings-key" } }),
                json!({ "key": "base-url", "controller_props": { "value": "" } }),
            ],
            models: ids.iter().map(|id| SavedModel::new(*id)).collect(),
            server_app: None,
        }
    }

    pub(crate) fn settings(value: serde_json::Value) -> SettingValues {
        value.as_object().unwrap().clone()
    }

    fn chat_status(id: &'static str, installed: bool, downloading: bool, partial: bool) -> ModelStatus {
        ModelStatus {
            id,
            name: "Model",
            repository: "org/model",
            page_url: String::new(),
            maker: "maker",
            kind: Kind::Chat,
            streams: false,
            languages: &[],
            detects_language: false,
            bytes: 1,
            installed,
            downloading,
            partial,
            context_tokens: Some(131_072),
            tools: Some(true),
            vision: Some(true),
            quant: Some("Q4_0"),
            drafts: true,
        }
    }

    // T1: a local model shows the wrong maker's icon, or a cloud model gets one.
    #[test]
    fn finds_the_maker_of_a_local_model() {
        let cases = [
            ("on-device", "gemma-4-e4b", Some("google")),
            ("local:ollama", "hf.co/unsloth/Qwen3-8B-GGUF:Q4_K_M", Some("unsloth")),
            ("local:lmstudio", "~qwen/qwen3-8b", Some("qwen")),
            ("local:ollama", "llama3.2", None),
            ("openai", "openai/gpt-5", None),
        ];
        for (provider, model, maker) in cases {
            assert_eq!(
                find_model_maker(provider, model).as_deref(),
                maker,
                "{provider} {model}"
            );
        }
    }

    // T2: a model runs on a provider that's off, on another provider with the same id, with the wrong key, or resolves for an unknown or empty choice.
    #[test]
    fn a_chosen_model_runs_only_on_its_own_active_provider() {
        let mut stored_key_only = make_provider("openai", true, &["gpt-4o"]);
        stored_key_only.settings[0]["controller_props"]["value"] = json!("");
        let openai_off = [
            make_provider("openai", false, &["gpt-4o"]),
            make_provider("anthropic", true, &["gpt-4o"]),
        ];
        let both = [
            make_provider("openrouter", true, &["openai/gpt-oss-20b"]),
            make_provider("groq", true, &["openai/gpt-oss-20b"]),
        ];
        let openai = [make_provider("openai", true, &["gpt-4o"])];
        // (choice, providers) → (provider, key) it runs with
        type Case<'a> = (&'a str, &'a [ModelProvider], Option<(&'a str, &'a str)>);
        let cases: [Case; 9] = [
            ("openai::gpt-4o", &openai, Some(("openai", "settings-key"))),
            (
                "openai::gpt-4o",
                std::slice::from_ref(&stored_key_only),
                Some(("openai", "test-key")),
            ),
            ("openai::gpt-4o", &openai_off, None),
            ("anthropic::gpt-4o", &openai_off, Some(("anthropic", "settings-key"))),
            ("groq::openai/gpt-oss-20b", &both, Some(("groq", "settings-key"))),
            (
                "openrouter::openai/gpt-oss-20b",
                &both,
                Some(("openrouter", "settings-key")),
            ),
            ("openai::nonexistent", &openai, None),
            ("", &openai, None),
            ("openai::gpt-4o", &[], None),
        ];
        for (choice, providers, expected) in cases {
            let resolved = resolve_model(Some(choice), providers);
            assert_eq!(
                resolved.as_ref().map(|r| (r.provider.as_str(), r.api_key.as_str())),
                expected,
                "{choice} on {:?}",
                providers.iter().map(|p| &p.provider).collect::<Vec<_>>()
            );
            if let Some(resolved) = resolved {
                assert_eq!(
                    Some(resolved.model.id.as_str()),
                    choice.split_once("::").map(|(_, id)| id)
                );
            }
        }
    }

    // T3: Apple Intelligence runs summaries while its integration is off.
    #[test]
    fn apple_intelligence_joins_the_sources_only_while_its_integration_is_on() {
        let off = settings(json!({ "analyzeModel": "apple-intelligence::apple-intelligence" }));
        let on = settings(json!({ "analyzeModel": "apple-intelligence::apple-intelligence",
            "appleIntelligenceIntegration": { "enabled": true } }));
        assert!(list_model_sources(&[], &off, &[]).is_empty());
        assert!(resolve_summary_model(&off, &list_model_sources(&[], &off, &[])).is_none());
        let resolved = resolve_summary_model(&on, &list_model_sources(&[], &on, &[]));
        if HAS_APPLE_INTELLIGENCE {
            let resolved = resolved.unwrap();
            assert_eq!(resolved.provider, "apple-intelligence");
            assert!(!resolved.requires_api_key());
        } else {
            assert!(resolved.is_none());
        }
    }

    // T4: a downloaded model's context window, tools or vision don't reach its profile.
    #[test]
    fn a_downloaded_chat_model_reports_its_context_window_and_tool_calling() {
        let sources = list_model_sources(
            &[],
            &SettingValues::new(),
            &[chat_status("gemma-4-e2b", true, false, false)],
        );
        let on_device = &sources[0];
        let profile = super::super::profile::read_profile(
            &crate::models::facts::Catalog::empty(),
            &on_device.provider,
            &on_device.models[0],
        );
        assert_eq!(profile.context_tokens, Some(131_072));
        assert!(profile.tools);
        assert_eq!(profile.input, vec![Modality::Text, Modality::Image]);
    }

    // T5: a model still downloading can't be chosen, or is run before it lands.
    #[test]
    fn an_on_device_chat_model_still_downloading_can_be_selected_but_not_run() {
        let key = Some("on-device::minicpm5-2b");
        let none = SettingValues::new();
        let partial = [chat_status("minicpm5-2b", false, false, true)];
        let stopped = [chat_status("minicpm5-2b", false, false, false)];
        assert!(resolve_model(key, &list_selectable_sources(&[], &none, &partial)).is_some());
        assert!(resolve_model(key, &list_selectable_sources(&[], &none, &stopped)).is_none());
        assert!(resolve_model(key, &list_model_sources(&[], &none, &partial)).is_none());
    }

    // T6: a server, this device or Apple Intelligence shows "add a key", or a cloud provider doesn't.
    #[test]
    fn only_keyed_providers_require_a_key() {
        let providers = [make_provider("openai", true, &["gpt-4o"])];
        assert!(
            resolve_model(Some("openai::gpt-4o"), &providers)
                .unwrap()
                .requires_api_key()
        );
        for provider in ["local:ollama", "on-device", "apple-intelligence"] {
            assert!(!needs_api_key(provider), "{provider}");
        }
    }

    // T7: a server shows a wrong name (its app, Local vs Remote Ollama).
    #[test]
    fn a_servers_name_is_its_apps() {
        let named = ModelProvider {
            server_app: Some("lmstudio".into()),
            ..make_provider("local:mac-mini", true, &[])
        };
        assert_eq!(get_provider_title("local:ollama", &[]), "Ollama (Local)");
        assert_eq!(get_provider_title("ollama", &[]), "Ollama (Remote)");
        assert_eq!(get_provider_title("local:mac-mini", &[named]), "LM Studio");
        assert_eq!(get_provider_title("local:other", &[]), "other");
        assert_eq!(get_provider_title("xai", &[]), "Xai");
        assert_eq!(get_provider_title("on-device", &[]), "On this device");
    }

    // T8: a typed server address saves a broken base URL, or plain http to another computer is allowed.
    #[test]
    fn typed_addresses_become_base_urls() {
        assert_eq!(
            normalize_local_url("localhost:9000").as_deref(),
            Some("http://localhost:9000/v1")
        );
        assert_eq!(
            normalize_local_url("my-mac.ts.net").as_deref(),
            Some("https://my-mac.ts.net/v1")
        );
        assert_eq!(
            normalize_local_url("http://10.0.0.2:8000/api/").as_deref(),
            Some("http://10.0.0.2:8000/api")
        );
        assert_eq!(normalize_local_url("typo"), None);
        assert_eq!(normalize_local_url("  "), None);
        assert!(needs_https("http://10.0.0.2:8000/v1"));
        assert!(!needs_https("http://127.0.0.1:8000/v1"));
        assert_eq!(
            get_server_host("http://localhost:9931/v1").as_deref(),
            Some("localhost:9931")
        );
        assert_eq!(
            check_server_address("http://10.0.0.2/v1"),
            Err(AddressProblem::NeedsHttps)
        );
        assert_eq!(check_server_address("typo"), Err(AddressProblem::Invalid));
        assert_eq!(
            check_server_address("[::1]:8000").as_deref(),
            Ok("http://[::1]:8000/v1")
        );
    }

    // T9: structured output is sent to Ollama, which ignores schemas, or withheld from other servers.
    #[test]
    fn ollama_is_the_server_app_that_ignores_schemas() {
        assert!(find_server_app("local:ollama", None).is_some_and(|a| a.ignores_schema));
        assert!(find_server_app("local:mac.ts.net", Some("ollama")).is_some_and(|a| a.ignores_schema));
        assert!(find_server_app("local:lmstudio", None).is_some_and(|a| !a.ignores_schema));
        assert!(find_server_app("openrouter", Some("ollama")).is_none());
    }
}
