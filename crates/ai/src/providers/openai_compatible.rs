//! Any OpenAI-compatible server at its address, the model lists such servers give, and finding the ones the user runs.

use std::time::Duration;

use reqwest::Url;
use rig_core::providers::openai::OpenAIConfig;
use rig_core::providers::openai::wire::{Auth, Dialect, LLAMACPP, OPENROUTER, Quirks};
use roci_core::models::registry::report::{ListedModel, ModelReport, is_empty_report, merge_reports, to_modalities};
use roci_core::models::registry::sources::{
    LOCAL_PROVIDER_PREFIX, LOCAL_SERVERS, LocalServerEntry, ResolvedModel, find_local_server, find_server_app,
    get_server_host, is_local_provider, is_loopback, read_provider_credentials,
};
use roci_core::models::registry::spine::Modality;
use roci_core::models::registry::{ModelProvider, SavedModel};
use serde_json::{Value, json};

use super::{
    CallSettings, ListConnection, ListStyle, ModelOptions, OPENAI_MODELS_PATH, ProviderModel, answers, as_array,
    find_list_style, get_json,
    listing::{forget_server, make_list_connection},
    llama_server, root_of, trimmed,
};
use crate::{Error, Result};

/// The chat wire every OpenAI-compatible server takes.
const OPENAI_COMPATIBLE: Dialect = {
    let mut quirks = Quirks::openai();
    quirks.auth = Auth::OptionalBearer;
    quirks.stream_include_usage = true;
    quirks.supports_response_format = true;
    Dialect::gateway(
        "openai-compatible",
        "http://127.0.0.1:8080/v1",
        "OPENAI_COMPATIBLE_API_KEY",
    )
    .with_quirks(quirks)
};

/// OpenRouter, on Rig's own dialect, still asking each stream for its usage, which the context gauge reads.
const OPENROUTER_GATEWAY: Dialect = {
    let mut dialect = OPENROUTER;
    dialect.quirks.stream_include_usage = true;
    dialect
};

/// Hosted OpenRouter's provider id, and the server app a user-run llama.cpp server is saved under.
const OPENROUTER_PROVIDER: &str = "openrouter";
const LLAMACPP_APP: &str = "llamacpp";

/// The chat wire a server takes: Rig's own dialect for the servers it knows, the generic one for every other.
fn dialect_for(resolved: &ResolvedModel) -> &'static Dialect {
    let app = find_server_app(&resolved.provider, resolved.provider_config.server_app.as_deref());
    if app.is_some_and(|app| app.id == LLAMACPP_APP) {
        &LLAMACPP
    } else if resolved.provider == OPENROUTER_PROVIDER {
        &OPENROUTER_GATEWAY
    } else {
        &OPENAI_COMPATIBLE
    }
}

/// The server's key, address and dialect: chat connects it through `http()`, media through Rig's own client.
pub(crate) fn config(resolved: &ResolvedModel) -> OpenAIConfig {
    OpenAIConfig::with_key(dialect_for(resolved), resolved.api_key.clone()).with_base_url(resolved.base_url.clone())
}

/// The resolved model on its server; `options.llama_server` adds its progress and thinking-budget fields.
pub fn create_model(resolved: &ResolvedModel, options: &ModelOptions) -> ProviderModel {
    let model = config(resolved).connect(super::http()).chat(resolved.model_id.clone());
    let settings = options
        .llama_server
        .map_or_else(CallSettings::default, |effort| CallSettings {
            params: llama_server::make_request_fields(effort),
            ..CallSettings::default()
        });
    ProviderModel {
        model: model.into(),
        settings,
        schema_in_prompt: false,
    }
}

// ── Server apps and ports (localServers.config) ─────────────────

/// Placeholder key saved with every local server; servers ignore it unless started with a key.
pub const LOCAL_SERVER_DEFAULT_API_KEY: &str = "local";
/// A port on this device that doesn't answer within this window counts as "not running".
const LOCAL_PROBE_TIMEOUT: Duration = Duration::from_millis(600);
/// A server on another computer (Tailscale, the network) gets this long: a first https connection there takes seconds.
const REMOTE_PROBE_TIMEOUT: Duration = Duration::from_millis(10_000);

