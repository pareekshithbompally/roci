//! Model providers, one file each, as Rig completion models: cloud APIs, OpenAI-compatible servers, llama-server, the
//! in-process llama.cpp engine and Apple's on-device model. This file is the only place a provider name maps to a model
//! (`create_model`), and holds what every provider shares: which adapter a provider takes, the settings a chat call
//! carries, a model list read in any format, token usage and progress, and failures as `roci_ai::Error`.

pub mod anthropic;
pub mod apple_on_device;
pub mod gemini;
pub mod groq;
pub mod llama_local;
pub mod llama_server;
pub mod mistral;
pub mod ollama;
pub mod openai;
pub mod openai_compatible;

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use futures::future::BoxFuture;
use parking_lot::Mutex;
use regex::Regex;
use rig_core::DynModel;
use rig_core::completion::{
    CacheRetention, CompletionRequest, Effort, GenerationOptions, OnUnsupported, ProviderOptions, Reasoning, Usage,
};
use rig_core::error::ProviderError;
use rig_core::operation::Completion;
use roci_core::library::gallery::ImageFacts;
use roci_core::models::LocalEngine;
use roci_core::models::llama_server::ModelOptions as ModelTuning;
use roci_core::models::registry::keys::{ModelRef, make_model_key, parse_model_key};
use roci_core::models::registry::records::ModelChoice;
use roci_core::models::registry::report::ListedModel;
use roci_core::models::registry::sources::{
    APPLE_INTELLIGENCE_PROVIDER, ON_DEVICE_PROVIDER, REMOTE_OLLAMA_PROVIDER, ResolvedModel, find_local_server,
    find_server_app, is_local_provider, list_model_sources, needs_api_key, read_provider_credentials, resolve_model,
    resolve_provider_model,
};
use roci_core::models::registry::{ModelProvider, SettingValues, get_setting_text};
use roci_core::models::status::ModelStatus;
use roci_core::models::{Catalog, registry::profile::read_profile};
use roci_core::settings::SettingKey;
use roci_core::settings::default_models::ModelChoiceJob;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::tools::{MediaKind, ToolMedia};
use crate::{Error, Result};
use apple_on_device::AppleOnDeviceModel;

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
    OpenaiCompatible,
    AppleIntelligence,
    OnDevice,
}

/// Providers with their own client (no user-configurable base URL).
const MANAGED_SDK_PROVIDERS: &[&str] = &["openai", "anthropic", "gemini", "mistral", "groq"];

/// Adapter type: gemini | anthropic | openai | mistral | groq | openai_compatible (and the two on this device).
pub fn get_provider_type(provider: &str) -> ProviderType {
    match provider {
        APPLE_INTELLIGENCE_PROVIDER => ProviderType::AppleIntelligence,
        ON_DEVICE_PROVIDER => ProviderType::OnDevice,
        "gemini" => ProviderType::Gemini,
        "anthropic" => ProviderType::Anthropic,
        "openai" => ProviderType::Openai,
        "mistral" => ProviderType::Mistral,
        "groq" => ProviderType::Groq,
        _ => ProviderType::OpenaiCompatible,
    }
}

/// Whether a provider uses a native client (no user-configurable base URL).
pub fn is_managed_sdk(provider: &str) -> bool {
    MANAGED_SDK_PROVIDERS.contains(&provider)
}

/// Whether the app can list the provider's models (and so test its key): it has a base URL to call (its own, or the
/// catalog's).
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

/// The model a chat runs on, resolved against every model source: the one it is locked to, else the chat model setting
/// (a chat not yet answered). `local` is the curated models' state (`Models::list_models`).
pub fn resolve_chat_model(
    settings: &SettingValues,
    providers: &[ModelProvider],
    locked: Option<&ModelRef>,
    local: &[ModelStatus],
) -> Option<ResolvedModel> {
    let sources = list_model_sources(providers, settings, local);
    let Some(locked) = locked else {
        return resolve_model(get_setting_text(settings, SettingKey::ChatModel), &sources);
    };
    // The locked model as its provider still lists it: a model removed since is gone, so the chat says so.
    let listed = sources
        .iter()
        .find(|p| p.provider == locked.provider)
        .is_some_and(|p| p.models.iter().any(|m| m.id == locked.model));
    if listed {
        resolve_provider_model(&locked.provider, &locked.model, &sources)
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

/// Where a local model's load is: its main weights, its draft model or its vision/audio projector loading, then
/// loaded (the reply reads its prompt next).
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

/// Providers' words for a prompt that didn't fit.
static CONTEXT_WORDS: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?i)context (length|window)|maximum context|too many tokens|prompt is too long|input is too long|exceeds the (model'?s )?context").ok()
});

