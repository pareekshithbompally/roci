//! Model providers, one file each, as Rig completion models.

pub mod anthropic;
pub mod apple_on_device;
pub mod assemblyai;
pub mod audio;
pub mod deepgram;
pub mod elevenlabs;
pub mod gemini;
pub mod groq;
pub mod listing;
mod live;
pub mod llama_local;
pub mod llama_server;
pub mod media;
mod media_client;
pub mod mistral;
pub mod ollama;
pub mod openai;
pub mod openai_compatible;
mod speaker;
#[cfg(test)]
pub(crate) mod test_server;
pub mod transcriber;
mod voice_list;
pub mod xai;

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use reqwest_retry::RetryTransientMiddleware;
use reqwest_retry::policies::ExponentialBackoff;
use rig_core::DynModel;
use rig_core::completion::{
    CacheRetention, CompletionRequest, Effort, GenerationOptions, OnUnsupported, ProviderOptions, Reasoning, Usage,
};
use rig_core::error::ProviderError;
use rig_core::operation::Completion;
use rig_reqwest::ReqwestMiddlewareClient;
use roci_core::models::LocalEngine;
use roci_core::models::llama_server::ModelOptions as ModelTuning;
use roci_core::models::registry::keys::{ModelRef, make_model_key, parse_model_key};
use roci_core::models::registry::records::ModelChoice;
use roci_core::models::registry::sources::{
    APPLE_INTELLIGENCE_PROVIDER, ON_DEVICE_PROVIDER, ProviderKind, ResolvedModel, find_server_app, get_provider_kind,
    list_model_sources, read_provider_credentials, resolve_model, resolve_provider_model,
};
use roci_core::models::registry::{ModelProvider, SettingValues, get_setting_text};
use roci_core::models::status::ModelStatus;
use roci_core::models::{Catalog, registry::profile::read_profile};
use roci_core::settings::SettingKey;
use roci_core::settings::default_models::ModelChoiceJob;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{Error, Result};
use apple_on_device::AppleOnDeviceModel;
pub use listing::{ListConnection, ListStyle, fetch_provider_models, find_list_style, list_models};
pub(crate) use listing::{OPENAI_MODELS_PATH, answers, as_array, get_json, root_of, trimmed};
pub use media::{CloudImageGenerator, GeneratedImage, ImageAspectRatio, ImageGenerator, ImageRequest};
pub(crate) use media::{NewMedia, save_image_media, save_media_asset};
pub(crate) use media_client::MediaClient;

// ── Provider types (modelResolver) ──────────────────────────────

/// Which adapter a provider takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderType {
    Gemini,
    Anthropic,
    Openai,
    Mistral,
    Groq,
    Deepgram,
    AssemblyAi,
    ElevenLabs,
    Xai,
    OpenaiCompatible,
    AppleIntelligence,
    OnDevice,
}

/// Providers with their own client (no user-configurable base URL).
const MANAGED_SDK_PROVIDERS: &[&str] = &[
    "openai",
    "anthropic",
    "gemini",
    "mistral",
    "groq",
    "deepgram",
    "assemblyai",
    "elevenlabs",
    "xai",
];

/// Adapter type: a provider with its own client, openai_compatible for any other, and the two on this device.
pub fn get_provider_type(provider: &str) -> ProviderType {
    match provider {
        APPLE_INTELLIGENCE_PROVIDER => ProviderType::AppleIntelligence,
        ON_DEVICE_PROVIDER => ProviderType::OnDevice,
        "gemini" => ProviderType::Gemini,
        "anthropic" => ProviderType::Anthropic,
        "openai" => ProviderType::Openai,
        "mistral" => ProviderType::Mistral,
        "groq" => ProviderType::Groq,
        "deepgram" => ProviderType::Deepgram,
        "assemblyai" => ProviderType::AssemblyAi,
        "elevenlabs" => ProviderType::ElevenLabs,
        "xai" => ProviderType::Xai,
        _ => ProviderType::OpenaiCompatible,
    }
}

/// Whether a provider uses a native client (no user-configurable base URL).
pub fn is_managed_sdk(provider: &str) -> bool {
    MANAGED_SDK_PROVIDERS.contains(&provider)
}

/// Whether the app can list the provider's models: it has a base URL to call.
pub fn can_list_models(provider: &ModelProvider) -> bool {
    !read_provider_credentials(provider).1.is_empty()
}

/// A selection saved as a bare model id becomes its key, on the provider that id ran on: the first active one listing it.
pub fn keyed_selection(value: &str, providers: &[ModelProvider]) -> String {
    if parse_model_key(value).is_some() {
        return value.to_string();
    }
    providers
        .iter()
        .find(|p| p.active && p.models.iter().any(|m| m.id == value))
        .map_or_else(
            || value.to_string(),
            |p| make_model_key(&ModelRef::new(&p.provider, value)),
        )
}