/// The server app a list format proves.
fn get_server_app_for_style(style: ListStyle) -> Option<&'static str> {
    match style {
        ListStyle::Ollama => Some("ollama"),
        ListStyle::Lmstudio => Some("lmstudio"),
        ListStyle::LlamaServer => Some("llamacpp"),
        _ => None,
    }
}

/// How long a probe of `base_url` waits: briefly on this device, longer for another computer.
pub fn probe_timeout(base_url: &str) -> Duration {
    let loopback = Url::parse(base_url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_string))
        .is_some_and(|host| is_loopback(&host));
    if loopback {
        LOCAL_PROBE_TIMEOUT
    } else {
        REMOTE_PROBE_TIMEOUT
    }
}

// ── Model lists ─────────────────────────────────────────────────

/// What one OpenAI-style entry states beyond its id (OpenRouter's modalities and parameters, Groq's context window).
pub(crate) fn read_openai_report(entry: &Value) -> ModelReport {
    let words = |key: &str| {
        entry["architecture"][key]
            .as_array()
            .map(|list| to_modalities(&list.iter().filter_map(Value::as_str).collect::<Vec<_>>()))
    };
    let context = entry["context_length"]
        .as_u64()
        .or_else(|| entry["context_window"].as_u64());
    ModelReport {
        input: words("input_modalities"),
        output: words("output_modalities"),
        tools: entry["supported_parameters"]
            .as_array()
            .map(|params| params.iter().any(|p| p.as_str() == Some("tools"))),
        reasoning: None,
        context_tokens: context.filter(|n| *n != 0),
    }
}

/// JavaScript's truthiness, for a list entry.
fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// `{ data: [...] }`, a plain array, or `{ models: [...] }`; entries are ids or objects.
pub fn read_openai_listing(data: &Value) -> Vec<ListedModel> {
    let entries = match data {
        Value::Array(entries) => entries.as_slice(),
        _ => as_array(data.get("data").filter(|d| !d.is_null()).or_else(|| data.get("models"))),
    };
    entries
        .iter()
        .filter(|e| is_truthy(e))
        .map(|entry| match entry {
            Value::String(id) => ListedModel::new(id.clone()),
            entry => ListedModel {
                id: entry["id"].as_str().unwrap_or_default().to_string(),
                report: read_openai_report(entry),
                loaded: None,
            },
        })
        .filter(|m| !m.id.is_empty())
        .collect()
}

/// An OpenAI-style list (`GET {base}/models`).
pub async fn list_models(connection: &ListConnection) -> Result<Vec<ListedModel>> {
    let url = format!("{}{OPENAI_MODELS_PATH}", trimmed(&connection.base_url));
    Ok(read_openai_listing(&get_json(&url, connection).await?))
}

const OLLAMA_TAGS_PATH: &str = "/api/tags";
const OLLAMA_VERSION_PATH: &str = "/api/version";
const LM_STUDIO_MODELS_PATH: &str = "/api/v0/models";

/// Inputs an Ollama capability adds to text.
fn find_capability_input(capability: &str) -> Option<Modality> {
    match capability {
        "vision" => Some(Modality::Image),
        "audio" => Some(Modality::Audio),
        _ => None,
    }
}

fn read_capability_report(capabilities: &[&str]) -> ModelReport {
    let embeds_only = capabilities.contains(&"embedding") && !capabilities.contains(&"completion");
    let input = std::iter::once(Modality::Text)
        .chain(capabilities.iter().filter_map(|c| find_capability_input(c)))
        .collect();
    ModelReport {
        input: Some(input),
        output: Some(vec![if embeds_only { Modality::Vector } else { Modality::Text }]),
        tools: Some(capabilities.contains(&"tools")),
        reasoning: Some(capabilities.contains(&"thinking")),
        context_tokens: None,
    }
}

