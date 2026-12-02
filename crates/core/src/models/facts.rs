//! Model facts (modalities, tools, thinking, context) and pricing from models.dev, cached on disk; the app's seed describes
//! the speech providers' models models.dev doesn't list.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use parking_lot::RwLock;
use serde_json::{Map, Value, json};

use super::pricing::{CatalogCost, ModelPrice, read_catalog_price};
use super::registry::report::{ListedModel, ModelReport, to_modalities};
use super::registry::spine::strip_cloud_suffix;
use crate::events::{Event, Events};
use crate::{Paths, Result, now_ms};

const API_URL: &str = "https://models.dev/api.json";

/// The catalog file under the app's data folder (the old app's name, so its saved catalog is read).
const CATALOG_FILE: &str = "models-dev.json";
/// Older than this, the app fetches a fresh one in the background and keeps using the one it has.
const REFRESH_AFTER_MS: i64 = 24 * 60 * 60 * 1000;

/// models.dev's section for each of the app's providers (the rest go by their own id).
const PROVIDER_NAME_MAP: &[(&str, &str)] = &[
    ("openai", "openai"),
    ("anthropic", "anthropic"),
    ("openrouter", "openrouter"),
    ("mistral", "mistral"),
    ("groq", "groq"),
    ("gemini", "google"),
    ("local:ollama", "ollama-cloud"),
    ("local:lmstudio", "lmstudio"),
];

/// Catalog sections searched first when a model is matched by a similar name: the labs that make the models, then hosts.
const ORIGIN_PROVIDERS: &[&str] = &[
    "google",
    "openai",
    "anthropic",
    "mistral",
    "meta",
    "alibaba",
    "deepseek",
    "nvidia",
    "ollama-cloud",
    "lmstudio",
];

/// Packaging a served model's name carries that its catalog name doesn't: quant, file format, chat tuning, tag. Matched
/// as `[-_:](?:gguf|mlx|q\d\w*|iq\d\w*|bf16|fp16|f16|fp8|nvfp4|\d+bit|it|instruct|chat|latest|cloud)$`.
const PACKAGING_WORDS: &[&str] = &[
    "gguf", "mlx", "bf16", "fp16", "f16", "fp8", "nvfp4", "it", "instruct", "chat", "latest", "cloud",
];