/// The model a chat runs on, resolved against every model source: the one it keeps, else the chat model setting.
pub fn resolve_chat_model(
    settings: &SettingValues,
    providers: &[ModelProvider],
    kept: Option<&ModelRef>,
    local: &[ModelStatus],
) -> Option<ResolvedModel> {
    let sources = list_model_sources(providers, settings, local);
    let Some(kept) = kept else {
        return resolve_model(get_setting_text(settings, SettingKey::ChatModel), &sources);
    };
    // The kept model as its provider still lists it: a model removed since is gone, so the chat says so.
    let listed = sources
        .iter()
        .find(|p| p.provider == kept.provider)
        .is_some_and(|p| p.models.iter().any(|m| m.id == kept.model));
    if listed {
        resolve_provider_model(&kept.provider, &kept.model, &sources)
    } else {
        None
    }
}

/// Picker layout every model picker shares: each provider with its ready models and the ones that need setup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct GroupedChoices {
    /// Each provider, in the order the providers first appear.
    pub groups: Vec<ChoiceGroup>,
}

/// One provider's choices, under the provider's name as the app shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ChoiceGroup {
    pub provider: String,
    pub title: String,
    /// Where it runs: a hosted service gets what its models are given.
    pub kind: ProviderKind,
    /// The ready ones.
    pub choices: Vec<ModelChoice>,
    /// The ones that need a step first (a key, a download).
    pub needs_setup: Vec<ModelChoice>,
}

/// Choices by provider, each group titled by `title_of`, ready ones apart from those that need setup.
pub fn group_choices(choices: Vec<ModelChoice>, title_of: impl Fn(&str) -> String) -> GroupedChoices {
    let mut groups: Vec<ChoiceGroup> = Vec::new();
    for choice in choices {
        let index = match groups.iter().position(|group| group.provider == choice.provider) {
            Some(index) => index,
            None => {
                groups.push(ChoiceGroup {
                    title: title_of(&choice.provider),
                    kind: get_provider_kind(&choice.provider),
                    provider: choice.provider.clone(),
                    choices: Vec::new(),
                    needs_setup: Vec::new(),
                });
                groups.len() - 1
            }
        };
        let group = &mut groups[index];
        if choice.ready {
            group.choices.push(choice);
        } else {
            group.needs_setup.push(choice);
        }
    }
    GroupedChoices { groups }
}

// ── Token usage and progress (types.ts) ─────────────────────────

/// Token usage, with what a provider reports beyond input and output.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct TokenUsage {
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
    pub cache_read_tokens: Option<u64>,
    pub cache_write_tokens: Option<u64>,
    pub reasoning_tokens: Option<u64>,
}

impl From<Usage> for TokenUsage {
    fn from(usage: Usage) -> Self {
        extract_token_usage(&usage)
    }
}

/// Full token usage from a Rig reply's usage.
pub fn extract_token_usage(usage: &Usage) -> TokenUsage {
    TokenUsage {
        input_tokens: usage.input_tokens,
        output_tokens: usage.output_tokens,
        total_tokens: usage.total_tokens,
        cache_read_tokens: usage.cached_input_tokens,
        cache_write_tokens: usage.cache_creation_input_tokens,
        reasoning_tokens: usage.reasoning_tokens,
    }
}

/// Sum two usages field by field; a sum of zero is unset.
pub fn merge_token_usage(a: Option<&TokenUsage>, b: Option<&TokenUsage>) -> TokenUsage {
    let (a, b) = match (a, b) {
        (None, b) => return b.copied().unwrap_or_default(),
        (a, None) => return a.copied().unwrap_or_default(),
        (Some(a), Some(b)) => (a, b),
    };
    let sum = |x: Option<u64>, y: Option<u64>| Some(x.unwrap_or(0) + y.unwrap_or(0)).filter(|n| *n != 0);
    TokenUsage {
        input_tokens: sum(a.input_tokens, b.input_tokens),
        output_tokens: sum(a.output_tokens, b.output_tokens),
        total_tokens: sum(a.total_tokens, b.total_tokens),
        cache_read_tokens: sum(a.cache_read_tokens, b.cache_read_tokens),
        cache_write_tokens: sum(a.cache_write_tokens, b.cache_write_tokens),
        reasoning_tokens: sum(a.reasoning_tokens, b.reasoning_tokens),
    }
}

