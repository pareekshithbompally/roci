//! The Mac's llama-server engine: llama.cpp's own server, bundled with the app (`Paths::llama_server`) and run as a
//! router. The app writes its model presets (one section per downloaded catalog model) and starts it on first use;
//! llama.cpp loads each model in a process of its own, unloads the least recently used one when memory runs short and
//! sleeps idle ones. The app only starts, restarts and stops it. Chat goes to it from `ai` (OpenAI-compatible, at
//! `get_running_server_url`); search and read-aloud from here.
//! Three layers set it up: the engine's flags (Settings › Providers › On this device), each chat model's preset (its
//! maker's values under the user's, from Personalization › Model Tuning), and what a request asks.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::{Value, json};

use super::catalog::{self, Kind, LocalModel};
use super::storage;
use crate::{Error, Paths, Result};

/// The longest a start may take before it is given up (the router reads its presets; no model loads yet).
const START_TIMEOUT: Duration = Duration::from_secs(30);
/// What the server prints once it takes requests.
const READY_LINE: &str = "listening on http://";

/// The running server: its process, address, and the flags and presets it started with.
struct Running {
    child: Child,
    url: String,
    config: String,
}

static SERVER: Mutex<Option<Running>> = Mutex::new(None);

/// The engine-wide flags (Settings › Providers › On this device); the default holds until Settings sends them.
#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "snake_case")]
pub struct EngineSettings {
    /// Minutes an unused model stays loaded before llama.cpp sleeps it; 0 keeps it until the app quits.
    pub idle_minutes: u64,
    /// MiB of memory kept free: the router unloads the least recently used model until a new one fits, and --fit sizes
    /// what is unset to leave it.
    pub memory_margin_mib: u32,
    /// MiB each model's process keeps of earlier prompts, so going back to a chat needn't read it again; 0 keeps none.
    pub cache_ram_mib: u32,
    /// The most models loaded at once; 0: as many as memory holds.
    pub models_max: u32,
}

impl Default for EngineSettings {
    /// Settings' defaults (`LOCAL_MODELS_CONFIG.engine`).
    fn default() -> Self {
        Self {
            idle_minutes: 5,
            memory_margin_mib: 1024,
            cache_ram_mib: 1024,
            models_max: 0,
        }
    }
}

/// A chat model's preset options in llama-server's names (`temp`, `ctx-size` …), as Model Tuning resolves them.
pub type ModelOptions = HashMap<String, Value>;

/// What the next start writes: the engine's flags and each chat model's options, by catalog id.
#[derive(Default)]
struct Config {
    engine: EngineSettings,
    models: HashMap<String, ModelOptions>,
}

static CONFIG: LazyLock<Mutex<Config>> = LazyLock::new(Mutex::default);

/// The preset keys a chat model's options may set; the model and its drafting are the app's to write (its tuning's
/// `spec-type = none` only leaves drafting out).
const TUNABLE: &[&str] = &[
    "temp",
    "top-p",
    "top-k",
    "min-p",
    "repeat-penalty",
    "presence-penalty",
    "frequency-penalty",
    "repeat-last-n",
    "dry-multiplier",
    "n-predict",
    "reasoning-budget",
    "ctx-size",
    "cache-type-k",
    "cache-type-v",
];

/// The server's address (`http://127.0.0.1:<port>`), starting it first when it isn't running (blocking: a start waits
/// for its ready line).
pub fn get_server_address(paths: &Paths) -> Result<String> {
    let mut server = SERVER.lock();
    if let Some(running) = server.as_mut()
        && matches!(running.child.try_wait(), Ok(None))
    {
        return Ok(running.url.clone());
    }
    let running = start_server(paths)?;
    let url = running.url.clone();
    *server = Some(running);
    Ok(url)
}

/// The server's base URL while it runs; None when it isn't (for `ai`'s llama-server provider).
pub fn get_running_server_url() -> Option<String> {
    let mut server = SERVER.lock();
    let running = server.as_mut()?;
    matches!(running.child.try_wait(), Ok(None)).then(|| running.url.clone())
}

/// Stops the server (and with it every model process); the next use starts it again with the current presets. The
/// downloaded models or their folder changing stops it too (the router reads its presets only at its start).
pub fn stop_server() {
    if let Some(mut running) = SERVER.lock().take() {
        end_process(&mut running.child);
        tracing::info!("llama-server stopped");
    }
}

