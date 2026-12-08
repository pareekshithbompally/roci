//! llama-server: its chat model (Rig's llama.cpp dialect of the OpenAI wire, at the server's address), the request
//! fields only it reads (progress, per-token timings, the thinking budget), what it reports about its models, their load
//! and prompt-read progress, and its model list; recognised once by `build_info` on `GET /props`.

use std::collections::HashSet;
use std::sync::LazyLock;

use futures::StreamExt;
use parking_lot::Mutex;
use regex::Regex;
use rig_core::driver::Model;
use rig_core::providers::openai::OpenAIConfig;
use rig_core::providers::openai::wire::{Chat, LLAMACPP};
use roci_core::models::registry::report::ListedModel;
use roci_core::models::registry::sources::ResolvedModel;
use serde_json::{Map, Value, json};

use super::openai_compatible::read_openai_report;
use super::{
    CallSettings, ListConnection, LoadStage, ModelLoad, ModelOptions, OPENAI_MODELS_PATH, ProviderModel,
    ReasoningEffort, as_array, get_json, root_of, trimmed,
};
use crate::Result;

/// The server's chat model at its address (Rig's llama.cpp dialect: a key only when the server was started with one);
/// with `options.llama_server` every request also carries the server's progress and thinking-budget fields.
pub fn create_model(resolved: &ResolvedModel, options: &ModelOptions) -> ProviderModel {
    let model: Model<Chat> = OpenAIConfig::with_key(&LLAMACPP, resolved.api_key.clone())
        .with_base_url(resolved.base_url.clone())
        .client()
        .chat(resolved.model_id.clone());
    let settings = options
        .llama_server
        .map_or_else(CallSettings::default, |effort| CallSettings {
            params: make_request_fields(effort),
            ..CallSettings::default()
        });
    ProviderModel {
        model: model.into(),
        settings,
        schema_in_prompt: false,
    }
}

/// Share of a model's load progress for each part after its main weights (draft model, projector).
const MODEL_LOAD_PART_SHARE: f64 = 0.1;

/// llama-server thinking budget per level, tokens (-1 = unlimited); `none` and `provider_default` send no budget.
pub fn get_thinking_budget(effort: ReasoningEffort) -> Option<i64> {
    match effort {
        ReasoningEffort::Low => Some(512),
        ReasoningEffort::Medium => Some(2048),
        ReasoningEffort::High => Some(8192),
        ReasoningEffort::Max => Some(-1),
        ReasoningEffort::None | ReasoningEffort::ProviderDefault => None,
    }
}

/// llama-server's own request fields: its progress (`return_progress`, `timings_per_token`) and the chat's thinking
/// budget (`thinking_budget_tokens`). Turning thinking off travels as Rig's reasoning `Off` (`make_chat_settings`).
pub fn make_request_fields(effort: ReasoningEffort) -> Map<String, Value> {
    let mut fields = Map::new();
    fields.insert("return_progress".into(), json!(true));
    fields.insert("timings_per_token".into(), json!(true));
    if let Some(budget) = get_thinking_budget(effort) {
        fields.insert("thinking_budget_tokens".into(), json!(budget));
    }
    fields
}

/// Servers that answered as llama-server, by root: a yes is remembered, a no (or no answer) is asked again next time.
static RECOGNISED: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);

/// Whether `base_url` is served by llama-server.
pub async fn is_llama_server(base_url: &str) -> bool {
    let root = root_of(base_url).to_string();
    if RECOGNISED.lock().contains(&root) {
        return true;
    }
    let props = get_json(&format!("{root}/props"), &ListConnection::default()).await;
    let is_server = props.is_ok_and(|props| props["build_info"].is_string());
    if is_server {
        RECOGNISED.lock().insert(root);
    }
    is_server
}