/// `{ models: [{ name, capabilities: ["completion", "vision", "tools", "thinking"], details: { context_length } }] }`.
pub fn read_ollama_listing(data: &Value) -> Vec<ListedModel> {
    as_array(data.get("models"))
        .iter()
        .map(|tag| {
            let mut report = tag["capabilities"]
                .as_array()
                .map(|caps| read_capability_report(&caps.iter().filter_map(Value::as_str).collect::<Vec<_>>()))
                .unwrap_or_default();
            report.context_tokens = tag["details"]["context_length"].as_u64().filter(|n| *n != 0);
            ListedModel {
                id: tag["name"].as_str().unwrap_or_default().to_string(),
                report,
                loaded: None,
            }
        })
        .filter(|m| !m.id.is_empty())
        .collect()
}

/// Ollama's own list (`GET /api/tags`): every model with its capabilities and context window, in one request.
pub async fn list_ollama_models(connection: &ListConnection) -> Result<Vec<ListedModel>> {
    let url = format!("{}{OLLAMA_TAGS_PATH}", root_of(&connection.base_url));
    Ok(read_ollama_listing(&get_json(&url, connection).await?))
}

/// Whether the server is Ollama: it answers `/api/version`.
pub(crate) async fn recognises_ollama(connection: &ListConnection) -> bool {
    answers(
        &format!("{}{OLLAMA_VERSION_PATH}", root_of(&connection.base_url)),
        "version",
        connection,
    )
    .await
}

/// A vision model (`vlm`) also takes images; an `embeddings` model gives vectors.
fn read_type_report(kind: Option<&str>, report: &mut ModelReport) {
    let Some(kind) = kind else { return };
    report.input = Some(if kind == "vlm" {
        vec![Modality::Text, Modality::Image]
    } else {
        vec![Modality::Text]
    });
    report.output = Some(vec![if kind == "embeddings" {
        Modality::Vector
    } else {
        Modality::Text
    }]);
}

/// `{ data: [{ id, type, state, max_context_length, loaded_context_length, capabilities }] }`.
pub fn read_lm_studio_listing(data: &Value) -> Vec<ListedModel> {
    as_array(data.get("data"))
        .iter()
        .map(|entry| {
            let mut report = ModelReport::default();
            read_type_report(entry["type"].as_str(), &mut report);
            report.tools = entry["capabilities"]
                .as_array()
                .map(|caps| caps.iter().any(|c| c.as_str() == Some("tool_use")));
            report.context_tokens = entry["loaded_context_length"]
                .as_u64()
                .or_else(|| entry["max_context_length"].as_u64())
                .filter(|n| *n != 0);
            ListedModel {
                id: entry["id"].as_str().unwrap_or_default().to_string(),
                report,
                loaded: Some(entry["state"].as_str() == Some("loaded")),
            }
        })
        .filter(|m| !m.id.is_empty())
        .collect()
}

/// LM Studio's own list: each model's type, tool use, context and load state.
pub async fn list_lm_studio_models(connection: &ListConnection) -> Result<Vec<ListedModel>> {
    let url = format!("{}{LM_STUDIO_MODELS_PATH}", root_of(&connection.base_url));
    Ok(read_lm_studio_listing(&get_json(&url, connection).await?))
}

/// Whether the server is LM Studio: it answers its own list.
pub(crate) async fn recognises_lm_studio(connection: &ListConnection) -> bool {
    answers(
        &format!("{}{LM_STUDIO_MODELS_PATH}", root_of(&connection.base_url)),
        "data",
        connection,
    )
    .await
}

// ── Servers the user runs (localServers.ts) ─────────────────────

/// A server that answers at an address, and what it lists.
#[derive(Debug, Clone, PartialEq)]
pub struct LocalServer {
    pub id: String,
    pub base_url: String,
    pub models: Vec<ListedModel>,
}

/// `local:<host>:<port>` for a server that isn't one of the known engines.
pub fn make_custom_server_id(base_url: &str) -> Option<String> {
    Some(format!("{LOCAL_PROVIDER_PREFIX}{}", get_server_host(base_url)?))
}