impl TokenUsage {
    /// The usage as core prices and logs it.
    pub fn to_core(&self) -> roci_core::models::pricing::TokenUsage {
        let count = |n: Option<u64>| n.map(|n| i64::try_from(n).unwrap_or(i64::MAX));
        roci_core::models::pricing::TokenUsage {
            input_tokens: count(self.input_tokens),
            output_tokens: count(self.output_tokens),
            cache_read_tokens: count(self.cache_read_tokens),
            cache_write_tokens: count(self.cache_write_tokens),
        }
    }
}

/// Where a local model's load is: its main weights, its draft model or its vision/audio projector loading, then loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadStage {
    Weights,
    Draft,
    Projector,
    Loaded,
}

/// A local model's load, as far as its runtime reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ModelLoad {
    pub stage: LoadStage,
    /// 0–100; None when the runtime gives no fraction (the in-process engine reports only the start) and once loaded.
    pub percent: Option<u8>,
}

// ── Failures (errors.ts) ────────────────────────────────────────

/// Whether a call failed because its prompt didn't fit the model (Apple Intelligence says it with its own code).
pub fn is_context_overflow(error: &ProviderError) -> bool {
    apple_on_device::is_context_window_failure(error) || error.report().is_context_overflow()
}

/// A provider's own words from its JSON error body (`error.message`, `message` or `error`); empty when it gave none.
fn provider_reason(body: &str) -> String {
    let json: Option<Value> = serde_json::from_str(body).ok();
    let message = json.as_ref().and_then(|json| {
        [&json["error"]["message"], &json["message"], &json["error"]]
            .into_iter()
            .find_map(Value::as_str)
    });
    message.unwrap_or_default().trim().to_string()
}

/// A failure without the provider's own words: the log keeps its text, the app says its own sentence.
pub(crate) fn unexplained(text: &str) -> Error {
    tracing::warn!(error = text, "provider call failed");
    Error::Provider(String::new())
}

/// A Rig failure as the crate's error: the kind decides the code; the user reads only the provider's own reason.
pub fn to_ai_error(error: ProviderError) -> Error {
    if let Some(status) = error.provider_response_status() {
        let body = error.provider_response_body().unwrap_or_default().to_string();
        tracing::warn!(%status, %body, "provider refused the request");
        return match status.as_u16() {
            401 | 403 => Error::Unauthorized {
                provider: String::new(),
                message: format!("{status}: {body}"),
            },
            429 => Error::RateLimited(provider_reason(&body)),
            _ if is_context_overflow(&error) => Error::ContextTooLong(body),
            _ => Error::Provider(provider_reason(&body)),
        };
    }
    if is_context_overflow(&error) {
        return Error::ContextTooLong(error.to_string());
    }
    match error {
        ProviderError::Http(_) | ProviderError::Stalled(_) => Error::Network(error.to_string()),
        ProviderError::InvalidAuthentication(_) => Error::Unauthorized {
            provider: String::new(),
            message: error.to_string(),
        },
        // The model can't do what was asked: the user picks another in Settings.
        ProviderError::UnsupportedOption(option) => Error::Core(roci_core::Error::setup_required(
            roci_core::Recovery::ChooseModel {
                job: ModelChoiceJob::Chat,
            },
            option.to_string(),
        )),
        ProviderError::Json(_) => Error::InvalidOutput(error.to_string()),
        other => apple_on_device::to_apple_error(&other).unwrap_or_else(|| unexplained(&other.to_string())),
    }
}

// ── Creating a model (provider.ts) ──────────────────────────────

/// The chat's thinking level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReasoningEffort {
    #[default]
    ProviderDefault,
    None,
    Low,
    Medium,
    High,
    Max,
}

impl ReasoningEffort {
    /// The level as Rig's portable reasoning; None for the provider's own default.
    pub fn to_reasoning(self) -> Option<Reasoning> {
        match self {
            ReasoningEffort::ProviderDefault => None,
            ReasoningEffort::None => Some(Reasoning::Off),
            ReasoningEffort::Low => Some(Reasoning::Effort(Effort::Low)),
            ReasoningEffort::Medium => Some(Reasoning::Effort(Effort::Medium)),
            ReasoningEffort::High => Some(Reasoning::Effort(Effort::High)),
            ReasoningEffort::Max => Some(Reasoning::Effort(Effort::Max)),
        }
    }

    /// Whether a model with these `levels` takes it; its top one may be named `xhigh`.
    fn is_among(self, levels: &[String]) -> bool {
        let names: &[&str] = match self {
            ReasoningEffort::ProviderDefault => return true,
            ReasoningEffort::None => &["none"],
            ReasoningEffort::Low => &["low"],
            ReasoningEffort::Medium => &["medium"],
            ReasoningEffort::High => &["high"],
            ReasoningEffort::Max => &["max", "xhigh"],
        };
        levels.iter().any(|level| names.contains(&level.as_str()))
    }