/// How llama-server's own web UI (build b12359) tells a chat template thinks: a reasoning variable inside a template
/// expression, a thinking conditional, or a thinking marker pair (None: the opening marker alone suffices).
const THINKING_VARIABLES: &[&str] = &["enable_thinking", "reasoning_effort", "thinking_budget"];
const THINKING_CONDITIONALS: &[&str] = &[
    r"(?i)\{%-?\s*if\s+\(?\s*\w*enable[\s_]+\w*(thinking|think|reasoning)",
    r"(?i)\{%-?\s*if\s+\w*(thinking|reasoning)\s*(is not|==|!=)",
    r"(?i)\{%-?\s*if\s+not\s+\w*enable",
    r"(?i)\{%-?\s*if\s+ns\.enable_thinking",
];
const THINKING_MARKERS: &[(&str, Option<&str>)] = &[
    ("<think>", Some("</think>")),
    ("<|channel>thought", Some("<|channel|>")),
    ("<|think|>", Some("</|think|>")),
    ("<seed:think|>", Some("</seed:think|>")),
    ("<think></think>", None),
];

/// The thinking rule's patterns, compiled once: each variable inside an expression, then the conditionals.
static THINKING_PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    // the names are THINKING_VARIABLES' fixed words, never input
    let variables = THINKING_VARIABLES
        .iter()
        .map(|name| format!(r"(?i)(\{{\{{[^{{}}]*\b{name}\b[^{{}}]*\}}\}}|\{{%[^{{}}]*\b{name}\b[^{{}}]*%\}})"));
    variables
        .chain(THINKING_CONDITIONALS.iter().map(|p| (*p).to_string()))
        .filter_map(|pattern| Regex::new(&pattern).ok())
        .collect()
});

/// Whether a chat template thinks, by llama-server's own web UI rule.
pub fn template_thinks(template: &str) -> bool {
    THINKING_PATTERNS.iter().any(|pattern| pattern.is_match(template))
        || THINKING_MARKERS
            .iter()
            .any(|(open, close)| template.contains(open) && close.is_none_or(|close| template.contains(close)))
}

/// What a loaded model's chat template can do: tools, and thinking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemplateCapabilities {
    pub tools: bool,
    pub reasoning: bool,
}

/// What a loaded model's chat template can do, from `GET /props?model=…&autoload=false`. `autoload=false` means this
/// never loads a model; a model that isn't loaded answers 400 and gives None.
pub async fn fetch_template_capabilities(base_url: &str, model: &str) -> Result<Option<TemplateCapabilities>> {
    let url = reqwest::Url::parse_with_params(
        &format!("{}/props", root_of(base_url)),
        [("model", model), ("autoload", "false")],
    )
    .map_err(|e| crate::Error::InvalidInput(e.to_string()))?;
    let props = match get_json(url.as_str(), &ListConnection::default()).await {
        Ok(props) => props,
        Err(crate::Error::Provider(_) | crate::Error::Unauthorized { .. } | crate::Error::Refused { .. }) => {
            return Ok(None);
        }
        Err(error) => return Err(error),
    };
    Ok(Some(TemplateCapabilities {
        tools: props["chat_template_caps"]["supports_tools"] == json!(true),
        reasoning: template_thinks(props["chat_template"].as_str().unwrap_or_default()),
    }))
}

fn percent_of(done: f64, total: f64) -> u8 {
    // Clamped to 0–100 first, so the cast never truncates.
    ((done / total) * 100.0).round().clamp(0.0, 100.0) as u8
}

/// The server's load stages, as the reply header names them.
fn find_load_stage(name: &str) -> Option<LoadStage> {
    match name {
        "text_model" => Some(LoadStage::Weights),
        "spec_model" => Some(LoadStage::Draft),
        "mmproj_model" => Some(LoadStage::Projector),
        _ => None,
    }
}