/// Whether a call failed because its prompt didn't fit the model (Apple Intelligence says it with its own code).
pub fn is_context_overflow(error: &ProviderError) -> bool {
    if apple_on_device::is_context_window_failure(error) {
        return true;
    }
    // Only a provider's own reply says it (a refusal with its body).
    if error.provider_response().is_none() {
        return false;
    }
    let text = format!("{error} {}", error.provider_response_body().unwrap_or_default());
    CONTEXT_WORDS.as_ref().is_some_and(|words| words.is_match(&text))
}

/// A provider's own reason, up to its first sentence (the rest is usually where in the request it went wrong).
fn first_sentence(message: &str) -> &str {
    message
        .match_indices(". ")
        .chain(message.match_indices(".\n"))
        .map(|(at, _)| at + 1)
        .min()
        .map_or(message, |end| &message[..end])
        .trim()
}

/// A Rig failure as the crate's error: the kind decides the code; the message is for logs (ADR 0007).
pub fn to_ai_error(error: ProviderError) -> Error {
    if let Some(status) = error.provider_response_status() {
        let body = error.provider_response_body().unwrap_or_default().to_string();
        return match status.as_u16() {
            401 | 403 => Error::Unauthorized {
                provider: String::new(),
                message: format!("{status}: {body}"),
            },
            429 => Error::RateLimited(format!("{status}: {body}")),
            _ if is_context_overflow(&error) => Error::ContextTooLong(body),
            400 => Error::Provider(format!("rejected: {}", first_sentence(&body))),
            _ => Error::Provider(format!("{status}: {body}")),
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
        other => apple_on_device::to_apple_error(&other).unwrap_or_else(|| Error::Provider(other.to_string())),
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
}

/// How a model is built: `web_search` picks OpenAI's Responses API, and `llama_server` (the chat's thinking level) adds
/// llama-server's own progress and thinking-budget fields.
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

/// A model ready to call, with what each of its requests carries beyond the caller's own (`settings.apply`).
#[derive(Debug, Clone)]
pub struct ProviderModel {
    pub model: DynModel<Completion>,
    pub settings: CallSettings,
    /// Its replies drift from a JSON schema it is sent (Ollama's models): structured calls write the schema into the
    /// instructions as well (`structured`).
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

    /// The same model without its calls' settings, for a side call that isn't the chat's own (a reply's title and
    /// follow-ups take neither its thinking level nor its web search).
    pub fn bare(&self) -> ProviderModel {
        ProviderModel {
            model: self.model.clone(),
            settings: CallSettings::default(),
            schema_in_prompt: self.schema_in_prompt,
        }
    }
}

/// The Rig model for a resolved model. `options.web_search` picks OpenAI's Responses API; `options.llama_server` adds
/// llama-server's own fields to every request. A model whose replies drift from a JSON schema is marked so
/// (`schema_in_prompt`).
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
        ProviderType::OpenaiCompatible if ollama::serves(resolved) => Ok(ollama::create_model(resolved)),
        ProviderType::OpenaiCompatible => Ok(openai_compatible::create_model(resolved, options)),
    }
}

/// Whether the provider takes a JSON schema but doesn't hold its models' replies to it (Ollama, on a server the user
/// runs or hosted): the schema then also goes into the instructions.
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

    /// `request` with these settings' options under its own, leaving its body fields (`params`) alone: what may change at
    /// dispatch, where Rig refuses a change to the tools. The body fields go in the turn's `RequestPatch` instead.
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

/// A chat call's settings: the thinking level as Rig's own `reasoning` (each provider maps it to its effort or budget),
/// plus what its provider must be asked for: Anthropic's caching, or a thinking model's thoughts (Gemini and OpenAI only
/// return them when asked; Anthropic and local servers always do). An option a model can't take is skipped with a
/// warning, as the AI SDK did.
pub fn make_chat_settings(resolved: &ResolvedModel, effort: ReasoningEffort, catalog: &Catalog) -> CallSettings {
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
        // Anthropic caches only when asked (OpenAI and Gemini cache by themselves): one top-level marker caches the
        // whole conversation, so the next turn and each tool step reuse it.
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
        ProviderType::Openai => Some(vec![json!({ "type": "web_search_preview" })]),
        ProviderType::Groq => Some(vec![json!({ "type": "browser_search" })]),
        _ => None,
    }
}

