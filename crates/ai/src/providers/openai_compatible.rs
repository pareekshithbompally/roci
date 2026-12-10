//! Any OpenAI-compatible server at its address (Ollama, LM Studio, vLLM, Jan, OpenRouter, a llama-server, any URL)
//! through Rig's OpenAI chat wire with a base URL, asking every stream for its token usage; the model lists such servers
//! give (OpenAI-style, Ollama's, LM Studio's); and finding the servers the user runs as ordinary providers.

use std::time::Duration;

use reqwest::Url;
use rig_core::providers::openai::OpenAIConfig;
use rig_core::providers::openai::wire::{Auth, Dialect, LLAMACPP, OPENROUTER, Quirks};
use roci_core::models::registry::report::{ListedModel, ModelReport, is_empty_report, merge_reports, to_modalities};
use roci_core::models::registry::sources::{
    LOCAL_PROVIDER_PREFIX, LOCAL_SERVERS, LocalServerEntry, ResolvedModel, find_server_app, get_server_host,
    is_local_provider, is_loopback, read_provider_credentials,
};
use roci_core::models::registry::spine::Modality;
use roci_core::models::registry::{ModelProvider, SavedModel};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    CallSettings, ListConnection, ListStyle, ModelOptions, OPENAI_MODELS_PATH, ProviderModel, answers, as_array,
    get_json, llama_server, root_of, trimmed,
};
use crate::Result;

/// The chat wire every OpenAI-compatible server takes: Chat Completions under its base URL, streams asking for their
/// usage chunk (the context gauge and usage need it), a JSON schema as `response_format` (servers decode to it), and a
/// key sent only when there is one.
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

/// OpenRouter, on Rig's own dialect (its upstream's finish reasons, a schema with tools), still asking each stream for
/// its usage, which the context gauge reads.
const OPENROUTER_GATEWAY: Dialect = {
    let mut dialect = OPENROUTER;
    dialect.quirks.stream_include_usage = true;
    dialect
};

/// Hosted OpenRouter's provider id, and the server app a user-run llama.cpp server is saved under.
const OPENROUTER_PROVIDER: &str = "openrouter";
const LLAMACPP_APP: &str = "llamacpp";

/// The chat wire a server takes: Rig's own dialect for the servers it knows (a llama.cpp server, OpenRouter), the
/// generic one for every other.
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

/// The resolved model on its server; with `options.llama_server` every request also carries llama-server's progress and
/// thinking-budget fields.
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

/// The server app a list format proves, so an added server starts named (the user can change it).
pub fn get_server_app_for_style(style: ListStyle) -> Option<&'static str> {
    match style {
        ListStyle::Ollama => Some("ollama"),
        ListStyle::Lmstudio => Some("lmstudio"),
        ListStyle::LlamaServer => Some("llamacpp"),
        ListStyle::Openai | ListStyle::Gemini => None,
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

/// `{ data: [...] }`, a plain array, or `{ models: [...] }`; entries are ids or objects. OpenAI, Anthropic, Groq,
/// Mistral, OpenRouter, vLLM, Jan and any unknown server list this way.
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

/// LM Studio's own list (`GET /api/v0/models`): each model's type (llm, vlm, embeddings), tool use, context and load
/// state.
pub async fn list_lm_studio_models(connection: &ListConnection) -> Result<Vec<ListedModel>> {
    let url = format!("{}{LM_STUDIO_MODELS_PATH}", root_of(&connection.base_url));
    Ok(read_lm_studio_listing(&get_json(&url, connection).await?))
}

/// Whether the server is LM Studio: it answers its own list.
pub(crate) async fn recognises_lm_studio(connection: &ListConnection) -> bool {
    answers(
        &format!("{}{LM_STUDIO_MODELS_PATH}", root_of(&connection.base_url)),
        connection,
    )
    .await
}

// ── Servers the user runs (localServers.ts) ─────────────────────

/// A server found at an address, and what it lists.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct LocalServer {
    pub id: String,
    pub base_url: String,
    pub running: bool,
    pub models: Vec<ListedModel>,
}

/// One row of the Local list: a detected server, a saved provider, or both.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct LocalRow {
    #[serde(flatten)]
    pub server: LocalServer,
    pub saved: Option<ModelProvider>,
}

struct ProbeTarget {
    id: String,
    base_url: String,
    /// Known engine whose fingerprint must confirm the id; None for saved/custom targets.
    entry: Option<&'static LocalServerEntry>,
}

/// `local:<host>:<port>` for a server that isn't one of the known engines.
pub fn make_custom_server_id(base_url: &str) -> Option<String> {
    Some(format!("{LOCAL_PROVIDER_PREFIX}{}", get_server_host(base_url)?))
}

/// Origin of a base URL (`http://127.0.0.1:1234/v1` → `http://127.0.0.1:1234`).
fn get_origin(base_url: &str) -> String {
    Url::parse(base_url).map_or_else(|_| base_url.to_string(), |url| url.origin().ascii_serialization())
}

/// The models a server at `base_url` lists in its own format, or None when nothing answers there.
pub async fn list_server_models(id: &str, base_url: &str) -> Option<Vec<ListedModel>> {
    let connection = ListConnection {
        base_url: base_url.to_string(),
        timeout: Some(probe_timeout(base_url)),
        ..ListConnection::default()
    };
    // Refused, timed out or not a model server: nothing to list. Expected, not an error.
    super::list_models(id, &connection).await.ok()
}