/// `\w` as JavaScript reads it: ASCII letters, digits and `_`.
fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Whether `tail` (what follows the separator) is one packaging word, to the end.
fn is_packaging(tail: &str) -> bool {
    let quant = |rest: &str| {
        let mut chars = rest.chars();
        chars.next().is_some_and(|c| c.is_ascii_digit()) && chars.all(is_word)
    };
    let bits = |rest: &str| {
        rest.strip_suffix("bit")
            .is_some_and(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
    };
    PACKAGING_WORDS.contains(&tail)
        || tail.strip_prefix('q').is_some_and(quant)
        || tail.strip_prefix("iq").is_some_and(quant)
        || bits(tail)
}

/// The name without its packaging ending, or None when it has none (the leftmost separator that starts one wins).
fn strip_packaging(name: &str) -> Option<&str> {
    name.char_indices()
        .filter(|&(_, c)| matches!(c, '-' | '_' | ':'))
        .find(|&(at, c)| is_packaging(&name[at + c.len_utf8()..]))
        .map(|(at, _)| &name[..at])
}

/// A model name without host, org, tag and packaging, letters and digits only: `hf.co/org/Gemma-4-31B-it-GGUF:Q4_K_M` and
/// `gemma4:31b-cloud` → `gemma431b`.
pub fn name_key(id: &str) -> String {
    let lower = id.to_lowercase();
    let mut name = lower.rsplit('/').next().unwrap_or_default();
    while let Some(stripped) = strip_packaging(name) {
        name = stripped;
    }
    name.chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect()
}

// ── The seed ──

/// USD per minute of audio from a published hourly rate.
const MINUTES_PER_HOUR: f64 = 60.0;

/// One seeded model: what it takes in and gives out, and its price per minute of audio when one is published.
struct SeedModel {
    id: &'static str,
    input: &'static str,
    output: &'static str,
    per_minute: Option<f64>,
}

const fn speech_to_text(id: &'static str, per_minute: Option<f64>) -> SeedModel {
    SeedModel {
        id,
        input: "audio",
        output: "text",
        per_minute,
    }
}

const fn text_to_speech(id: &'static str) -> SeedModel {
    SeedModel {
        id,
        input: "text",
        output: "audio",
        per_minute: None,
    }
}

/// Models models.dev doesn't list, in its own shape so the one catalog lookup answers for them as for any other: what they
/// take in and give out, and their price. Speech providers' current models from their own model pages
/// (developers.deepgram.com/docs/models-languages-overview, elevenlabs.io/docs/overview/models) and published
/// pay-as-you-go rates, checked 2026-11-21; a model with no published rate stays unpriced. models.dev wins whenever it
/// lists a model; new providers' models are added here with an app update.
const SEED: &[(&str, &[SeedModel])] = &[
    (
        "deepgram",
        &[
            // flux streams only; nova bills recorded and live audio at different rates, which one price can't hold:
            // unpriced
            speech_to_text("flux-general-en", Some(0.0065)),
            speech_to_text("flux-general-multi", Some(0.0078)),
            speech_to_text("nova-3", None),
            speech_to_text("nova-3-general", None),
            speech_to_text("nova-3-medical", None),
            speech_to_text("nova-3-pharma", None),
            speech_to_text("nova-2", None),
            speech_to_text("nova-2-general", None),
            speech_to_text("nova-2-meeting", None),
            speech_to_text("nova-2-phonecall", None),
            speech_to_text("nova-2-finance", None),
            speech_to_text("nova-2-conversationalai", None),
            speech_to_text("nova-2-voicemail", None),
            speech_to_text("nova-2-video", None),
            speech_to_text("nova-2-medical", None),
            speech_to_text("nova-2-drivethru", None),
            speech_to_text("nova-2-automotive", None),
            speech_to_text("nova-2-atc", None),
        ],
    ),
    (
        "elevenlabs",
        &[
            speech_to_text("scribe_v3", Some(0.20 / MINUTES_PER_HOUR)),
            speech_to_text("scribe_v3_live", Some(0.22 / MINUTES_PER_HOUR)),
            speech_to_text("scribe_v2", Some(0.22 / MINUTES_PER_HOUR)),
            speech_to_text("scribe_v2_realtime", Some(0.39 / MINUTES_PER_HOUR)),
            speech_to_text("scribe_v2_medical", Some(0.22 / MINUTES_PER_HOUR)),
            // voices are billed by the character, which no price field holds: unpriced
            text_to_speech("eleven_v4"),
            text_to_speech("eleven_v4_turbo"),
            text_to_speech("eleven_v3"),
            text_to_speech("eleven_v3_conversational"),
            text_to_speech("eleven_multilingual_v2"),
            text_to_speech("eleven_flash_v2_5"),
            text_to_speech("eleven_flash_v2"),
        ],
    ),
];

fn find_seeded_models(provider: &str) -> &'static [SeedModel] {
    SEED.iter()
        .find(|(p, _)| *p == provider)
        .map_or(&[], |(_, models)| models)
}

/// A seeded model as the catalog describes its models.
fn to_catalog_model(model: &SeedModel) -> Value {
    let mut entry = json!({
        "id": model.id,
        "modalities": { "input": [model.input], "output": [model.output] },
    });
    if let Some(per_minute) = model.per_minute {
        entry["cost"] = json!({ "per_minute": per_minute });
    }
    entry
}

// ── One loaded catalog ──

/// A models.dev catalog as loaded (providers in the order models.dev lists them), with its name index built once.
struct CatalogData {
    providers: Map<String, Value>,
    /// Every catalog model's (section, id) by its name key, origin labs first so their entry wins.
    by_name: OnceLock<HashMap<String, (String, String)>>,
}

impl CatalogData {
    fn models_of(&self, section: &str) -> Option<&Map<String, Value>> {
        self.providers.get(section)?.get("models")?.as_object()
    }

    fn get_by_name(&self, key: &str) -> Option<&Value> {
        let index = self.by_name.get_or_init(|| {
            let mut order: Vec<&str> = ORIGIN_PROVIDERS.to_vec();
            order.extend(
                self.providers
                    .keys()
                    .map(String::as_str)
                    .filter(|id| !ORIGIN_PROVIDERS.contains(id)),
            );
            let mut by_key = HashMap::new();
            for section in order {
                for model_id in self.models_of(section).into_iter().flat_map(Map::keys) {
                    let key = name_key(model_id);
                    if !key.is_empty() {
                        by_key
                            .entry(key)
                            .or_insert_with(|| (section.to_string(), model_id.clone()));
                    }
                }
            }
            by_key
        });
        let (section, model_id) = index.get(key)?;
        self.models_of(section)?.get(model_id)
    }
}