/// The request body field some providers configure function calling with (Gemini's `toolConfig`).
pub const TOOL_CONFIG_PARAM: &str = "toolConfig";

/// The request's `toolConfig` a provider needs to run its web search beside our function tools; None when it needs none.
/// Gemini refuses the pair without `includeServerSideToolInvocations` (ai.google.dev, "tool combination").
pub fn get_web_search_tool_config(resolved: &ResolvedModel) -> Option<Value> {
    (get_provider_type(&resolved.provider) == ProviderType::Gemini)
        .then(|| json!({ "includeServerSideToolInvocations": true }))
}

// ── Images (the tools call these without knowing providers) ────

/// The shapes an image can take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ImageAspectRatio {
    #[default]
    #[serde(rename = "1:1")]
    Square,
    #[serde(rename = "16:9")]
    Wide,
    #[serde(rename = "9:16")]
    Tall,
    #[serde(rename = "4:3")]
    Landscape,
    #[serde(rename = "3:4")]
    Portrait,
}

impl ImageAspectRatio {
    /// Its name as providers and the image's meta take it (`16:9`).
    pub fn as_str(self) -> &'static str {
        match self {
            ImageAspectRatio::Square => "1:1",
            ImageAspectRatio::Wide => "16:9",
            ImageAspectRatio::Tall => "9:16",
            ImageAspectRatio::Landscape => "4:3",
            ImageAspectRatio::Portrait => "3:4",
        }
    }
}

/// One image to make.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ImageRequest {
    pub prompt: String,
    pub aspect_ratio: ImageAspectRatio,
    /// The chat the image is for: its usage counts toward that chat.
    pub session_id: Option<String>,
}

/// A made image, saved under app data as the reply shows it, with the model that made it (for the tool's reply).
#[derive(Debug, Clone, PartialEq)]
pub struct GeneratedImage {
    pub media: ToolMedia,
    pub model: String,
}

/// Makes one image with the chosen image model; the tools call it without knowing providers.
pub trait ImageGenerator: Send + Sync {
    /// One image, saved under app data, its usage recorded; `Error::Core(SetupRequired)` when no image model can run.
    fn generate_image(&self, request: ImageRequest) -> BoxFuture<'_, Result<GeneratedImage>>;
}

/// The image generator over the saved settings and providers: OpenAI and Gemini image models.
#[derive(Clone)]
pub struct CloudImageGenerator {
    pub store: roci_core::store::Store,
    pub models_dev: roci_core::models::ModelsDev,
}

impl ImageGenerator for CloudImageGenerator {
    fn generate_image(&self, request: ImageRequest) -> BoxFuture<'_, Result<GeneratedImage>> {
        Box::pin(async move {
            let (settings, providers) = read_settings_and_providers(&self.store).await?;
            let resolved = roci_core::models::registry::images::resolve_image_model(&settings, &providers)?;
            let image = match get_provider_type(&resolved.provider) {
                ProviderType::Openai => openai::generate_image(&resolved, &request).await?,
                ProviderType::Gemini => gemini::generate_image(&resolved, &request).await?,
                _ => {
                    return Err(Error::InvalidInput(format!(
                        "{} has no image models.",
                        resolved.provider
                    )));
                }
            };
            roci_core::models::usage::log_usage(
                &self.store,
                &self.models_dev,
                roci_core::models::usage::UsageCall {
                    category: "image".into(),
                    session_id: request.session_id.clone(),
                    provider: Some(resolved.provider.clone()),
                    model: Some(resolved.model_id.clone()),
                    usage: Some(image.usage.to_core()),
                    reasoning_tokens: image
                        .usage
                        .reasoning_tokens
                        .map(|n| i64::try_from(n).unwrap_or(i64::MAX)),
                    audio_seconds: None,
                },
            )
            .await;
            save_image(&self.store, &image.bytes, &request, &resolved).await
        })
    }
}

/// An image a provider returned, before it is saved.
pub(crate) struct ImageBytes {
    pub bytes: Vec<u8>,
    pub usage: TokenUsage,
}