/// True when the engine's own endpoint answers, so the shared port really is this engine.
async fn matches_fingerprint(entry: &LocalServerEntry, base_url: &str) -> bool {
    let Some(fingerprint) = entry.fingerprint else {
        return true;
    };
    let connection = ListConnection {
        base_url: base_url.to_string(),
        timeout: Some(probe_timeout(base_url)),
        ..ListConnection::default()
    };
    answers(&format!("{}{fingerprint}", get_origin(base_url)), &connection).await
}

async fn probe_target(target: ProbeTarget) -> LocalServer {
    let Some(models) = list_server_models(&target.id, &target.base_url).await else {
        return LocalServer {
            id: target.id,
            base_url: target.base_url,
            running: false,
            models: Vec::new(),
        };
    };
    let confirmed = match target.entry {
        None => true,
        Some(entry) => matches_fingerprint(entry, &target.base_url).await,
    };
    let id = if confirmed {
        target.id
    } else {
        make_custom_server_id(&target.base_url).unwrap_or(target.id)
    };
    LocalServer {
        id,
        base_url: target.base_url,
        running: true,
        models,
    }
}

/// Saved servers are probed at their own URL; `scan_this_device` adds known engines not yet saved, at their default
/// port.
fn list_probe_targets(saved: &[ModelProvider], scan_this_device: bool) -> Vec<ProbeTarget> {
    // Only servers are probed: a cloud provider is never scanned.
    let mut targets: Vec<ProbeTarget> = saved
        .iter()
        .filter(|p| is_local_provider(&p.provider))
        .map(|p| ProbeTarget {
            id: p.provider.clone(),
            base_url: read_provider_credentials(p).1,
            entry: None,
        })
        .collect();
    if !scan_this_device {
        return targets;
    }
    let saved_origins: Vec<String> = targets.iter().map(|t| get_origin(&t.base_url)).collect();
    let known = LOCAL_SERVERS
        .iter()
        .filter(|entry| {
            !saved.iter().any(|p| p.provider == entry.id) && !saved_origins.contains(&get_origin(&entry.base_url()))
        })
        .map(|entry| ProbeTarget {
            id: entry.id.to_string(),
            base_url: entry.base_url(),
            entry: Some(entry),
        });
    targets.extend(known);
    targets
}

/// Stable query-key parts for the saved providers detection depends on (`id url`).
pub fn list_saved_target_keys(saved: &[ModelProvider]) -> Vec<String> {
    saved
        .iter()
        .map(|p| format!("{} {}", p.provider, read_provider_credentials(p).1))
        .collect()
}

/// Probes every saved server and, on a device that runs servers itself, every known port, in parallel.
pub async fn detect_local_servers(saved: &[ModelProvider], scan_this_device: bool) -> Vec<LocalServer> {
    futures::future::join_all(
        list_probe_targets(saved, scan_this_device)
            .into_iter()
            .map(probe_target),
    )
    .await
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

/// The provider saved when the user switches a detected server on, named as `server_app` when its format proved one.
pub fn make_local_provider(server: &LocalServer, server_app: Option<&str>) -> ModelProvider {
    ModelProvider {
        provider: server.id.clone(),
        active: true,
        api_key: Some(LOCAL_SERVER_DEFAULT_API_KEY.into()),
        base_url: Some(server.base_url.clone()),
        settings: make_local_provider_settings(&server.base_url),
        models: sync_models(&[], &server.models),
        server_app: server_app.map(str::to_string),
    }
}

/// Keeps served models with the user's own choices (rename, overrides), refreshes what the server reports, adds new,
/// drops the rest.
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

/// Detected servers merged with saved local providers. Not-running servers show only when saved.
pub fn list_local_rows(servers: Vec<LocalServer>, providers: &[ModelProvider]) -> Vec<LocalRow> {
    servers
        .into_iter()
        .map(|server| LocalRow {
            saved: providers
                .iter()
                .find(|p| is_local_provider(&p.provider) && p.provider == server.id)
                .cloned(),
            server,
        })
        .filter(|row| row.server.running || row.saved.is_some())
        .collect()
}

/// The saved providers that are servers the user runs.
pub fn list_saved_local_providers(providers: &[ModelProvider]) -> Vec<ModelProvider> {
    providers
        .iter()
        .filter(|p| is_local_provider(&p.provider))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::test_server::{Reply, serve, serve_paths};
    use crate::providers::{ReasoningEffort, find_list_style};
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

    #[test]
    fn rows_show_running_servers_and_saved_ones() {
        let server = |id: &str, running: bool| LocalServer {
            id: id.into(),
            base_url: "http://127.0.0.1:1/v1".into(),
            running,
            models: Vec::new(),
        };
        let saved = make_local_provider(&server("local:jan", false), Some("jan"));
        let rows = list_local_rows(
            vec![
                server("local:ollama", true),
                server("local:vllm", false),
                server("local:jan", false),
            ],
            &[saved],
        );
        let ids: Vec<&str> = rows.iter().map(|r| r.server.id.as_str()).collect();
        assert_eq!(ids, vec!["local:ollama", "local:jan"]);
        assert!(rows[1].saved.is_some());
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