    /// The nearest level a model takes: the next one up, else the next one down. Itself when `levels` names none.
    fn fit(self, levels: &[String]) -> Self {
        const RISING: [ReasoningEffort; 5] = [
            ReasoningEffort::None,
            ReasoningEffort::Low,
            ReasoningEffort::Medium,
            ReasoningEffort::High,
            ReasoningEffort::Max,
        ];
        let at = RISING.iter().position(|level| *level == self).unwrap_or_default();
        let (below, above) = RISING.split_at(at);
        // Thinking that was asked for is never turned off.
        let below = below.iter().rev().filter(|level| **level != ReasoningEffort::None);
        let nearest = above.iter().chain(below).find(|level| level.is_among(levels));
        if self.is_among(levels) {
            self
        } else {
            nearest.copied().unwrap_or(self)
        }
    }
}

/// How a model is built: `web_search` picks OpenAI's Responses API.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ModelOptions {
    pub web_search: bool,
    pub llama_server: Option<ReasoningEffort>,
}

/// How models on this device run: the Mac's llama-server at its address, or the engine in this process.
#[derive(Clone)]
pub enum OnDeviceRuntime {
    /// llama-server's OpenAI-compatible API at this base URL (`http://127.0.0.1:<port>/v1`).
    Server { base_url: String },
    /// llama.cpp in this process, with each model's tuning (Personalization › Model Tuning, by llama-server's names).
    InProcess {
        engine: LocalEngine,
        tuning: HashMap<String, ModelTuning>,
    },
}

/// What models that don't call an API run on; a missing one makes its provider unavailable.
#[derive(Clone, Default)]
pub struct Runtimes {
    pub apple: Option<Arc<dyn AppleOnDeviceModel>>,
    pub on_device: Option<OnDeviceRuntime>,
}

/// Chat's HTTP client: Rig's reqwest transport with reqwest-retry, resending twice on 5xx, 408, 429 or a lost connection.
pub(crate) fn http() -> ReqwestMiddlewareClient {
    static CLIENT: LazyLock<ReqwestMiddlewareClient> = LazyLock::new(|| {
        let policy = ExponentialBackoff::builder()
            .retry_bounds(Duration::from_secs(1), Duration::from_secs(4))
            .build_with_max_retries(2);
        reqwest_middleware::ClientBuilder::new(reqwest::Client::new())
            .with(RetryTransientMiddleware::new_with_policy(policy))
            .build()
            .into()
    });
    CLIENT.clone()
}

/// A model ready to call, with what each of its requests carries beyond the caller's own (`settings.apply`).
#[derive(Debug, Clone)]
pub struct ProviderModel {
    pub model: DynModel<Completion>,
    pub settings: CallSettings,
    /// Its replies drift from a JSON schema it is sent, so structured calls write the schema into the instructions too.
    pub schema_in_prompt: bool,
}

impl ProviderModel {
    fn plain(model: impl Into<DynModel<Completion>>) -> Self {
        ProviderModel {
            model: model.into(),
            settings: CallSettings::default(),
            schema_in_prompt: false,
        }
    }
}

/// The Rig model for a resolved model.
pub fn create_model(resolved: &ResolvedModel, options: &ModelOptions, runtimes: &Runtimes) -> Result<ProviderModel> {
    let mut model = create_wire(resolved, options, runtimes)?;
    model.schema_in_prompt = ignores_schema(resolved);
    Ok(model)
}