/// Origin of a base URL (`http://127.0.0.1:1234/v1` → `http://127.0.0.1:1234`).
fn get_origin(base_url: &str) -> String {
    Url::parse(base_url).map_or_else(|_| base_url.to_string(), |url| url.origin().ascii_serialization())
}

/// The known app scanned for on the port `base_url` names, when that is on this device.
fn find_entry_at(base_url: &str) -> Option<&'static LocalServerEntry> {
    let url = Url::parse(base_url).ok()?;
    let here = url.host_str().is_some_and(is_loopback);
    LOCAL_SERVERS
        .iter()
        .find(|entry| here && url.port_or_known_default() == Some(entry.port))
}

/// True when the app's own endpoint answers, so the server really is this app.
async fn matches_fingerprint((path, field): (&str, &str), connection: &ListConnection) -> bool {
    answers(
        &format!("{}{path}", get_origin(&connection.base_url)),
        field,
        connection,
    )
    .await
}

/// The server at `base_url`, named the same whether it was scanned for or typed; an error when none answers.
pub async fn find_server_at(base_url: &str) -> Result<LocalServer> {
    forget_server(base_url);
    let connection = ListConnection {
        base_url: base_url.to_string(),
        timeout: Some(probe_timeout(base_url)),
        ..ListConnection::default()
    };
    let custom = make_custom_server_id(base_url).unwrap_or_else(|| LOCAL_PROVIDER_PREFIX.into());
    let entry = find_entry_at(base_url);
    let listed = super::list_models(entry.map_or(&custom, |entry| entry.id), &connection).await;
    let models = match listed {
        // It wants a key: a server all the same.
        Err(Error::Refused { status: 401 | 403, .. }) => Vec::new(),
        listed => listed?,
    };
    let is_entry = match entry.map(|entry| entry.fingerprint) {
        None => false,
        Some(None) => true,
        Some(Some(fingerprint)) => matches_fingerprint(fingerprint, &connection).await,
    };
    Ok(LocalServer {
        id: entry.filter(|_| is_entry).map_or(custom, |entry| entry.id.to_string()),
        base_url: base_url.to_string(),
        models,
    })
}

/// The known apps' servers answering on this device beside the `saved` ones, in the apps' own order.
pub async fn scan_this_device(saved: &[ModelProvider]) -> Vec<LocalServer> {
    let taken: Vec<String> = saved
        .iter()
        .filter(|provider| is_local_provider(&provider.provider))
        .map(|provider| get_origin(&read_provider_credentials(provider).1))
        .collect();
    let addresses = LOCAL_SERVERS
        .iter()
        .map(LocalServerEntry::base_url)
        .filter(|base_url| !taken.contains(&get_origin(base_url)));
    let found = addresses.map(|base_url| async move { find_server_at(&base_url).await.ok() });
    // An unknown app that lists no models may be no model server at all.
    let is_server = |server: &LocalServer| !server.models.is_empty() || find_local_server(&server.id).is_some();
    let found = futures::future::join_all(found).await.into_iter().flatten();
    found
        .filter(|server| is_server(server) && !saved.iter().any(|provider| provider.provider == server.id))
        .collect()
}

/// The app a saved server proves to be: by an endpoint only that app serves, else by its list's format.
pub async fn detect_server_app(provider: &ModelProvider) -> Option<&'static str> {
    let connection = make_list_connection(provider).ok()?;
    let proofs = LOCAL_SERVERS.iter().map(|entry| {
        let connection = &connection;
        async move {
            let fingerprint = entry.fingerprint?;
            matches_fingerprint(fingerprint, connection)
                .await
                .then_some(entry.server_app)
        }
    });
    let proven = futures::future::join_all(proofs).await.into_iter().flatten().next();
    match proven {
        Some(app) => Some(app),
        None => get_server_app_for_style(find_list_style(&provider.provider, &connection).await),
    }
}