/// The saved settings and providers, as the registry reads them.
pub(crate) async fn read_settings_and_providers(
    store: &roci_core::store::Store,
) -> Result<(SettingValues, Vec<ModelProvider>)> {
    let settings = store
        .run_blocking(|conn| roci_core::models::registry::read_setting_values(conn))
        .await?;
    let providers = roci_core::settings::list_providers(store)
        .await?
        .iter()
        .map(ModelProvider::from_row)
        .collect();
    Ok((settings, providers))
}

/// The image's type from its first bytes (PNG, JPEG, WebP), as the AI SDK read it; PNG when unknown.
pub(crate) fn sniff_image_type(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else {
        "image/png"
    }
}

/// The file extension a tool's file of `media_type` is saved with.
fn media_extension(media_type: &str) -> &'static str {
    match media_type {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "audio/wav" | "audio/x-wav" | "audio/wave" => "wav",
        "audio/mpeg" | "audio/mp3" => "mp3",
        "audio/ogg" => "ogg",
        "audio/aac" => "aac",
        "audio/flac" => "flac",
        "audio/mp4" => "m4a",
        _ => "bin",
    }
}

/// A file a tool made, to be saved with its row: its kind, bytes, type, length and stored facts (`meta`).
pub(crate) struct NewMedia<'a> {
    pub kind: MediaKind,
    pub bytes: &'a [u8],
    pub media_type: &'a str,
    pub duration_seconds: Option<f64>,
    /// The kind's one stored shape (`ImageFacts`, `AudioFacts`) as JSON.
    pub meta: String,
}

/// Writes a tool's file and its row (a file whose row failed goes); returns it as the reply shows it, with `alt`.
pub(crate) async fn save_media_asset(
    store: &roci_core::store::Store,
    media: NewMedia<'_>,
    alt: String,
) -> Result<ToolMedia> {
    let name = format!("{}.{}", uuid::Uuid::new_v4(), media_extension(media.media_type));
    let folder = store.paths().app_data.join(roci_core::library::ASSETS_DIR);
    tokio::fs::create_dir_all(&folder)
        .await
        .map_err(roci_core::Error::from)?;
    let path = folder.join(&name);
    tokio::fs::write(&path, media.bytes)
        .await
        .map_err(roci_core::Error::from)?;
    let app_path = format!("{}/{name}", roci_core::library::ASSETS_DIR);
    let asset = roci_core::library::assets::NewAsset {
        kind: media.kind.asset_kind().into(),
        path: app_path.clone(),
        preview_path: None,
        duration_seconds: media.duration_seconds,
        meta: Some(media.meta),
        kept: false,
    };
    if let Err(error) = roci_core::library::create_asset(store, asset).await {
        let _ = tokio::fs::remove_file(&path).await;
        return Err(error.into());
    }
    Ok(ToolMedia {
        kind: media.kind,
        path: app_path,
        media_type: media.media_type.into(),
        alt,
        duration_seconds: media.duration_seconds,
    })
}

/// An image a tool made (any provider's, any MCP server's), saved with its facts.
pub(crate) async fn save_image_media(
    store: &roci_core::store::Store,
    bytes: &[u8],
    facts: &ImageFacts,
    alt: String,
) -> Result<ToolMedia> {
    let media = NewMedia {
        kind: MediaKind::Image,
        bytes,
        media_type: sniff_image_type(bytes),
        duration_seconds: None,
        meta: serde_json::to_string(facts)?,
    };
    save_media_asset(store, media, alt).await
}

/// A drawn image saved with its prompt, provider, model and aspect ratio.
async fn save_image(
    store: &roci_core::store::Store,
    bytes: &[u8],
    request: &ImageRequest,
    resolved: &ResolvedModel,
) -> Result<GeneratedImage> {
    let facts = ImageFacts {
        prompt: request.prompt.clone(),
        provider: resolved.provider.clone(),
        model: resolved.model_id.clone(),
        aspect_ratio: request.aspect_ratio.as_str().into(),
    };
    let media = save_image_media(store, bytes, &facts, request.prompt.clone()).await?;
    Ok(GeneratedImage {
        media,
        model: resolved.model_id.clone(),
    })
}

/// The speech a cloud voice spoke, with how long it is.
#[derive(Debug, Clone, PartialEq)]
pub struct SpokenAudio {
    pub audio: Vec<u8>,
    pub media_type: String,
}