/// Each provider on its own client: one table.
fn create_wire(resolved: &ResolvedModel, options: &ModelOptions, runtimes: &Runtimes) -> Result<ProviderModel> {
    match get_provider_type(&resolved.provider) {
        ProviderType::AppleIntelligence => {
            let apple = runtimes
                .apple
                .clone()
                .ok_or_else(|| Error::Core(roci_core::Error::Unavailable("Apple Intelligence".into())))?;
            Ok(ProviderModel::plain(apple_on_device::create_model(apple)))
        }
        // The Mac's own llama-server; the in-process engine on iPhone and iPad and in the CLI.
        ProviderType::OnDevice => match &runtimes.on_device {
            Some(OnDeviceRuntime::Server { base_url }) => {
                let server = ResolvedModel {
                    base_url: base_url.clone(),
                    ..resolved.clone()
                };
                Ok(llama_server::create_model(&server, options))
            }
            Some(OnDeviceRuntime::InProcess { engine, tuning }) => {
                let tuning = tuning.get(&resolved.model_id).cloned().unwrap_or_default();
                Ok(ProviderModel::plain(llama_local::create_model(
                    engine.clone(),
                    llama_local::ModelSource::Catalog(roci_core::models::ModelId::from(resolved.model_id.as_str())),
                    tuning,
                )))
            }
            None => Err(Error::Core(roci_core::Error::Unavailable(format!(
                "no on-device engine for {}",
                resolved.model_id
            )))),
        },
        ProviderType::Anthropic => Ok(ProviderModel::plain(anthropic::create_model(resolved))),
        ProviderType::Openai => Ok(ProviderModel::plain(openai::create_model(resolved, options.web_search))),
        ProviderType::Gemini => Ok(ProviderModel::plain(gemini::create_model(resolved))),
        ProviderType::Mistral => Ok(ProviderModel::plain(mistral::create_model(resolved))),
        ProviderType::Groq => Ok(ProviderModel::plain(groq::create_model(resolved))),
        ProviderType::Deepgram | ProviderType::AssemblyAi | ProviderType::ElevenLabs => Err(Error::InvalidInput(
            format!("{} has no chat models here.", resolved.provider),
        )),
        ProviderType::OpenaiCompatible if ollama::serves(resolved) => Ok(ollama::create_model(resolved)),
        ProviderType::Xai | ProviderType::OpenaiCompatible => Ok(openai_compatible::create_model(resolved, options)),
    }
}

/// Whether the provider takes a JSON schema without holding replies to it; the schema then joins the instructions too.
fn ignores_schema(resolved: &ResolvedModel) -> bool {
    ollama::serves(resolved)
        || find_server_app(&resolved.provider, resolved.provider_config.server_app.as_deref())
            .is_some_and(|app| app.ignores_schema)
}

/// What a request carries beyond the caller's own: generation options, provider options and raw body fields.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CallSettings {
    pub options: GenerationOptions,
    pub provider_options: ProviderOptions,
    /// Body fields merged at the top level (`additional_params`).
    pub params: Map<String, Value>,
}

impl CallSettings {
    /// `request` with these settings under its own: an option or field the request sets itself wins.
    pub fn apply(&self, mut request: CompletionRequest) -> CompletionRequest {
        request.options = self.options.clone().overlay(&request.options);
        request.provider_options = self.provider_options.clone().overlay(&request.provider_options);
        if !self.params.is_empty() {
            let mut params = self.params.clone();
            if let Some(Value::Object(own)) = request.additional_params.take() {
                params.extend(own);
            }
            request.additional_params = Some(Value::Object(params));
        }
        request
    }

    /// `request` with these settings' options under its own, leaving its body fields alone.
    pub fn apply_options(&self, mut request: CompletionRequest) -> CompletionRequest {
        request.options = self.options.clone().overlay(&request.options);
        request.provider_options = self.provider_options.clone().overlay(&request.provider_options);
        request
    }

    /// These settings with `over` laid on top.
    pub fn merge(mut self, over: &CallSettings) -> CallSettings {
        self.options = self.options.overlay(&over.options);
        self.provider_options = self.provider_options.overlay(&over.provider_options);
        self.params.extend(over.params.clone());
        self
    }

    /// Adds the provider's own tools (raw entries of the body's `tools`).
    pub fn with_raw_tools(mut self, tools: Vec<Value>) -> CallSettings {
        let mut all = match self.params.remove("tools") {
            Some(Value::Array(held)) => held,
            _ => Vec::new(),
        };
        all.extend(tools);
        self.params.insert("tools".into(), Value::Array(all));
        self
    }
}

/// A chat call's settings: the nearest thinking level the model takes as Rig's own `reasoning`, plus what its provider must be asked for.
pub fn make_chat_settings(resolved: &ResolvedModel, effort: ReasoningEffort, catalog: &Catalog) -> CallSettings {
    let effort = effort.fit(&catalog.list_thinking_levels(&resolved.provider, &resolved.model_id));
    let thinks =
        effort != ReasoningEffort::None && read_profile(catalog, &resolved.provider, &resolved.model).reasoning;
    let mut options = GenerationOptions::new().on_unsupported(OnUnsupported::Ignore);
    if let Some(reasoning) = effort.to_reasoning() {
        options = options.reasoning(reasoning);
    }
    let mut settings = CallSettings {
        options,
        ..CallSettings::default()
    };
    match get_provider_type(&resolved.provider) {
        // Anthropic caches only when asked: one top-level marker caches the whole conversation.
        ProviderType::Anthropic => settings.options = settings.options.cache(CacheRetention::Short),
        ProviderType::Gemini if thinks => settings.provider_options = gemini::make_show_thinking(),
        ProviderType::Openai if thinks => settings.provider_options = openai::make_show_thinking(),
        _ => {}
    }
    settings
}