/// Kills a server process and waits for it to exit.
fn end_process(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// A model of `kind` was downloaded or removed: the server restarts only when it serves that kind, as a restart ends a
/// reply or embedding in flight.
pub fn restart_for_model(kind: Kind) {
    if serves_kind(kind) {
        stop_server();
    }
}

/// Takes the engine's flags and every chat model's options; true when the running server started with others (a
/// restart applies them). Blocking: it waits for a start in progress and reads the model files.
pub fn configure_server(paths: &Paths, engine: EngineSettings, models: HashMap<String, ModelOptions>) -> bool {
    *CONFIG.lock() = Config { engine, models };
    is_restart_pending(paths)
}

/// Whether the running server's flags or presets differ from the current ones; false while it isn't running.
pub fn is_restart_pending(paths: &Paths) -> bool {
    let Some(running) = SERVER.lock().as_ref().map(|running| running.config.clone()) else {
        return false;
    };
    let args = build_engine_args(&CONFIG.lock().engine);
    running != build_config_text(&args, &build_presets(paths))
}

/// Applies changed presets or engine settings: stops the server and starts it again (blocking).
pub fn restart_server(paths: &Paths) -> Result<String> {
    stop_server();
    get_server_address(paths)
}

/// The flags and presets a start uses, as one text to compare.
fn build_config_text(args: &[String], presets: &str) -> String {
    format!("{}\n{presets}", args.join(" "))
}

/// Unit-length vectors for `texts` from search's embedding model, in order, starting the server first when needed.
pub async fn embed_texts_on_server(paths: &Paths, texts: &[String]) -> Result<Vec<Vec<f32>>> {
    let model = catalog::find_search_embedder()?;
    let response = post_to_server(paths, "/v1/embeddings", json!({ "model": model.id, "input": texts })).await?;
    let reply: Value = response.json().await?;
    let mut rows: Vec<(usize, Vec<f32>)> = serde_json::from_value::<Vec<Value>>(reply["data"].clone())
        .map_err(|e| Error::Internal(e.to_string()))?
        .into_iter()
        .map(|row| {
            (
                row["index"].as_u64().unwrap_or(0) as usize,
                serde_json::from_value(row["embedding"].clone()).unwrap_or_default(),
            )
        })
        .collect();
    rows.sort_by_key(|(index, _)| *index);
    Ok(rows.into_iter().map(|(_, vector)| normalize_vector(vector)).collect())
}

/// One sentence spoken by the voice model `id`, as WAV bytes (decoding them is `speech`'s).
pub async fn speak_on_server(paths: &Paths, id: &str, text: &str, voice: Option<&str>) -> Result<Vec<u8>> {
    let mut body = json!({ "model": id, "input": text, "response_format": "wav" });
    if let Some(voice) = voice {
        body["voice"] = json!(voice);
    }
    let response = post_to_server(paths, "/v1/audio/speech", body).await?;
    Ok(response.bytes().await?.to_vec())
}

/// Sends `body` to the server's `path`, starting the server first when needed; an error status is an error with the
/// server's text.
async fn post_to_server(paths: &Paths, path: &str, body: Value) -> Result<reqwest::Response> {
    let paths = paths.clone();
    let address = tokio::task::spawn_blocking(move || get_server_address(&paths)).await??;
    let response = reqwest::Client::new()
        .post(format!("{address}{path}"))
        .json(&body)
        .send()
        .await?;
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let text = response.text().await.unwrap_or_default();
    Err(Error::Internal(format!("llama-server {status}: {text}")))
}

/// Writes the presets, starts the router on a free local port, and waits for its ready line; a start that fails leaves
/// no process behind.
fn start_server(paths: &Paths) -> Result<Running> {
    let binary = get_server_binary(paths)?;
    let home = paths.app_data.join("llama-server");
    let cache = home.join("cache");
    std::fs::create_dir_all(&cache)?;
    end_leftover_server(&home);
    let presets = home.join("models.ini");
    let written = build_presets(paths);
    std::fs::write(&presets, &written)?;
    let args = build_engine_args(&CONFIG.lock().engine);
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())?
        .port();
    let mut child = Command::new(binary)
        .args(["--host", "127.0.0.1", "--port", &port.to_string(), "--models-preset"])
        .arg(&presets)
        .args(&args)
        // The router lists the models in its download cache too: an empty one of the app's leaves only the presets.
        .env("LLAMA_CACHE", &cache)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let Err(error) = wait_until_ready(&home, &mut child) {
        end_process(&mut child);
        return Err(error);
    }
    tracing::info!("llama-server started on port {port} (pid {})", child.id());
    Ok(Running {
        child,
        url: format!("http://127.0.0.1:{port}"),
        config: build_config_text(&args, &written),
    })
}