fn make_local_provider_settings(base_url: &str) -> Vec<Value> {
    vec![
        json!({
            "key": "api-key",
            "title": "API Key",
            "description": "Local servers ignore this unless started with a key. Replace it if yours requires one.",
            "controller_type": "input",
            "controller_props": {
                "placeholder": LOCAL_SERVER_DEFAULT_API_KEY,
                "value": LOCAL_SERVER_DEFAULT_API_KEY,
                "type": "password",
                "input_actions": ["unobscure", "copy"],
            },
        }),
        json!({
            "key": "base-url",
            "title": "Base URL",
            "description": "OpenAI-compatible endpoint of the server on this Mac.",
            "controller_type": "input",
            "controller_props": { "placeholder": base_url, "value": base_url },
        }),
    ]
}

/// The provider saved when the user adds a server or switches a found one on.
pub fn make_local_provider(server: &LocalServer) -> ModelProvider {
    ModelProvider {
        provider: server.id.clone(),
        active: true,
        api_key: Some(LOCAL_SERVER_DEFAULT_API_KEY.into()),
        base_url: Some(server.base_url.clone()),
        settings: make_local_provider_settings(&server.base_url),
        models: sync_models(&[], &server.models),
        server_app: None,
    }
}

/// Keeps served models with the user's own choices, refreshes what the server reports, adds new, drops the rest.
pub fn sync_models(existing: &[SavedModel], listed: &[ListedModel]) -> Vec<SavedModel> {
    listed
        .iter()
        .map(|ListedModel { id, report, .. }| {
            let saved = existing
                .iter()
                .find(|m| m.id == *id)
                .cloned()
                .unwrap_or_else(|| SavedModel {
                    name: Some(id.clone()),
                    ..SavedModel::new(id.clone())
                });
            if is_empty_report(Some(report)) {
                saved
            } else {
                SavedModel {
                    reported: Some(merge_reports(saved.reported.as_ref(), report)),
                    ..saved
                }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::test_server::{Reply, serve, serve_paths};
    use crate::providers::{ReasoningEffort, fetch_provider_models};
    use rig_core::completion::CompletionRequest;

    #[test]
    fn reads_openrouter_modalities_tool_support_and_context_length() {
        let listed = read_openai_listing(&json!({
            "data": [{
                "id": "google/gemini-3.8-flash-tts",
                "context_length": 32_000,
                "architecture": { "input_modalities": ["text"], "output_modalities": ["audio"] },
                "supported_parameters": ["temperature"],
            }],
        }));
        assert_eq!(
            listed,
            vec![ListedModel {
                id: "google/gemini-3.8-flash-tts".into(),
                report: ModelReport {
                    input: Some(vec![Modality::Text]),
                    output: Some(vec![Modality::Audio]),
                    tools: Some(false),
                    reasoning: None,
                    context_tokens: Some(32_000),
                },
                loaded: None,
            }]
        );
    }

    #[test]
    fn reads_openrouters_file_input_as_pdfs_once() {
        let listed = read_openai_listing(&json!({ "data": [{ "id": "a/c", "architecture": {
            "input_modalities": ["text", "image", "file", "pdf"], "output_modalities": ["text"] } }] }));
        assert_eq!(
            listed[0].report.input,
            Some(vec![Modality::Text, Modality::Image, Modality::Pdf])
        );
    }

    #[test]
    fn a_bare_id_list_carries_ids_only_and_groq_context_window_is_kept() {
        let listed = read_openai_listing(
            &json!({ "data": [{ "id": "gpt-5" }, { "id": "llama-4", "context_window": 131_072 }] }),
        );
        assert_eq!(listed[0], ListedModel::new("gpt-5"));
        assert_eq!(listed[1].report.context_tokens, Some(131_072));
    }

    #[test]
    fn accepts_the_plain_array_and_models_shapes() {
        let ids = |data: Value| read_openai_listing(&data).into_iter().map(|m| m.id).collect::<Vec<_>>();
        assert_eq!(ids(json!(["a", { "id": "b" }, null, ""])), vec!["a", "b"]);
        assert_eq!(ids(json!({ "models": ["c"] })), vec!["c"]);
    }

    #[test]
    fn reads_each_ollama_models_capabilities_and_context_window() {
        let listed = read_ollama_listing(&json!({
            "models": [
                { "name": "gemma4:31b-cloud", "capabilities": ["completion", "thinking", "tools", "vision"], "details": { "context_length": 262_144 } },
                { "name": "nomic-embed-text", "capabilities": ["embedding"] },
                { "name": "old-model" },
            ],
        }));
        assert_eq!(
            listed[0].report,
            ModelReport {
                input: Some(vec![Modality::Text, Modality::Image]),
                output: Some(vec![Modality::Text]),
                tools: Some(true),
                reasoning: Some(true),
                context_tokens: Some(262_144),
            }
        );
        assert_eq!(
            listed[1].report,
            ModelReport {
                input: Some(vec![Modality::Text]),
                output: Some(vec![Modality::Vector]),
                tools: Some(false),
                reasoning: Some(false),
                context_tokens: None,
            }
        );
        assert_eq!(listed[2], ListedModel::new("old-model"));
    }

    #[test]
    fn reads_lm_studio_types_tools_context_and_load_state() {
        let listed = read_lm_studio_listing(&json!({ "data": [
            { "id": "qwen-vl", "type": "vlm", "state": "loaded", "max_context_length": 32768, "loaded_context_length": 8192, "capabilities": ["tool_use"] },
            { "id": "nomic", "type": "embeddings", "state": "not-loaded" },
        ] }));
        assert_eq!(listed[0].report.input, Some(vec![Modality::Text, Modality::Image]));
        assert_eq!(listed[0].report.tools, Some(true));
        assert_eq!(listed[0].report.context_tokens, Some(8192));
        assert_eq!(listed[0].loaded, Some(true));
        assert_eq!(listed[1].report.output, Some(vec![Modality::Vector]));
        assert_eq!(listed[1].report.tools, None);
        assert_eq!(listed[1].loaded, Some(false));
    }

    #[test]
    fn a_custom_server_is_named_by_its_host() {
        assert_eq!(
            make_custom_server_id("http://127.0.0.1:9000/v1").as_deref(),
            Some("local:127.0.0.1:9000")
        );
    }

    #[test]
    fn probes_wait_briefly_on_this_device_only() {
        assert_eq!(probe_timeout("http://127.0.0.1:1234/v1"), LOCAL_PROBE_TIMEOUT);
        assert_eq!(probe_timeout("https://mac.ts.net/v1"), REMOTE_PROBE_TIMEOUT);
    }

    #[test]
    fn synced_models_keep_the_users_choices_and_drop_unlisted_ones() {
        let existing = vec![
            SavedModel {
                display_name: Some("Mine".into()),
                reported: Some(ModelReport {
                    tools: Some(true),
                    ..Default::default()
                }),
                ..SavedModel::new("a")
            },
            SavedModel::new("gone"),
        ];
        let listed = vec![
            ListedModel {
                id: "a".into(),
                report: ModelReport {
                    context_tokens: Some(8),
                    ..Default::default()
                },
                loaded: None,
            },
            ListedModel::new("new"),
        ];
        let synced = sync_models(&existing, &listed);
        assert_eq!(synced.len(), 2);
        assert_eq!(synced[0].display_name.as_deref(), Some("Mine"));
        assert_eq!(synced[0].reported.as_ref().and_then(|r| r.tools), Some(true));
        assert_eq!(synced[0].reported.as_ref().and_then(|r| r.context_tokens), Some(8));
        assert_eq!(synced[1].name.as_deref(), Some("new"));
        assert_eq!(synced[1].reported, None);
    }

    // T1: a server that needs its key is "not running", as the key wasn't sent; or its app is guessed from its address.
    #[tokio::test]
    async fn a_saved_server_is_asked_with_its_key_and_names_its_app() {
        let server = serve_paths(vec![
            ("/v1/models", Reply::json(200, json!({ "data": [{ "id": "m" }] }))),
            ("/version", Reply::json(200, json!({ "version": "0.9" }))),
        ])
        .await;
        let found = find_server_at(&server.base_url()).await.unwrap();
        assert!(found.id.starts_with("local:127.0.0.1:"), "{}", found.id);
        let mut saved = make_local_provider(&found);
        saved.settings.clear();
        saved.api_key = Some("secret".into());
        let asked_before = server.requests().len();
        assert_eq!(fetch_provider_models(&saved).await.unwrap()[0].id, "m");
        assert_eq!(detect_server_app(&saved).await, Some("vllm"));
        for request in server.requests().iter().skip(asked_before) {
            assert_eq!(
                request.header("authorization"),
                Some("Bearer secret"),
                "{}",
                request.path()
            );
        }
    }

    // T1: another computer's server on a known app's port is taken for the one on this device.
    #[test]
    fn a_known_app_is_looked_for_on_this_device_only() {
        let find = |url: &str| find_entry_at(url).map(|entry| entry.server_app);
        assert_eq!(find("http://[::1]:11434/v1"), Some("ollama"));
        assert_eq!(find("http://mac.ts.net:11434/v1"), None);
    }

    // T1: a server started with a key can't be added, as it refuses the first question.
    #[tokio::test]
    async fn a_server_that_wants_a_key_is_still_found() {
        let server = serve(vec![Reply::json(401, json!({}))]).await;
        assert_eq!(find_server_at(&server.base_url()).await.unwrap().models, []);
        assert!(find_server_at("http://127.0.0.1:1/v1").await.is_err());
    }

    #[tokio::test]
    async fn streamed_chats_ask_for_usage_and_llama_server_gets_its_own_fields() {
        let server = serve(vec![Reply::sse(&[json!({
            "id": "c1", "object": "chat.completion.chunk", "created": 1, "model": "m",
            "choices": [{ "index": 0, "delta": { "role": "assistant", "content": "Hi" }, "finish_reason": "stop" }],
        })])])
        .await;
        let resolved = ResolvedModel {
            model_id: "m".into(),
            provider: "local:llamacpp".into(),
            api_key: "local".into(),
            base_url: server.base_url(),
            model: SavedModel::new("m"),
            provider_config: ModelProvider::default(),
        };
        let options = ModelOptions {
            web_search: false,
            llama_server: Some(ReasoningEffort::Medium),
        };
        let model = create_model(&resolved, &options);
        let request = model.settings.apply(CompletionRequest::new("Hello"));
        let streamed = model.model.stream(request);
        assert!(streamed.is_ok());
        if let Ok(streamed) = streamed {
            let _ = streamed.finish().await;
        }
        let sent = server.requests().remove(0);
        assert_eq!(sent.path(), "/v1/chat/completions");
        let body = sent.json();
        assert_eq!(body["stream_options"]["include_usage"], true);
        assert_eq!(body["return_progress"], true);
        assert_eq!(body["timings_per_token"], true);
        assert_eq!(body["thinking_budget_tokens"], 2048);
        assert_eq!(sent.header("authorization"), Some("Bearer local"));
    }

    #[tokio::test]
    async fn an_unknown_server_is_listed_openai_style_then_known_by_its_format() {
        let server = serve_paths(vec![
            ("/v1/models", Reply::json(200, json!({ "data": [{ "id": "llama3" }] }))),
            ("/api/version", Reply::json(200, json!({ "version": "0.12" }))),
            (
                "/api/tags",
                Reply::json(
                    200,
                    json!({ "models": [{ "name": "llama3", "capabilities": ["completion"] }] }),
                ),
            ),
        ])
        .await;
        let connection = ListConnection {
            base_url: server.base_url(),
            ..ListConnection::default()
        };
        let listed = super::super::list_models("local:127.0.0.1:1", &connection)
            .await
            .unwrap_or_default();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].report.output, Some(vec![Modality::Text]));
        assert_eq!(
            find_list_style("local:127.0.0.1:1", &connection).await,
            ListStyle::Ollama
        );
    }
}