/// The provider's native web search tools, as raw entries of the request's `tools`; None when it has none.
pub fn get_web_search_tools(resolved: &ResolvedModel) -> Option<Vec<Value>> {
    match get_provider_type(&resolved.provider) {
        ProviderType::Anthropic => Some(vec![json!({ "type": "web_search_20250305", "name": "web_search" })]),
        ProviderType::Gemini => Some(vec![json!({ "googleSearch": {} })]),
        ProviderType::Openai => Some(vec![json!({ "type": "web_search" })]),
        ProviderType::Groq => Some(vec![json!({ "type": "browser_search" })]),
        _ => None,
    }
}

/// The request body field some providers configure function calling with (Gemini's `toolConfig`).
pub const TOOL_CONFIG_PARAM: &str = "toolConfig";

/// The request's `toolConfig` a provider needs to run its web search beside our function tools.
pub fn get_web_search_tool_config(resolved: &ResolvedModel) -> Option<Value> {
    (get_provider_type(&resolved.provider) == ProviderType::Gemini)
        .then(|| json!({ "includeServerSideToolInvocations": true }))
}

// ── Settings ──

/// The saved settings and providers, as the registry reads them.
pub(crate) async fn read_settings_and_providers(
    store: &roci_core::store::Store,
) -> Result<(SettingValues, Vec<ModelProvider>)> {
    let settings = store
        .write_blocking(|conn| roci_core::models::registry::read_setting_values(conn))
        .await?;
    let providers = roci_core::settings::list_providers(store)
        .await?
        .iter()
        .map(ModelProvider::from_row)
        .collect();
    Ok((settings, providers))
}

#[cfg(test)]
mod tests {
    use super::*;
    use roci_core::models::registry::SavedModel;