/// Records the router's pid (for [`end_leftover_server`]), follows its log, and waits for its ready line; the error
/// carries the last line it logged.
fn wait_until_ready(home: &Path, child: &mut Child) -> Result<()> {
    std::fs::write(home.join("server.pid"), child.id().to_string())?;
    let last = Arc::new(Mutex::new(String::new()));
    // The router logs on stderr; it forwards its model processes' logs on stdout (llama.cpp's `LOG`).
    let ready = follow_log(child.stderr.take(), Arc::clone(&last));
    let _ = follow_log(child.stdout.take(), Arc::clone(&last));
    match ready.recv_timeout(START_TIMEOUT) {
        Ok(()) => Ok(()),
        Err(_) => Err(Error::Unavailable(format!(
            "The on-device engine didn't start: {}",
            last.lock()
        ))),
    }
}

/// The router's flags from the engine settings, on Llama.app's baseline: llama.cpp keeps `memory_margin_mib` free (it
/// unloads the least recently used model, and --fit sizes what is unset, to leave it), sleeps a model idle that long, and
/// caps each model's prompt cache. Drafting is each model's own (its preset): the router lays these flags over every
/// preset, so one here would reach every model.
fn build_engine_args(engine: &EngineSettings) -> Vec<String> {
    let idle = if engine.idle_minutes == 0 {
        -1
    } else {
        (engine.idle_minutes * 60) as i64
    };
    let margin = engine.memory_margin_mib.to_string();
    [
        ("--models-max", engine.models_max.to_string()),
        ("--models-memory-margin", margin.clone()),
        ("--fit-target", margin),
        ("--sleep-idle-seconds", idle.to_string()),
        ("--cache-ram", engine.cache_ram_mib.to_string()),
    ]
    .into_iter()
    .flat_map(|(flag, value)| [flag.to_string(), value])
    .collect()
}

/// A log line's level: its warnings and errors at warn, the rest at debug.
#[derive(Debug, PartialEq, Eq)]
enum LogLevel {
    Warn,
    Debug,
}

/// Forwards one of the server's output streams into the app's log, keeping its last line in `last`, and signals once
/// it reports itself ready.
fn follow_log(stream: Option<impl Read + Send + 'static>, last: Arc<Mutex<String>>) -> mpsc::Receiver<()> {
    let (ready, signal) = mpsc::channel();
    if let Some(stream) = stream {
        std::thread::spawn(move || {
            for line in BufReader::new(stream).lines().map_while(std::result::Result::ok) {
                if line.contains(READY_LINE) {
                    let _ = ready.send(());
                }
                match read_log_level(&line) {
                    LogLevel::Warn => tracing::warn!("llama-server: {line}"),
                    LogLevel::Debug => tracing::debug!("llama-server: {line}"),
                }
                *last.lock() = line;
            }
        });
    }
    signal
}

/// A log line's level by llama.cpp's own marker (`common/log.cpp`: an optional `[port]` of a model process, an optional
/// timestamp, then `W` or `E`): its warnings and errors at warn, the rest at debug.
fn read_log_level(line: &str) -> LogLevel {
    let line = line.trim_start();
    let line = line
        .strip_prefix('[')
        .and_then(|rest| rest.split_once("] "))
        .map_or(line, |(_, rest)| rest);
    let mut words = line.split(' ');
    let first = words.next().unwrap_or_default();
    let stamped = !first.is_empty() && first.chars().all(|c| c.is_ascii_digit() || c == '.');
    let marker = if stamped {
        words.next().unwrap_or_default()
    } else {
        first
    };
    if matches!(marker, "W" | "E") {
        LogLevel::Warn
    } else {
        LogLevel::Debug
    }
}

/// Ends a router left running by an app that didn't quit cleanly (its model processes exit with it).
fn end_leftover_server(home: &Path) {
    let Ok(pid) = std::fs::read_to_string(home.join("server.pid")) else {
        return;
    };
    let pid = pid.trim();
    let name = Command::new("ps")
        .args(["-o", "comm=", "-p", pid])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    if name.is_ok_and(|n| n.ends_with("llama-server")) {
        let _ = Command::new("kill").arg(pid).status();
        tracing::info!("ended a leftover llama-server (pid {pid})");
    }
}

/// The bundled llama-server, as the app gives it.
fn get_server_binary(paths: &Paths) -> Result<PathBuf> {
    paths
        .llama_server
        .clone()
        .ok_or_else(|| Error::Unavailable("this build has no llama-server".into()))
}

