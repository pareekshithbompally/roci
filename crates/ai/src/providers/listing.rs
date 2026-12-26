//! Model lists: each provider's or server's list format, found by name or detected once, read into listed models.

use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::Duration;

use parking_lot::Mutex;
use roci_core::models::registry::ModelProvider;
use roci_core::models::registry::report::ListedModel;
use roci_core::models::registry::sources::{
    REMOTE_OLLAMA_PROVIDER, is_local_provider, needs_api_key, read_provider_credentials,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{assemblyai, deepgram, elevenlabs, gemini, llama_server, openai_compatible, xai};
use crate::{Error, Result};

/// A model-list format; each is read by one lister shared by every provider that speaks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ListStyle {
    Openai,
    Gemini,
    Ollama,
    Lmstudio,
    LlamaServer,
    Deepgram,
    AssemblyAi,
    ElevenLabs,
    Xai,
}

/// Providers whose list isn't OpenAI-style; any other lists OpenAI-style, and a server's format is asked of it.
fn find_named_style(provider: &str) -> Option<ListStyle> {
    match provider {
        "gemini" => Some(ListStyle::Gemini),
        "deepgram" => Some(ListStyle::Deepgram),
        "assemblyai" => Some(ListStyle::AssemblyAi),
        "elevenlabs" => Some(ListStyle::ElevenLabs),
        "xai" => Some(ListStyle::Xai),
        REMOTE_OLLAMA_PROVIDER => Some(ListStyle::Ollama),
        _ => None,
    }
}

/// Formats a server is checked for (all at once; the first here that answers wins).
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
    /// The same connection with `scheme` and its key as the one header, for a provider that takes its key its own way.
    pub(crate) fn with_key_header(&self, name: &str, scheme: &str) -> ListConnection {
        let key = self.api_key.as_deref().unwrap_or_default();
        ListConnection {
            headers: vec![(name.to_owned(), format!("{scheme}{key}"))],
            ..self.clone()
        }
    }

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

/// The one request every lister makes.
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

/// True when the server answers the path with `field`: LM Studio answers 200 to a path it doesn't know.
pub(crate) async fn answers(url: &str, field: &str, connection: &ListConnection) -> bool {
    get_json(url, connection)
        .await
        .is_ok_and(|answer| answer.get(field).is_some_and(|value| !value.is_null()))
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
        ListStyle::Deepgram => deepgram::list_models(connection).await,
        ListStyle::AssemblyAi => assemblyai::list_models(connection).await,
        ListStyle::ElevenLabs => elevenlabs::list_models(connection).await,
        ListStyle::Xai => xai::list_models(connection).await,
    }
}

/// Whether the server at `connection` speaks `style` (only formats a server can be recognised by).
async fn recognises(style: ListStyle, connection: &ListConnection) -> bool {
    match style {
        ListStyle::Ollama => openai_compatible::recognises_ollama(connection).await,
        ListStyle::Lmstudio => openai_compatible::recognises_lm_studio(connection).await,
        ListStyle::LlamaServer => llama_server::is_llama_server(connection).await,
        _ => false,
    }
}

/// Formats detected per server address, kept until the server is next checked.
static DETECTED: LazyLock<Mutex<HashMap<String, ListStyle>>> = LazyLock::new(Mutex::default);

/// Drops what the server at `base_url` was taken for: another app may answer there now.
pub(crate) fn forget_server(base_url: &str) {
    DETECTED.lock().remove(base_url);
    llama_server::forget_server(base_url);
}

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

/// A local server's models: its OpenAI-style list must answer first.
async fn list_server(connection: &ListConnection) -> Result<Vec<ListedModel>> {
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
        list_server(connection).await
    } else {
        openai_compatible::list_models(connection).await
    }
}

/// How a saved provider is asked: its key in both Authorization and x-api-key for compatibility, a server within its time.
pub(crate) fn make_list_connection(provider: &ModelProvider) -> Result<ListConnection> {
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
    Ok(ListConnection {
        timeout: is_local_provider(id).then(|| openai_compatible::probe_timeout(&base_url)),
        base_url,
        api_key: (!api_key.is_empty()).then_some(api_key),
        headers,
    })
}

/// A saved provider's models from its list: a test, a scan of the servers and Add Model all ask here.
pub async fn fetch_provider_models(provider: &ModelProvider) -> Result<Vec<ListedModel>> {
    let id = provider.provider.as_str();
    let connection = make_list_connection(provider)?;
    if is_local_provider(id) {
        forget_server(&connection.base_url);
    }
    list_models(id, &connection)
        .await
        .map_err(|error| error.for_provider(id))
        .inspect_err(|error| tracing::warn!("fetching models failed for {id}: {error}"))
}