    fn provider(id: &str, active: bool, models: &[&str]) -> ModelProvider {
        ModelProvider {
            provider: id.into(),
            active,
            models: models.iter().map(|m| SavedModel::new(*m)).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn provider_types_route_by_name() {
        assert_eq!(get_provider_type("apple-intelligence"), ProviderType::AppleIntelligence);
        assert_eq!(get_provider_type("on-device"), ProviderType::OnDevice);
        assert_eq!(get_provider_type("groq"), ProviderType::Groq);
        assert_eq!(get_provider_type("local:ollama"), ProviderType::OpenaiCompatible);
        assert_eq!(get_provider_type("openrouter"), ProviderType::OpenaiCompatible);
        assert!(is_managed_sdk("mistral"));
        assert!(!is_managed_sdk("openrouter"));
    }

    #[test]
    fn a_provider_lists_models_with_its_own_client_or_a_base_url() {
        assert!(can_list_models(&provider("openai", true, &[])));
        let mut server = provider("local:x", true, &[]);
        assert!(!can_list_models(&server));
        server.base_url = Some("http://127.0.0.1:9000/v1".into());
        assert!(can_list_models(&server));
    }

    #[test]
    fn a_bare_model_id_becomes_a_key_on_the_first_active_provider_listing_it() {
        let providers = [
            provider("openai", false, &["gpt"]),
            provider("openrouter", true, &["gpt"]),
        ];
        assert_eq!(keyed_selection("gpt", &providers), "openrouter::gpt");
        assert_eq!(keyed_selection("openai::gpt", &providers), "openai::gpt");
        assert_eq!(keyed_selection("nowhere", &providers), "nowhere");
    }

    #[test]
    fn a_locked_chat_runs_on_its_model_only_while_its_provider_lists_it() {
        let providers = [provider("openai", true, &["gpt-5"])];
        let mut settings = SettingValues::new();
        settings.insert("chatModel".into(), json!("openai::gpt-5"));
        let locked = ModelRef::new("openai", "gpt-5");
        assert_eq!(
            resolve_chat_model(&settings, &providers, Some(&locked), &[]).map(|r| r.model_id),
            Some("gpt-5".into())
        );
        let gone = ModelRef::new("openai", "gpt-4");
        assert!(resolve_chat_model(&settings, &providers, Some(&gone), &[]).is_none());
        assert_eq!(
            resolve_chat_model(&settings, &providers, None, &[]).map(|r| r.model_id),
            Some("gpt-5".into())
        );
    }

    fn choice(provider: &str, model: &str, ready: bool) -> ModelChoice {
        ModelChoice {
            value: format!("{provider}::{model}"),
            provider: provider.into(),
            model_id: model.into(),
            label: model.into(),
            ready,
            step: None,
            maker: None,
            logo: None,
            profile: None,
            capabilities: Default::default(),
        }
    }

    #[test]
    fn choices_group_by_provider_with_the_unready_apart() {
        let grouped = group_choices(
            vec![
                choice("openai", "a", true),
                choice("gemini", "b", false),
                choice("gemini", "c", true),
                choice("openai", "d", true),
            ],
            |provider| provider.to_uppercase(),
        );
        let ids = |choices: &[ModelChoice]| choices.iter().map(|c| c.model_id.clone()).collect::<Vec<_>>();
        let groups: Vec<(&str, &str, Vec<String>, Vec<String>)> = grouped
            .groups
            .iter()
            .map(|g| {
                (
                    g.provider.as_str(),
                    g.title.as_str(),
                    ids(&g.choices),
                    ids(&g.needs_setup),
                )
            })
            .collect();
        assert_eq!(
            groups,
            vec![
                ("openai", "OPENAI", vec!["a".into(), "d".into()], vec![]),
                ("gemini", "GEMINI", vec!["c".into()], vec!["b".into()]),
            ]
        );
    }

    #[test]
    fn usages_add_up_and_a_zero_sum_is_unset() {
        let a = TokenUsage {
            input_tokens: Some(10),
            output_tokens: Some(0),
            ..Default::default()
        };
        let b = TokenUsage {
            input_tokens: Some(5),
            reasoning_tokens: Some(2),
            ..Default::default()
        };
        let sum = merge_token_usage(Some(&a), Some(&b));
        assert_eq!(sum.input_tokens, Some(15));
        assert_eq!(sum.output_tokens, None);
        assert_eq!(sum.reasoning_tokens, Some(2));
        assert_eq!(merge_token_usage(None, Some(&b)), b);
        assert_eq!(merge_token_usage(None, None), TokenUsage::default());
    }

    #[test]
    fn rig_usage_reads_its_cache_and_reasoning_counts() {
        let usage = Usage::new()
            .input_tokens(100)
            .output_tokens(20)
            .cached_input_tokens(80)
            .cache_creation_input_tokens(5)
            .reasoning_tokens(7);
        let read = extract_token_usage(&usage);
        assert_eq!(read.cache_read_tokens, Some(80));
        assert_eq!(read.cache_write_tokens, Some(5));
        assert_eq!(read.reasoning_tokens, Some(7));
    }

    #[test]
    fn refusals_keep_their_codes() {
        let refusal = |status: u16, body: &str| {
            ProviderError::ProviderResponse(rig_core::ProviderResponseError::new(
                rig_core::http_client::StatusCode::from_u16(status).unwrap_or_default(),
                body,
            ))
        };
        assert_eq!(to_ai_error(refusal(401, "bad key")).code(), "unauthorized");
        assert_eq!(to_ai_error(refusal(429, "slow down")).code(), "rate_limited");
        assert_eq!(
            to_ai_error(refusal(400, "This model's maximum context length is 8192 tokens.")).code(),
            "context_too_long"
        );
        let llama_server = r#"{"error":{"code":400,"message":"request (20000 tokens) exceeds the available context size (16384 tokens), try increasing it","type":"exceed_context_size_error"}}"#;
        assert_eq!(to_ai_error(refusal(400, llama_server)).code(), "context_too_long");
        let in_process = ProviderError::Provider("the conversation exceeds the available context size".into());
        assert_eq!(to_ai_error(in_process).code(), "context_too_long");
        let rejected = to_ai_error(refusal(400, "<html>Bad gateway</html>"));
        assert_eq!(rejected.to_string(), "provider: ");
        let busy = r#"{"error":{"code":503,"message":"This model is currently experiencing high demand.","status":"UNAVAILABLE"}}"#;
        assert_eq!(
            to_ai_error(refusal(503, busy)).to_string(),
            "provider: This model is currently experiencing high demand."
        );
        assert_eq!(to_ai_error(ProviderError::Provider("boom".into())).code(), "provider");
    }

    #[test]
    fn anthropic_chats_ask_for_the_cache_and_thinking_models_for_their_thoughts() {
        let resolved = |provider: &str| ResolvedModel {
            model_id: "m".into(),
            provider: provider.into(),
            api_key: "k".into(),
            base_url: String::new(),
            model: SavedModel::new("m"),
            provider_config: ModelProvider::default(),
        };
        let catalog = Catalog::empty();
        let settings = make_chat_settings(&resolved("anthropic"), ReasoningEffort::High, &catalog);
        assert_eq!(settings.options.cache, Some(CacheRetention::Short));
        assert_eq!(settings.options.reasoning, Some(Reasoning::Effort(Effort::High)));
        let plain = make_chat_settings(&resolved("openrouter"), ReasoningEffort::ProviderDefault, &catalog);
        assert_eq!(plain.options.reasoning, None);
        assert_eq!(plain.options.cache, None);
    }

    // T1: a model that can't stop thinking refuses every spoken question.
    #[test]
    fn a_model_is_asked_only_for_a_thinking_level_it_takes() {
        let fit = |effort: ReasoningEffort, levels: &[&str]| {
            effort.fit(&levels.iter().map(|level| (*level).to_owned()).collect::<Vec<_>>())
        };
        let always = ["low", "high", "max"];
        assert_eq!(fit(ReasoningEffort::None, &always), ReasoningEffort::Low);
        assert_eq!(fit(ReasoningEffort::Medium, &always), ReasoningEffort::High);
        assert_eq!(fit(ReasoningEffort::None, &["none", "high"]), ReasoningEffort::None);
        assert_eq!(fit(ReasoningEffort::Max, &["none", "high"]), ReasoningEffort::High);
        assert_eq!(fit(ReasoningEffort::Low, &["none"]), ReasoningEffort::Low);
        assert_eq!(fit(ReasoningEffort::None, &[]), ReasoningEffort::None);
        assert_eq!(
            fit(ReasoningEffort::ProviderDefault, &always),
            ReasoningEffort::ProviderDefault
        );
    }

    #[test]
    fn call_settings_sit_under_the_requests_own() {
        let settings = CallSettings {
            params: Map::from_iter([
                ("return_progress".to_string(), json!(true)),
                ("x".to_string(), json!(1)),
            ]),
            ..CallSettings::default()
        }
        .with_raw_tools(vec![json!({ "type": "browser_search" })]);
        let request = CompletionRequest::new("hi").additional_params(json!({ "x": 2 }));
        let applied = settings.apply(request);
        let params = applied.additional_params.unwrap_or_default();
        assert_eq!(params["return_progress"], true);
        assert_eq!(params["x"], 2);
        assert_eq!(params["tools"][0]["type"], "browser_search");
    }

    #[test]
    fn web_search_is_each_providers_own_tool() {
        let resolved = |provider: &str| ResolvedModel {
            model_id: "m".into(),
            provider: provider.into(),
            api_key: String::new(),
            base_url: String::new(),
            model: SavedModel::new("m"),
            provider_config: ModelProvider::default(),
        };
        assert_eq!(
            get_web_search_tools(&resolved("anthropic")),
            Some(vec![json!({ "type": "web_search_20250305", "name": "web_search" })])
        );
        assert_eq!(
            get_web_search_tools(&resolved("openai")),
            Some(vec![json!({ "type": "web_search" })])
        );
        assert_eq!(get_web_search_tools(&resolved("mistral")), None);
    }

    #[test]
    fn server_roots_drop_their_v1() {
        assert_eq!(root_of("http://127.0.0.1:11434/v1"), "http://127.0.0.1:11434");
        assert_eq!(root_of("http://127.0.0.1:11434/v1/"), "http://127.0.0.1:11434");
        assert_eq!(root_of("http://host/"), "http://host");
        assert_eq!(trimmed("https://api.openai.com/v1/"), "https://api.openai.com/v1");
    }

    #[tokio::test]
    async fn provider_lists_carry_the_key_both_ways_and_refusals_say_unauthorized() {
        let server = test_server::serve(vec![
            test_server::Reply::json(200, json!({ "data": [{ "id": "gpt-5" }] })),
            test_server::Reply::json(401, json!({ "error": "bad key" })),
        ])
        .await;
        let saved = ModelProvider {
            // A service the catalog doesn't list keeps its saved endpoint (a catalog one's is fixed): the stub.
            provider: "cohere".into(),
            active: true,
            api_key: Some("sk-1".into()),
            base_url: Some(server.base_url()),
            ..Default::default()
        };
        let listed = fetch_provider_models(&saved).await.unwrap_or_default();
        assert_eq!(listed.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), vec!["gpt-5"]);
        let request = server.requests().remove(0);
        assert!(request.head.starts_with("GET /v1/models "));
        assert!(request.header("authorization").is_some_and(|v| v == "Bearer sk-1"));
        assert!(request.header("x-api-key").is_some_and(|v| v == "sk-1"));
        let refused = fetch_provider_models(&saved).await;
        assert!(
            matches!(&refused, Err(Error::Refused { provider, status: 401, .. }) if provider == "cohere"),
            "{refused:?}"
        );
        let keyless = ModelProvider { api_key: None, ..saved };
        assert!(fetch_provider_models(&keyless).await.is_err());
    }
}