/// One preset section per downloaded chat, search and voice model, named by its catalog id; keys are llama-server's
/// options without their dashes.
fn build_presets(paths: &Paths) -> String {
    let mut ini = String::from("; Written by the app at each start; changes here are replaced.\n");
    let config = CONFIG.lock();
    for model in catalog::MODELS
        .iter()
        .filter(|m| serves_kind(m.kind) && storage::is_installed(paths, m))
    {
        let Ok(path) = storage::get_installed_path(paths, model, model.main_file()) else {
            continue;
        };
        let tuned = config.models.get(model.id).filter(|_| model.kind == Kind::Chat);
        ini.push_str(&build_section(
            model.id,
            &path,
            build_model_options(paths, model, tuned),
            tuned,
        ));
    }
    ini
}

/// A model's preset section: its weights and the app's options for it, then its tuned options (allowed keys only).
fn build_section(id: &str, path: &Path, options: Vec<(&'static str, String)>, tuned: Option<&ModelOptions>) -> String {
    let mut text = format!("\n[{id}]\nmodel = {}\n", path.display());
    let tuned = tuned
        .into_iter()
        .flatten()
        .filter(|(key, _)| TUNABLE.contains(&key.as_str()));
    let mut tuned: Vec<(&str, String)> = tuned
        .filter_map(|(key, value)| Some((key.as_str(), format_ini_value(value)?)))
        .collect();
    tuned.sort();
    for (key, value) in options.iter().map(|(k, v)| (*k, v.clone())).chain(tuned) {
        let _ = writeln!(text, "{key} = {value}");
    }
    text
}

/// An option's value as the preset writes it: a number, or a word of llama's (`q8_0`, `none`); anything else is dropped.
fn format_ini_value(value: &Value) -> Option<String> {
    match value {
        Value::Number(number) => Some(number.to_string()),
        Value::String(word) if !word.is_empty() && word.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => {
            Some(word.clone())
        }
        _ => None,
    }
}

/// The models the server runs on the Mac; speech-to-text stays on transcribe.cpp.
fn serves_kind(kind: Kind) -> bool {
    matches!(kind, Kind::Chat | Kind::Embedding | Kind::Voice)
}

/// A model's options beyond its weights, by its kind: a chat model's drafting (no image projector: on-device chat on the
/// Mac takes no images), a voice's projector (its audio decoder), the search model's embedding settings.
fn build_model_options(paths: &Paths, model: &LocalModel, tuned: Option<&ModelOptions>) -> Vec<(&'static str, String)> {
    let file = |name: &dyn Fn(&str) -> bool| {
        model
            .files
            .iter()
            .find(|f| name(f.name))
            .and_then(|f| storage::get_installed_path(paths, model, f).ok())
            .map(|p| p.display().to_string())
    };
    match model.kind {
        Kind::Chat => build_drafting(&file, tuned),
        Kind::Voice => {
            let projector = file(&|n| n.contains("mmproj")).map(|path| ("mmproj", path));
            projector
                .into_iter()
                .chain([("ctx-size", "4096".to_string())])
                .collect()
        }
        Kind::Embedding => vec![
            ("embeddings", "true".to_string()),
            ("ctx-size", "4096".into()),
            ("batch-size", "4096".into()),
            ("ubatch-size", "4096".into()),
        ],
        // Never served (`serves_kind`): speech runs on transcribe.cpp, the reranker in-process for search only.
        Kind::Speech | Kind::Reranker => Vec::new(),
    }
}

/// The path of a model's file whose name passes the test, once downloaded.
type FileOf<'a> = dyn Fn(&dyn Fn(&str) -> bool) -> Option<String> + 'a;

/// A chat model's drafting: none when its tuning turns it off (llama.cpp's default is no drafting), else its own draft,
/// else llama.cpp's default n-gram drafting (`spec-default`, a flag a preset sets with `true`).
fn build_drafting(file: &FileOf, tuned: Option<&ModelOptions>) -> Vec<(&'static str, String)> {
    if tuned.and_then(|t| t.get("spec-type")).is_some_and(|t| t == "none") {
        return Vec::new();
    }
    let own = build_draft_options(file);
    if own.is_empty() {
        vec![("spec-default", "true".to_string())]
    } else {
        own
    }
}

/// A model's own speculative-decoding draft (an MTP head or a DFlash model) as preset options, at Llama.app's lengths.
fn build_draft_options(file: &FileOf) -> Vec<(&'static str, String)> {
    if let Some(draft) = file(&|n| n.starts_with("mtp-")) {
        return vec![
            ("spec-type", "draft-mtp".to_string()),
            ("spec-draft-model", draft),
            ("spec-draft-n-max", "3".into()),
        ];
    }
    file(&|n| n.contains("DFlash"))
        .map(|draft| {
            vec![
                ("spec-type", "draft-dflash".to_string()),
                ("spec-draft-model", draft),
                ("spec-draft-n-max", "7".into()),
            ]
        })
        .unwrap_or_default()
}

fn normalize_vector(vector: Vec<f32>) -> Vec<f32> {
    let norm = vector.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm == 0.0 {
        vector
    } else {
        vector.into_iter().map(|x| x / norm).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIR: &str = "/models/gemma-4-e2b";

    /// Gemma 4 E2B's files, as `build_model_options` finds them once downloaded.
    fn gemma_file(name: &dyn Fn(&str) -> bool) -> Option<String> {
        [
            "gemma-4-E2B-it-Q4_0.gguf",
            "mmproj-gemma-4-E2B-it-Q8_0.gguf",
            "mtp-gemma-4-E2B-it-Q4_0.gguf",
        ]
        .iter()
        .find(|f| name(f))
        .map(|f| format!("{DIR}/{f}"))
    }

    fn tuned(value: Value) -> ModelOptions {
        serde_json::from_value(value).unwrap()
    }

    /// Gemma 4 E2B's section as a fresh start writes it: its weights, its draft, then its tuned options (Model Tuning's
    /// merge of the maker's values, the app's and the user's), with anything outside the allow-list dropped.
    #[test]
    fn a_chat_model_section_carries_its_tuning() {
        let tuned = tuned(json!({
            "temp": 1.0, "top-p": 0.95, "top-k": 64, "min-p": 0.0, "presence-penalty": 0.0, "repeat-penalty": 1.0,
            "n-predict": 8192, "reasoning-budget": 1024, "ctx-size": 16384, "cache-type-k": "q8_0", "cache-type-v": "q8_0",
            "model": "/elsewhere.gguf", "temperature": 2, "top-k-bad": "a\nmodel = x", "spec-type": "draft-simple",
        }));
        let options = build_drafting(&gemma_file, Some(&tuned));
        let text = build_section(
            "gemma-4-e2b",
            Path::new(&format!("{DIR}/gemma-4-E2B-it-Q4_0.gguf")),
            options,
            Some(&tuned),
        );
        println!("{text}");
        assert!(
            text.contains("spec-type = draft-mtp\n")
                && text.contains("ctx-size = 16384\n")
                && text.contains("cache-type-k = q8_0\n")
        );
        assert!(
            !text.contains("elsewhere")
                && !text.contains("temperature")
                && !text.contains("bad")
                && !text.contains("draft-simple")
        );
    }

    /// A chat model drafts with its own draft, else with llama.cpp's default n-gram drafting; never when tuned off.
    #[test]
    fn drafting_is_the_models_own_and_can_be_turned_off() {
        let own = build_drafting(&gemma_file, None);
        assert_eq!(own[0], ("spec-type", "draft-mtp".to_string()));
        assert!(!own.iter().any(|(key, _)| *key == "spec-default"));
        assert_eq!(
            build_drafting(&|_: &dyn Fn(&str) -> bool| None, None),
            vec![("spec-default", "true".to_string())]
        );
        let off = tuned(json!({ "spec-type": "none" }));
        assert!(build_drafting(&gemma_file, Some(&off)).is_empty());
        assert!(build_drafting(&|_: &dyn Fn(&str) -> bool| None, Some(&off)).is_empty());
        assert_eq!(
            build_section("m", Path::new("/m.gguf"), Vec::new(), Some(&off)),
            "\n[m]\nmodel = /m.gguf\n"
        );
    }

    #[test]
    fn engine_flags_follow_llama_apps_baseline() {
        let args = build_engine_args(&EngineSettings::default()).join(" ");
        println!("{args}");
        assert_eq!(
            args,
            "--models-max 0 --models-memory-margin 1024 --fit-target 1024 --sleep-idle-seconds 300 --cache-ram 1024"
        );
    }

    /// Lines as llama.cpp's log writes them: the router's own, and a model process's forwarded with its port.
    #[test]
    fn warnings_and_errors_go_to_the_app_s_log_by_llama_s_marker() {
        assert_eq!(
            read_log_level("0.00.012.345 W srv  load_models: ignoring option"),
            LogLevel::Warn
        );
        assert_eq!(
            read_log_level("[ 8081] 0.01.002.003 E failed to load model"),
            LogLevel::Warn
        );
        assert_eq!(read_log_level("E no timestamp"), LogLevel::Warn);
        assert_eq!(
            read_log_level("0.00.012.345 I srv  listening on http://127.0.0.1:1234"),
            LogLevel::Debug
        );
        assert_eq!(read_log_level("[ 8081] Error words without a marker"), LogLevel::Debug);
        assert_eq!(read_log_level(""), LogLevel::Debug);
    }
}