/// The stage being loaded and the overall percent: the main weights fill all but one share per later part (draft,
/// projector).
fn read_load_progress(event: &Value) -> Option<ModelLoad> {
    let progress = &event["data"]["progress"];
    let current = progress["current"].as_str().unwrap_or_default();
    let stage = find_load_stage(current)?;
    let value = progress["value"].as_f64()?;
    let stages: Vec<&str> = as_array(progress.get("stages"))
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let weights_share = 1.0 - (stages.len().saturating_sub(1)) as f64 * MODEL_LOAD_PART_SHARE;
    let done = match stages.iter().position(|s| *s == current) {
        None | Some(0) => value * weights_share,
        Some(index) => weights_share + ((index - 1) as f64 + value) * MODEL_LOAD_PART_SHARE,
    };
    Some(ModelLoad {
        stage,
        percent: Some(percent_of(done, 1.0)),
    })
}

/// Following one model's load: what to do with each event.
#[derive(Debug, Default)]
struct LoadFollow {
    reported: Option<u8>,
}

/// What one event means for a follow.
#[derive(Debug, PartialEq)]
enum LoadStep {
    Skip,
    Report(ModelLoad),
    Done,
}

impl LoadFollow {
    fn read_event(&mut self, model: &str, event: &Value) -> LoadStep {
        if event["model"].as_str() != Some(model) {
            return LoadStep::Skip;
        }
        if matches!(event["data"]["status"].as_str(), Some("loaded" | "failed")) {
            return LoadStep::Done;
        }
        // Only forward: a lower or repeated value would step the bar back or re-render for nothing.
        match read_load_progress(event) {
            Some(progress) if progress.percent > self.reported => {
                self.reported = progress.percent;
                LoadStep::Report(progress)
            }
            _ => LoadStep::Skip,
        }
    }
}

/// A model load being followed; `stop` (or dropping it) ends the follow.
#[derive(Debug)]
pub struct ModelLoadFollower {
    task: tokio::task::JoinHandle<()>,
}

impl ModelLoadFollower {
    pub fn stop(&self) {
        self.task.abort();
    }
}

impl Drop for ModelLoadFollower {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Reports a model's load stage and rising percent (`GET /models/sse`), then `Loaded` once it's loaded or failed (the
/// reply goes on either way), until the follow is stopped.
pub fn follow_model_load(
    base_url: &str,
    model: &str,
    mut on_load: impl FnMut(ModelLoad) + Send + 'static,
) -> ModelLoadFollower {
    let url = format!("{}/models/sse", root_of(base_url));
    let model = model.to_string();
    let task = tokio::spawn(async move {
        let response = match reqwest::get(&url).await {
            Ok(response) if response.status().is_success() => response,
            Ok(_) => return,
            Err(error) => return tracing::error!("follow model load: {error}"),
        };
        let mut follow = LoadFollow::default();
        let mut pending = String::new();
        let mut bytes = response.bytes_stream();
        while let Some(chunk) = bytes.next().await {
            let chunk = match chunk {
                Ok(chunk) => chunk,
                Err(error) => return tracing::error!("follow model load: {error}"),
            };
            pending.push_str(&String::from_utf8_lossy(&chunk));
            let mut lines: Vec<String> = pending.split('\n').map(str::to_string).collect();
            pending = lines.pop().unwrap_or_default();
            for line in lines {
                let Some(data) = line.strip_prefix("data:") else {
                    continue;
                };
                let event: Value = match serde_json::from_str(data.trim()) {
                    Ok(event) => event,
                    Err(error) => return tracing::error!("follow model load: {error}"),
                };
                match follow.read_event(&model, &event) {
                    LoadStep::Skip => {}
                    LoadStep::Report(progress) => on_load(progress),
                    LoadStep::Done => {
                        return on_load(ModelLoad {
                            stage: LoadStage::Loaded,
                            percent: None,
                        });
                    }
                }
            }
        }
    });
    ModelLoadFollower { task }
}

/// The `ctx-size = N` line of a model's preset: the context it actually runs with.
fn read_preset_context(preset: Option<&str>) -> Option<u64> {
    preset?.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "ctx-size")
            .then(|| value.trim().parse::<u64>().ok())
            .flatten()
    })
}