/// `text` spoken by the cloud voice `engine` (OpenAI or Gemini) in `voice` (None: the provider's default voice); the
/// audio's length is recorded as usage. `Error::Core(SetupRequired)` when its provider can't run.
pub async fn generate_speech(
    store: &roci_core::store::Store,
    models_dev: &roci_core::models::ModelsDev,
    text: &str,
    engine: &ModelRef,
    voice: Option<&str>,
) -> Result<SpokenAudio> {
    let (_, providers) = read_settings_and_providers(store).await?;
    let resolved =
        roci_core::models::registry::credentials::resolve_speech_model(&engine.provider, &engine.model, &providers)?;
    let spoken = match get_provider_type(&resolved.provider) {
        ProviderType::Openai => openai::generate_speech(&resolved, text, voice).await?,
        ProviderType::Gemini => gemini::generate_speech(&resolved, text, voice).await?,
        _ => {
            return Err(Error::InvalidInput(format!(
                "{} has no voice models.",
                resolved.provider
            )));
        }
    };
    record_spoken(store, models_dev, &spoken.audio, engine).await;
    Ok(spoken)
}

/// Records the length of the audio a voice spoke; audio that can't be measured is logged, the read goes on.
async fn record_spoken(
    store: &roci_core::store::Store,
    models_dev: &roci_core::models::ModelsDev,
    audio: &[u8],
    engine: &ModelRef,
) {
    let seconds = match roci_core::speech::samples_of(audio) {
        Ok((samples, rate)) if rate > 0 => samples.len() as f64 / f64::from(rate),
        Ok(_) => return tracing::error!("speech usage not recorded: no sample rate"),
        Err(error) => return tracing::error!("speech usage not recorded: {error}"),
    };
    roci_core::models::usage::log_usage(
        store,
        models_dev,
        roci_core::models::usage::UsageCall {
            category: "readAloud".into(),
            provider: Some(engine.provider.clone()),
            model: Some(engine.model.clone()),
            audio_seconds: Some(seconds),
            ..Default::default()
        },
    )
    .await;
}

// ── Model lists (providers/listers, default.ts) ─────────────────

/// A model-list format; each is read by one lister shared by every provider that speaks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ListStyle {
    Openai,
    Gemini,
    Ollama,
    Lmstudio,
    LlamaServer,
}

/// Providers whose list isn't OpenAI-style (Gemini, Ollama here or remote, LM Studio on its port); any other provider,
/// and any server not recognised, lists OpenAI-style.
fn find_named_style(provider: &str) -> Option<ListStyle> {
    if provider == "gemini" {
        return Some(ListStyle::Gemini);
    }
    if provider == REMOTE_OLLAMA_PROVIDER {
        return Some(ListStyle::Ollama);
    }
    match find_local_server(provider)?.server_app {
        "ollama" => Some(ListStyle::Ollama),
        "lmstudio" => Some(ListStyle::Lmstudio),
        _ => None,
    }
}

/// Formats a server the app doesn't know by name is checked for (all at once; the first here that answers wins).
const DETECTABLE: [ListStyle; 3] = [ListStyle::Ollama, ListStyle::Lmstudio, ListStyle::LlamaServer];

/// Paths from the server root, or (OpenAI-style, Gemini) from the API base URL.
pub(crate) const OPENAI_MODELS_PATH: &str = "/models";

/// Where and how to ask for a model list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListConnection {
    /// The API base URL as saved (`https://api.openai.com/v1`, `http://127.0.0.1:1234/v1`).
    pub base_url: String,
    pub api_key: Option<String>,
    pub headers: Vec<(String, String)>,
    /// Ends the request early (a probe gives up on a server that doesn't answer).
    pub timeout: Option<Duration>,
}

impl ListConnection {
    /// The same connection, given up after `timeout`.
    pub(crate) fn within(&self, timeout: Duration) -> ListConnection {
        ListConnection {
            timeout: Some(timeout),
            ..self.clone()
        }
    }
}

/// One shared HTTP client for every model list and probe.
static HTTP: LazyLock<reqwest::Client> = LazyLock::new(reqwest::Client::new);