/// What the catalog says about a model, and whether that came from the model's own entry (`exact`) or one with a similar
/// name.
#[derive(Debug, Clone, PartialEq)]
pub struct CatalogMatch {
    pub report: ModelReport,
    pub exact: bool,
}

/// The catalog as loaded now: models.dev's when there is one, and always the seed. Cheap to clone.
#[derive(Clone, Default)]
pub struct Catalog {
    data: Option<Arc<CatalogData>>,
}

impl std::fmt::Debug for Catalog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Catalog").field("loaded", &self.data.is_some()).finish()
    }
}

/// A catalog worth keeping: an object with at least one provider; anything else never replaces the one we have.
fn read_catalog(value: Value) -> Option<Map<String, Value>> {
    match value {
        Value::Object(map) if !map.is_empty() => Some(map),
        _ => None,
    }
}

impl Catalog {
    /// The seed alone (no models.dev catalog loaded).
    pub fn empty() -> Self {
        Self::default()
    }

    /// A catalog from models.dev's JSON (`{ provider: { id, name, models: { id: model } } }`); None when it isn't one.
    pub fn from_json(value: Value) -> Option<Self> {
        read_catalog(value).map(|providers| Catalog {
            data: Some(Arc::new(CatalogData {
                providers,
                by_name: OnceLock::new(),
            })),
        })
    }

    /// Whether models.dev's catalog is loaded (the seed always is).
    pub fn is_loaded(&self) -> bool {
        self.data.is_some()
    }

    /// A model's entry: models.dev's, else the seed's for the providers models.dev doesn't list.
    fn find_model(&self, provider: &str, model_id: &str) -> Option<Value> {
        self.find_in_catalog(provider, model_id).cloned().or_else(|| {
            find_seeded_models(provider)
                .iter()
                .find(|m| m.id == model_id)
                .map(to_catalog_model)
        })
    }

    /// The seeded models of a provider models.dev doesn't list, for Add Model to offer; nothing is reported, so a model
    /// added from them keeps no copy of the seed's facts and is always described by this catalog (models.dev first).
    pub fn list_seeded_models(&self, provider: &str) -> Vec<ListedModel> {
        find_seeded_models(provider)
            .iter()
            .map(|m| ListedModel {
                id: m.id.to_string(),
                report: ModelReport::default(),
                loaded: None,
            })
            .collect()
    }

    /// The raw model entry in models.dev's catalog.
    fn find_in_catalog(&self, provider: &str, model_id: &str) -> Option<&Value> {
        let data = self.data.as_ref()?;
        let section = PROVIDER_NAME_MAP
            .iter()
            .find(|(p, _)| *p == provider)
            .map_or(provider, |(_, s)| s);
        let models = data.models_of(section)?;

        // Try exact match first; a server's cloud model is listed under its name without the cloud ending.
        if let Some(exact) = models
            .get(model_id)
            .or_else(|| models.get(strip_cloud_suffix(model_id)))
        {
            return Some(exact);
        }

        // Try stripping provider prefix (e.g., "openai/gpt-5" → "gpt-5")
        models.values().find(|model| {
            model["id"]
                .as_str()
                .and_then(|id| id.split_once('/'))
                .is_some_and(|(_, rest)| rest == model_id)
        })
    }

    /// The entry of a model with a similar name (its name key).
    fn find_similar(&self, model_id: &str) -> Option<&Value> {
        self.data.as_ref()?.get_by_name(&name_key(model_id))
    }

    /// A model's name as the catalog writes it ("Gemini 3.1 Flash Lite"): its own entry, else one with a similar name (a
    /// server's packaged `ggml-org/LFM3-Omni-2B-GGUF:Q8_0`); None when neither.
    pub fn get_catalog_name(&self, provider: &str, model_id: &str) -> Option<String> {
        let own = self
            .find_model(provider, model_id)
            .and_then(|m| m["name"].as_str().map(str::to_string));
        own.or_else(|| {
            self.find_similar(model_id)
                .and_then(|m| m["name"].as_str().map(str::to_string))
        })
    }