fn read_entry(entry: &Value) -> ListedModel {
    let mut report = read_openai_report(entry);
    if let Some(context) = read_preset_context(entry["status"]["preset"].as_str()).filter(|n| *n != 0) {
        report.context_tokens = Some(context);
    }
    ListedModel {
        id: entry["id"].as_str().unwrap_or_default().to_string(),
        report,
        loaded: Some(entry["status"]["value"].as_str() == Some("loaded")),
    }
}

/// A loaded model with what its chat template can do; an unloaded one as listed (asking would load it).
async fn add_template_capabilities(base_url: &str, mut model: ListedModel) -> ListedModel {
    if model.loaded != Some(true) {
        return model;
    }
    match fetch_template_capabilities(base_url, &model.id).await {
        Ok(Some(capabilities)) => {
            model.report.tools = Some(capabilities.tools);
            model.report.reasoning = Some(capabilities.reasoning);
        }
        Ok(None) => {}
        Err(error) => tracing::error!("read model capabilities: {error}"),
    }
    model
}

/// llama-server's list (`GET {base}/models`, router mode): OpenAI-style entries plus each model's running context and
/// load state; a loaded model's chat template also says whether it takes tools and thinks.
pub async fn list_models(connection: &ListConnection) -> Result<Vec<ListedModel>> {
    let data = get_json(
        &format!("{}{OPENAI_MODELS_PATH}", trimmed(&connection.base_url)),
        connection,
    )
    .await?;
    let models: Vec<ListedModel> = as_array(data.get("data"))
        .iter()
        .map(read_entry)
        .filter(|m| !m.id.is_empty())
        .collect();
    Ok(futures::future::join_all(
        models
            .into_iter()
            .map(|model| add_template_capabilities(&connection.base_url, model)),
    )
    .await)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::test_server::{Reply, serve, serve_paths};

    const MODEL: &str = "nvidia/Nemotron:Q4_K_M";

    fn loading(current: &str, value: f64, stages: &[&str]) -> Value {
        json!({ "model": MODEL, "data": { "status": "loading", "progress": { "stages": stages, "current": current, "value": value } } })
    }

    fn follow(events: &[Value]) -> Vec<ModelLoad> {
        let mut follow = LoadFollow::default();
        let mut reports = Vec::new();
        for event in events {
            match follow.read_event(MODEL, event) {
                LoadStep::Skip => {}
                LoadStep::Report(progress) => reports.push(progress),
                LoadStep::Done => break,
            }
        }
        reports
    }

    fn at(stage: LoadStage, percent: u8) -> ModelLoad {
        ModelLoad {
            stage,
            percent: Some(percent),
        }
    }

    #[test]
    fn gives_the_main_weights_all_but_one_share_per_later_part() {
        let stages = ["text_model", "spec_model"];
        let reports = follow(&[
            loading("text_model", 0.5, &stages),
            loading("text_model", 1.0, &stages),
            loading("spec_model", 0.5, &stages),
            json!({ "model": MODEL, "data": { "status": "loaded" } }),
        ]);
        assert_eq!(
            reports,
            vec![
                at(LoadStage::Weights, 45),
                at(LoadStage::Weights, 90),
                at(LoadStage::Draft, 95)
            ]
        );
    }

    #[test]
    fn fills_the_whole_bar_with_the_weights_when_they_are_the_only_part() {
        let reports = follow(&[loading("text_model", 0.5, &["text_model"])]);
        assert_eq!(reports, vec![at(LoadStage::Weights, 50)]);
    }

    #[test]
    fn only_moves_forward() {
        let stages = ["text_model"];
        let reports = follow(&[
            loading("text_model", 0.3, &stages),
            loading("text_model", 0.2, &stages),
            loading("text_model", 0.3, &stages),
            loading("text_model", 0.6, &stages),
        ]);
        assert_eq!(reports, vec![at(LoadStage::Weights, 30), at(LoadStage::Weights, 60)]);
    }

    #[test]
    fn ignores_other_models_and_stops_once_the_model_is_loaded() {
        let mut other = loading("text_model", 0.2, &["text_model"]);
        other["model"] = json!("other");
        let reports = follow(&[
            other,
            loading("text_model", 0.5, &["text_model"]),
            json!({ "model": MODEL, "data": { "status": "loaded" } }),
            loading("text_model", 0.7, &["text_model"]),
        ]);
        assert_eq!(reports, vec![at(LoadStage::Weights, 50)]);
    }

    #[tokio::test]
    async fn follows_the_servers_event_stream() {
        let server = serve(vec![Reply::events(&[
            loading("text_model", 0.5, &["text_model"]),
            json!({ "model": MODEL, "data": { "status": "loaded" } }),
        ])])
        .await;
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
        let follower = follow_model_load(&server.base_url(), MODEL, move |progress| {
            let _ = sender.send(progress);
        });
        assert_eq!(receiver.recv().await, Some(at(LoadStage::Weights, 50)));
        assert_eq!(
            receiver.recv().await,
            Some(ModelLoad {
                stage: LoadStage::Loaded,
                percent: None
            })
        );
        assert_eq!(receiver.recv().await, None);
        assert_eq!(server.requests()[0].path(), "/models/sse");
        follower.stop();
    }

    #[test]
    fn templates_think_by_the_web_ui_rule() {
        for template in [
            "{{ bos }}{% if reasoning_effort %}x{% endif %}",
            "{%- if not enable_thinking -%}",
            "a <think> b </think>",
            "<think></think>",
        ] {
            assert!(template_thinks(template), "{template}");
        }
        assert!(!template_thinks("{{ messages[0].content }}"));
    }

    #[test]
    fn thinking_budgets_by_level() {
        let fields = |effort| make_request_fields(effort).get("thinking_budget_tokens").cloned();
        assert_eq!(fields(ReasoningEffort::Low), Some(json!(512)));
        assert_eq!(fields(ReasoningEffort::Medium), Some(json!(2048)));
        assert_eq!(fields(ReasoningEffort::High), Some(json!(8192)));
        assert_eq!(fields(ReasoningEffort::Max), Some(json!(-1)));
        assert_eq!(fields(ReasoningEffort::None), None);
        assert_eq!(make_request_fields(ReasoningEffort::None)["return_progress"], true);
    }

    #[tokio::test]
    async fn asks_again_after_a_server_that_did_not_say_it_was_llama_server() {
        let server = serve(vec![
            Reply::json(500, json!({})),
            Reply::json(200, json!({ "build_info": "b1" })),
        ])
        .await;
        assert!(!is_llama_server(&server.base_url()).await);
        assert!(is_llama_server(&server.base_url()).await);
        assert!(is_llama_server(&server.base_url()).await);
        assert_eq!(server.requests().len(), 2);
    }

    #[tokio::test]
    async fn lists_running_context_load_state_and_a_loaded_models_template() {
        let server = serve_paths(vec![
            (
                "/v1/models",
                Reply::json(
                    200,
                    json!({ "data": [
                        { "id": "a", "status": { "value": "loaded", "preset": "model = a\nctx-size = 16384\n" } },
                        { "id": "b", "status": { "value": "unloaded" } },
                    ] }),
                ),
            ),
            (
                "/props",
                Reply::json(
                    200,
                    json!({ "chat_template": "<think></think>", "chat_template_caps": { "supports_tools": true } }),
                ),
            ),
        ])
        .await;
        let connection = ListConnection {
            base_url: server.base_url(),
            ..ListConnection::default()
        };
        let listed = list_models(&connection).await.unwrap_or_default();
        assert_eq!(listed[0].report.context_tokens, Some(16384));
        assert_eq!(listed[0].loaded, Some(true));
        assert_eq!(listed[0].report.tools, Some(true));
        assert_eq!(listed[0].report.reasoning, Some(true));
        assert_eq!(listed[1].loaded, Some(false));
        assert_eq!(listed[1].report.tools, None);
        let asked = server
            .requests()
            .iter()
            .filter(|r| r.path().starts_with("/props"))
            .count();
        assert_eq!(asked, 1);
    }
}