/// The one request every lister makes: GET a JSON list, failing with the status when the server refuses (401 bad key,
/// 404 no such endpoint) and as a network failure when nothing answers.
pub(crate) async fn get_json(url: &str, connection: &ListConnection) -> Result<Value> {
    let mut request = HTTP.get(url);
    for (name, value) in &connection.headers {
        request = request.header(name, value);
    }
    if let Some(timeout) = connection.timeout {
        request = request.timeout(timeout);
    }
    let response = request.send().await.map_err(|e| Error::Network(e.to_string()))?;
    let status = response.status();
    if !status.is_success() {
        let reason = format!("{} {}", status.as_u16(), status.canonical_reason().unwrap_or_default());
        return Err(Error::Refused {
            provider: String::new(),
            status: status.as_u16(),
            message: reason,
        });
    }
    response.json().await.map_err(|e| Error::InvalidOutput(e.to_string()))
}

/// True when the server answers the path at all (a format's own endpoint); a refusal or no answer is false.
pub(crate) async fn answers(url: &str, connection: &ListConnection) -> bool {
    get_json(url, connection).await.is_ok()
}

/// The server root: the API base URL without its `/v1`.
pub(crate) fn root_of(base_url: &str) -> &str {
    let base = base_url.strip_suffix('/').unwrap_or(base_url);
    let base = base.strip_suffix("/v1").unwrap_or(base);
    base.strip_suffix('/').unwrap_or(base)
}

/// The base URL without a trailing slash.
pub(crate) fn trimmed(base_url: &str) -> &str {
    base_url.strip_suffix('/').unwrap_or(base_url)
}