    /// What the catalog says about a model: its own entry (`exact`), else one with a similar name; None when neither.
    pub fn get_catalog_report(&self, provider: &str, model_id: &str) -> Option<CatalogMatch> {
        if let Some(exact) = self.find_model(provider, model_id) {
            return Some(CatalogMatch {
                report: read_report(&exact),
                exact: true,
            });
        }
        self.find_similar(model_id).map(|similar| CatalogMatch {
            report: read_report(similar),
            exact: false,
        })
    }

    /// A model's price from its catalog entry: per 1M tokens when both token rates are stated, per minute of audio when
    /// that is; None when neither is.
    pub fn get_pricing(&self, provider: &str, model_id: &str) -> Option<ModelPrice> {
        let model = self.find_model(provider, model_id)?;
        let cost = model.get("cost")?.as_object()?;
        let rate = |key: &str| cost.get(key).and_then(Value::as_f64);
        read_catalog_price(&CatalogCost {
            input: rate("input"),
            output: rate("output"),
            cache_read: rate("cache_read"),
            cache_write: rate("cache_write"),
            per_minute: rate("per_minute"),
        })
    }
}

/// What a catalog entry states, in the shape every source reports.
fn read_report(model: &Value) -> ModelReport {
    let modalities = |side: &str| -> Vec<String> {
        model["modalities"][side]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m.as_str().map(str::to_string))
            .collect()
    };
    let has_modalities = model.get("modalities").is_some_and(|m| !m.is_null());
    ModelReport {
        input: has_modalities.then(|| to_modalities(&modalities("input"))),
        output: has_modalities.then(|| to_modalities(&modalities("output"))),
        tools: model.get("tool_call").and_then(Value::as_bool),
        reasoning: model.get("reasoning").and_then(Value::as_bool),
        context_tokens: model["limit"]["context"].as_u64().filter(|&n| n != 0),
    }
}

// ── The catalog on disk and its refresh ──

/// models.dev's catalog for the whole app: loaded once from disk (fetched when there is none), refreshed in the
/// background once a day. Cheap to clone; every clone shares the one catalog.
#[derive(Clone)]
pub struct ModelsDev {
    inner: Arc<Inner>,
}

struct Inner {
    path: PathBuf,
    url: String,
    client: reqwest::Client,
    events: Events,
    catalog: RwLock<Catalog>,
    /// One load at a time; a second caller waits for the first one's catalog.
    loading: tokio::sync::Mutex<()>,
}

impl std::fmt::Debug for ModelsDev {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ModelsDev")
            .field("path", &self.inner.path)
            .finish_non_exhaustive()
    }
}

impl ModelsDev {
    /// The catalog kept in the app's data folder, fetched from models.dev.
    pub fn new(paths: &Paths, events: Events) -> Self {
        Self::with_source(paths.app_data.join(CATALOG_FILE), API_URL.to_string(), events)
    }

    fn with_source(path: PathBuf, url: String, events: Events) -> Self {
        Self {
            inner: Arc::new(Inner {
                path,
                url,
                client: reqwest::Client::new(),
                events,
                catalog: RwLock::default(),
                loading: tokio::sync::Mutex::new(()),
            }),
        }
    }

    /// The catalog as loaded now (the seed alone before `ensure_loaded`).
    pub fn get_catalog(&self) -> Catalog {
        self.inner.catalog.read().clone()
    }

    pub fn is_loaded(&self) -> bool {
        self.inner.catalog.read().is_loaded()
    }

    /// Fetches the catalog and keeps it in memory and on disk; false when it couldn't be fetched (the one we have stays).
    pub async fn fetch_catalog(&self) -> bool {
        let data = match self.download_catalog().await {
            Ok(Some(data)) => data,
            Ok(None) => {
                tracing::error!("models.dev sent no catalog; keeping the one we have");
                return false;
            }
            Err(error) => {
                tracing::error!("failed to fetch the models.dev catalog: {error}");
                return false;
            }
        };
        let saved = json!({ "fetchedAt": now_ms(), "data": Value::Object(data.clone()) });
        if let Some(catalog) = Catalog::from_json(Value::Object(data)) {
            *self.inner.catalog.write() = catalog;
        }
        if let Err(error) = self.write_saved(&saved).await {
            tracing::warn!("catalog not saved to disk: {error}");
        }
        tracing::info!("fetched the models.dev catalog");
        true
    }

    /// The catalog models.dev sends; None when what it sent isn't one.
    async fn download_catalog(&self) -> Result<Option<Map<String, Value>>> {
        let response = self.inner.client.get(&self.inner.url).send().await?;
        if !response.status().is_success() {
            return Err(crate::Error::Network(format!(
                "API request failed: {}",
                response.status()
            )));
        }
        let value: Value = response.json().await?;
        Ok(read_catalog(value))
    }

    /// The catalog on disk with when it was fetched, or None when there is none or it can't be read.
    async fn read_saved(&self) -> Option<(i64, Catalog)> {
        let text = match tokio::fs::read_to_string(&self.inner.path).await {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
            Err(error) => {
                tracing::warn!("saved catalog unreadable, fetching again: {error}");
                return None;
            }
        };
        let mut saved: Value = match serde_json::from_str(&text) {
            Ok(saved) => saved,
            Err(error) => {
                tracing::warn!("saved catalog unreadable, fetching again: {error}");
                return None;
            }
        };
        let fetched_at = saved["fetchedAt"].as_f64()? as i64;
        let catalog = Catalog::from_json(saved["data"].take())?;
        Some((fetched_at, catalog))
    }

    /// Writes to a temporary name, then renames over the old file, so a half-written catalog is never read.
    async fn write_saved(&self, saved: &Value) -> Result<()> {
        let path = &self.inner.path;
        let temporary = PathBuf::from(format!("{}.tmp", path.display()));
        tokio::fs::write(&temporary, serde_json::to_vec(saved)?).await?;
        tokio::fs::rename(&temporary, path).await?;
        Ok(())
    }

    /// Loads the saved catalog once (fetching when there is none); an old one is used while a fresh one loads behind it
    /// (`Event::ModelFactsUpdated` once it's in).
    pub async fn ensure_loaded(&self) {
        if self.is_loaded() {
            return;
        }
        let _loading = self.inner.loading.lock().await;
        if self.is_loaded() {
            return;
        }
        self.load_catalog().await;
    }