/// `value` as a list of entries; anything else is none.
pub(crate) fn as_array(value: Option<&Value>) -> &[Value] {
    value.and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// Lists `connection`'s models in `style`.
async fn list_in_style(style: ListStyle, connection: &ListConnection) -> Result<Vec<ListedModel>> {
    match style {
        ListStyle::Openai => openai_compatible::list_models(connection).await,
        ListStyle::Gemini => gemini::list_models(connection).await,
        ListStyle::Ollama => openai_compatible::list_ollama_models(connection).await,
        ListStyle::Lmstudio => openai_compatible::list_lm_studio_models(connection).await,
        ListStyle::LlamaServer => llama_server::list_models(connection).await,
    }
}

/// Whether the server at `connection` speaks `style` (only formats a server can be recognised by).
async fn recognises(style: ListStyle, connection: &ListConnection) -> bool {
    match style {
        ListStyle::Ollama => openai_compatible::recognises_ollama(connection).await,
        ListStyle::Lmstudio => openai_compatible::recognises_lm_studio(connection).await,
        ListStyle::LlamaServer => llama_server::is_llama_server(&connection.base_url).await,
        ListStyle::Openai | ListStyle::Gemini => false,
    }
}

/// Formats detected per server address, so each unknown server is checked once while the app runs.
static DETECTED: LazyLock<Mutex<HashMap<String, ListStyle>>> = LazyLock::new(Mutex::default);

/// The first detectable format the server answers to, else OpenAI-style.
async fn detect_style(connection: &ListConnection) -> ListStyle {
    let answers = futures::future::join_all(DETECTABLE.iter().map(|style| recognises(*style, connection))).await;
    answers
        .iter()
        .position(|yes| *yes)
        .map_or(ListStyle::Openai, |at| DETECTABLE[at])
}

/// The provider's list format: named, else (a local server) as its last successful list found it, else checked now.
pub async fn find_list_style(provider: &str, connection: &ListConnection) -> ListStyle {
    if let Some(named) = find_named_style(provider) {
        return named;
    }
    if !is_local_provider(provider) {
        return ListStyle::Openai;
    }
    let known = DETECTED.lock().get(&connection.base_url).copied();
    match known {
        Some(style) => style,
        None => detect_style(&connection.within(openai_compatible::probe_timeout(&connection.base_url))).await,
    }
}

/// A local server the app doesn't know by name: its OpenAI-style list must answer first (a stopped server costs one
/// request), then its format is detected once; a failed list forgets it, since another server may take the address.
async fn list_unnamed_server(connection: &ListConnection) -> Result<Vec<ListedModel>> {
    let known = DETECTED.lock().get(&connection.base_url).copied();
    let Some(known) = known else {
        let openai_list = openai_compatible::list_models(connection).await?;
        // The server answered, so its format checks get their own window and the result is kept.
        let window = openai_compatible::probe_timeout(&connection.base_url);
        let style = detect_style(&connection.within(window)).await;
        DETECTED.lock().insert(connection.base_url.clone(), style);
        return match style {
            ListStyle::Openai => Ok(openai_list),
            style => list_in_style(style, &connection.within(window)).await,
        };
    };
    let listed = list_in_style(known, connection).await;
    if listed.is_err() {
        DETECTED.lock().remove(&connection.base_url);
    }
    listed
}

/// Every model the provider lists, each with what its list says about it.
pub async fn list_models(provider: &str, connection: &ListConnection) -> Result<Vec<ListedModel>> {
    if let Some(named) = find_named_style(provider) {
        return list_in_style(named, connection).await;
    }
    if is_local_provider(provider) {
        list_unnamed_server(connection).await
    } else {
        openai_compatible::list_models(connection).await
    }
}

/// A saved provider's models from its list (Test, Add): its key in both Authorization and x-api-key for compatibility.
/// A refusal is `Refused` (with its status) naming the provider; an unreachable server is `Network`.
pub async fn fetch_provider_models(provider: &ModelProvider) -> Result<Vec<ListedModel>> {
    let id = provider.provider.as_str();
    let (api_key, base_url) = read_provider_credentials(provider);
    let needs_key = needs_api_key(id);
    if needs_key && api_key.is_empty() {
        return Err(Error::Unauthorized {
            provider: id.to_string(),
            message: format!("API key required for {id} model listing"),
        });
    }
    if base_url.is_empty() {
        return Err(Error::InvalidInput(format!(
            "{id} requires a base URL to be configured"
        )));
    }
    let mut headers = vec![("Content-Type".to_string(), "application/json".to_string())];
    if !api_key.is_empty() {
        headers.push(("Authorization".to_string(), format!("Bearer {api_key}")));
        headers.push(("x-api-key".to_string(), api_key.clone()));
    }
    let connection = ListConnection {
        base_url,
        api_key: (!api_key.is_empty()).then_some(api_key),
        headers,
        timeout: None,
    };
    list_models(id, &connection)
        .await
        .map_err(|error| error.for_provider(id))
        .inspect_err(|error| tracing::error!("fetching models failed for {id}: {error}"))
}

/// A local HTTP server for tests: it answers each request with the next scripted reply (or the reply for its path) and
/// keeps what it was sent. No test reaches the network.
#[cfg(test)]
pub(crate) mod test_server {
    use std::collections::VecDeque;
    use std::sync::Arc;

    use parking_lot::Mutex;
    use serde_json::Value;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// One scripted reply.
    #[derive(Clone)]
    pub struct Reply {
        status: u16,
        content_type: &'static str,
        body: String,
    }

    impl Reply {
        pub fn json(status: u16, value: Value) -> Self {
            Reply {
                status,
                content_type: "application/json",
                body: value.to_string(),
            }
        }

        /// A server-sent event stream: one `data:` line per event, then `[DONE]`.
        pub fn sse(events: &[Value]) -> Self {
            let mut body: String = events.iter().map(|e| format!("data: {e}\n\n")).collect();
            body.push_str("data: [DONE]\n\n");
            Reply {
                status: 200,
                content_type: "text/event-stream",
                body,
            }
        }

        /// A stream of `data:` lines with no `[DONE]` (llama-server's model events).
        pub fn events(events: &[Value]) -> Self {
            Reply {
                status: 200,
                content_type: "text/event-stream",
                body: events.iter().map(|e| format!("data: {e}\n")).collect(),
            }
        }
    }

    /// One request the server was sent.
    #[derive(Debug, Clone)]
    pub struct Captured {
        /// The request line (`POST /v1/chat/completions HTTP/1.1`).
        pub head: String,
        pub headers: Vec<(String, String)>,
        pub body: String,
    }

    impl Captured {
        pub fn header(&self, name: &str) -> Option<&str> {
            self.headers
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.as_str())
        }

        pub fn json(&self) -> Value {
            serde_json::from_str(&self.body).unwrap_or(Value::Null)
        }

        pub fn path(&self) -> &str {
            self.head.split(' ').nth(1).unwrap_or_default()
        }
    }

    enum Script {
        InOrder(VecDeque<Reply>),
        ByPath(Vec<(String, Reply)>),
    }

    pub struct TestServer {
        address: std::net::SocketAddr,
        requests: Arc<Mutex<Vec<Captured>>>,
    }

    impl TestServer {
        /// `http://127.0.0.1:<port>/v1`.
        pub fn base_url(&self) -> String {
            format!("http://{}/v1", self.address)
        }

        pub fn root(&self) -> String {
            format!("http://{}", self.address)
        }

        pub fn requests(&self) -> Vec<Captured> {
            self.requests.lock().clone()
        }
    }

    /// Answers requests with `replies` in order; past the last, 404.
    pub async fn serve(replies: Vec<Reply>) -> TestServer {
        start(Script::InOrder(replies.into())).await
    }

    /// Answers each request with the reply for its path (query left out); any other path, 404.
    pub async fn serve_paths(routes: Vec<(&str, Reply)>) -> TestServer {
        start(Script::ByPath(
            routes.into_iter().map(|(p, r)| (p.to_string(), r)).collect(),
        ))
        .await
    }

    async fn start(script: Script) -> TestServer {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let address = listener.local_addr().expect("address");
        let requests = Arc::new(Mutex::new(Vec::new()));
        let script = Arc::new(Mutex::new(script));
        let seen = Arc::clone(&requests);
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let seen = Arc::clone(&seen);
                let script = Arc::clone(&script);
                tokio::spawn(async move {
                    let Some(captured) = read_request(&mut socket).await else {
                        return;
                    };
                    let path = captured.path().split('?').next().unwrap_or_default().to_string();
                    seen.lock().push(captured);
                    let reply = match &mut *script.lock() {
                        Script::InOrder(replies) => replies.pop_front(),
                        Script::ByPath(routes) => routes.iter().find(|(p, _)| *p == path).map(|(_, r)| r.clone()),
                    }
                    .unwrap_or_else(|| Reply::json(404, serde_json::json!({ "error": "not found" })));
                    let head = format!(
                        "HTTP/1.1 {} X\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        reply.status,
                        reply.content_type,
                        reply.body.len()
                    );
                    let _ = socket.write_all(head.as_bytes()).await;
                    let _ = socket.write_all(reply.body.as_bytes()).await;
                    let _ = socket.shutdown().await;
                });
            }
        });
        TestServer { address, requests }
    }

    async fn read_request(socket: &mut tokio::net::TcpStream) -> Option<Captured> {
        let mut data = Vec::new();
        let mut buffer = [0u8; 8192];
        let end = loop {
            let read = socket.read(&mut buffer).await.ok()?;
            if read == 0 {
                return None;
            }
            data.extend_from_slice(&buffer[..read]);
            if let Some(at) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                break at;
            }
        };
        let head = String::from_utf8_lossy(&data[..end]).to_string();
        let mut lines = head.split("\r\n");
        let request_line = lines.next().unwrap_or_default().to_string();
        let headers: Vec<(String, String)> = lines
            .filter_map(|line| line.split_once(':'))
            .map(|(n, v)| (n.trim().to_string(), v.trim().to_string()))
            .collect();
        let length = headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case("content-length"))
            .and_then(|(_, v)| v.parse::<usize>().ok())
            .unwrap_or(0);
        let mut body = data[end + 4..].to_vec();
        while body.len() < length {
            let read = socket.read(&mut buffer).await.ok()?;
            if read == 0 {
                break;
            }
            body.extend_from_slice(&buffer[..read]);
        }
        Some(Captured {
            head: request_line,
            headers,
            body: String::from_utf8_lossy(&body).to_string(),
        })
    }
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
            .map(|g| (g.provider.as_str(), g.title.as_str(), ids(&g.choices), ids(&g.needs_setup)))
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
        let rejected = to_ai_error(refusal(400, "Bad field. It was at messages[3]."));
        assert_eq!(rejected.to_string(), "provider: rejected: Bad field.");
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
        assert_eq!(get_web_search_tools(&resolved("mistral")), None);
    }

    #[test]
    fn image_types_come_from_their_first_bytes() {
        assert_eq!(sniff_image_type(&[0xFF, 0xD8, 0xFF, 0xE0]), "image/jpeg");
        assert_eq!(sniff_image_type(b"RIFF\0\0\0\0WEBPVP8 "), "image/webp");
        assert_eq!(sniff_image_type(b"\x89PNG\r\n"), "image/png");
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
            provider: "xai".into(),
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
            matches!(&refused, Err(Error::Refused { provider, status: 401, .. }) if provider == "xai"),
            "{refused:?}"
        );
        let keyless = ModelProvider { api_key: None, ..saved };
        assert!(fetch_provider_models(&keyless).await.is_err());
    }
}