    async fn load_catalog(&self) {
        let Some((fetched_at, catalog)) = self.read_saved().await else {
            self.fetch_catalog().await;
            return;
        };
        *self.inner.catalog.write() = catalog;
        if now_ms() - fetched_at < REFRESH_AFTER_MS {
            return;
        }
        let models_dev = self.clone();
        tokio::spawn(async move {
            if models_dev.fetch_catalog().await {
                models_dev.inner.events.send_event(Event::ModelFactsUpdated);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use parking_lot::Mutex;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    fn catalog_with(model: &str) -> Value {
        json!({ "openai": { "id": "openai", "models": { model: { "id": model, "cost": { "input": 1, "output": 2 } } } } })
    }

    /// A local server answering every request with `status` and `body` once `open` lets it (each request counted).
    async fn serve(status: u16, body: Value) -> (String, Arc<Mutex<usize>>, Arc<tokio::sync::Notify>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/api.json", listener.local_addr().unwrap());
        let count = Arc::new(Mutex::new(0));
        let open = Arc::new(tokio::sync::Notify::new());
        let (counted, gate) = (Arc::clone(&count), Arc::clone(&open));
        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    return;
                };
                *counted.lock() += 1;
                let (body, gate) = (body.to_string(), Arc::clone(&gate));
                tokio::spawn(async move {
                    let mut buffer = [0u8; 4096];
                    let _ = socket.read(&mut buffer).await;
                    gate.notified().await;
                    let reply = format!(
                        "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = socket.write_all(reply.as_bytes()).await;
                });
            }
        });
        (url, count, open)
    }

    fn save(path: &std::path::Path, fetched_at: i64, data: Value) {
        std::fs::write(path, json!({ "fetchedAt": fetched_at, "data": data }).to_string()).unwrap();
    }

    fn read_saved_data(path: &std::path::Path) -> Value {
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        saved["data"].clone()
    }

    #[tokio::test]
    async fn a_fresh_saved_catalog_is_used_without_fetching() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CATALOG_FILE);
        save(&path, now_ms(), catalog_with("saved"));
        let (url, count, _open) = serve(200, catalog_with("new")).await;
        let models_dev = ModelsDev::with_source(path, url, Events::new());
        models_dev.ensure_loaded().await;
        assert_eq!(*count.lock(), 0);
        assert!(models_dev.get_catalog().get_pricing("openai", "saved").is_some());
    }

    #[tokio::test]
    async fn an_old_saved_catalog_serves_at_once_and_a_fresh_one_replaces_it_behind() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CATALOG_FILE);
        save(&path, 0, catalog_with("old"));
        let (url, _count, open) = serve(200, catalog_with("new")).await;
        let events = Events::new();
        let mut updates = events.subscribe_events();
        let models_dev = ModelsDev::with_source(path.clone(), url, events);
        models_dev.ensure_loaded().await;
        assert!(models_dev.get_catalog().get_pricing("openai", "old").is_some());
        open.notify_one();
        assert!(matches!(updates.recv().await.unwrap(), Event::ModelFactsUpdated));
        assert_eq!(read_saved_data(&path), catalog_with("new"));
        assert!(!PathBuf::from(format!("{}.tmp", path.display())).exists());
        assert!(models_dev.get_catalog().get_pricing("openai", "new").is_some());
    }

    #[tokio::test]
    async fn a_good_catalog_is_never_replaced_by_an_empty_or_failed_download() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CATALOG_FILE);
        save(&path, now_ms(), catalog_with("good"));
        let (empty_url, _, empty_open) = serve(200, json!({})).await;
        let models_dev = ModelsDev::with_source(path.clone(), empty_url, Events::new());
        models_dev.ensure_loaded().await;
        empty_open.notify_one();
        assert!(!models_dev.fetch_catalog().await);

        let (failed_url, _, failed_open) = serve(503, json!({})).await;
        let failing = ModelsDev::with_source(path.clone(), failed_url, Events::new());
        failing.ensure_loaded().await;
        failed_open.notify_one();
        assert!(!failing.fetch_catalog().await);
        assert!(failing.get_catalog().get_pricing("openai", "good").is_some());
        assert_eq!(read_saved_data(&path), catalog_with("good"));
    }

    #[test]
    fn a_name_key_drops_host_org_tag_and_packaging() {
        assert_eq!(name_key("hf.co/org/Gemma-4-31B-it-GGUF:Q4_K_M"), "gemma431b");
        assert_eq!(name_key("gemma4:31b-cloud"), "gemma431b");
        assert_eq!(name_key("ggml-org/LFM3-Omni-2B-GGUF:Q8_0"), "lfm3omni2b");
        assert_eq!(name_key("model-4bit"), "model");
    }

    #[test]
    fn a_similar_name_matches_the_origin_lab_first() {
        let catalog = Catalog::from_json(json!({
            "host": { "models": { "gemma-4-31b": { "id": "gemma-4-31b", "name": "Host Gemma" } } },
            "google": { "models": { "gemma-4-31b-it": { "id": "gemma-4-31b-it", "name": "Gemma 4 31B",
                "modalities": { "input": ["text", "image"], "output": ["text"] }, "tool_call": true } } },
        }))
        .unwrap();
        assert_eq!(
            catalog.get_catalog_name("local:x", "gemma4:31b").as_deref(),
            Some("Gemma 4 31B")
        );
        let similar = catalog.get_catalog_report("local:x", "gemma4:31b").unwrap();
        assert!(!similar.exact);
        assert_eq!(similar.report.tools, Some(true));
    }

    #[test]
    fn an_exact_match_also_finds_a_cloud_model_and_a_prefixed_id() {
        let catalog = Catalog::from_json(json!({
            "ollama-cloud": { "models": { "gemma4:31b": { "id": "gemma4:31b", "limit": { "context": 0 } } } },
            "openrouter": { "models": { "x": { "id": "openai/gpt-5", "limit": { "context": 400000 } } } },
        }))
        .unwrap();
        let cloud = catalog.get_catalog_report("local:ollama", "gemma4:31b-cloud").unwrap();
        assert!(cloud.exact);
        assert_eq!(cloud.report.context_tokens, None, "a zero context is none");
        let prefixed = catalog.get_catalog_report("openrouter", "gpt-5").unwrap();
        assert_eq!(prefixed.report.context_tokens, Some(400_000));
    }
}
