//! Developer CLI over the backend API: `chat`, `search` and `meetings list`.
//!
//! By default it keeps its own data folder and Keychain item, beside the app's, so it never writes to the app's data;
//! `--data <folder>` points it at another one (the app's own included, on purpose only).

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use roci_api::types::{ItemFilter, ItemKind, KeychainItem, Paths, ProviderUpsertInput};
use roci_api::{ApiError, Backend, BackendConfig, ChatEvent, ChatInput};

const BUNDLE_ID: &str = env!("IDENTITY_BUNDLE_ID");
const DISPLAY_NAME: &str = env!("IDENTITY_DISPLAY_NAME");

#[derive(Parser)]
#[command(about = "Developer CLI over the backend API")]
struct Cli {
    /// The data folder (database, models, files). Default: the CLI's own folder beside the app's.
    #[arg(long, global = true)]
    data: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Ask a question; the answer streams, with each tool call shown on stderr.
    Chat {
        prompt: String,
        /// The model as `provider::model` (e.g. `openai::gpt-4.1-mini`); its key comes from `<PROVIDER>_API_KEY`.
        #[arg(long, conflicts_with = "model_file")]
        model: Option<String>,
        /// The provider's base URL, for an OpenAI-compatible server (Ollama, LM Studio, vLLM, …).
        #[arg(long, requires = "model")]
        base_url: Option<String>,
        /// A GGUF chat model run in this process (llama_local).
        #[arg(long)]
        model_file: Option<PathBuf>,
    },
    /// Search meetings by meaning and words.
    Search {
        query: String,
        #[arg(long, default_value_t = 10)]
        limit: u32,
    },
    /// Meetings.
    Meetings {
        #[command(subcommand)]
        command: MeetingsCommand,
    },
}

#[derive(Subcommand)]
enum MeetingsCommand {
    /// The latest meetings, newest first.
    List {
        #[arg(long, default_value_t = 20)]
        limit: u32,
    },
}

fn read_home() -> Result<PathBuf, ApiError> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| ApiError::new("invalid_input", "HOME is not set"))
}

/// The CLI's paths and Keychain item: the given data folder, else its own folder and item beside the app's.
fn build_config(data: Option<PathBuf>) -> Result<BackendConfig, ApiError> {
    let home = read_home()?;
    let support = home.join("Library/Application Support");
    let own = data.is_none();
    let app_data = data.unwrap_or_else(|| support.join(format!("{BUNDLE_ID}.cli")));
    let keychain = if own {
        KeychainItem {
            service: format!("{DISPLAY_NAME} CLI Safe Storage"),
            account: format!("{DISPLAY_NAME} CLI"),
        }
    } else {
        KeychainItem {
            service: format!("{DISPLAY_NAME} Safe Storage"),
            account: DISPLAY_NAME.to_string(),
        }
    };
    let llama_server = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llama-server-bin/llama-server-aarch64-apple-darwin");
    Ok(BackendConfig {
        paths: Paths {
            database: app_data.join(format!("{}.db", DISPLAY_NAME.to_lowercase())),
            resources: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../core/resources"),
            logs: app_data.join("logs"),
            downloads: home.join("Downloads"),
            llama_server: llama_server.exists().then_some(llama_server),
            app_data,
        },
        keychain,
        app_name: DISPLAY_NAME.to_string(),
        hex_data_dir: support,
        apple_on_device: None,
        apple_speech: None,
        document_reader: None,
        calendar: None,
        notifier: None,
        home_dir: home,
        mcp_command: None,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

/// Saves `provider` (at `base_url`, when given) with `model` as its one model and its key from `<PROVIDER>_API_KEY` (when
/// set), and makes `model` the chat model.
async fn choose_chat_model(backend: &Backend, model: &str, base_url: Option<String>) -> Result<(), ApiError> {
    let (provider, model_id) = model
        .split_once("::")
        .ok_or_else(|| ApiError::new("invalid_input", "--model is `provider::model`"))?;
    let key_var = format!("{}_API_KEY", provider.to_uppercase().replace('-', "_"));
    backend
        .save_provider(ProviderUpsertInput {
            provider: provider.to_string(),
            active: Some(true),
            api_key: std::env::var(&key_var).ok(),
            base_url,
            // The chat model must be one of the provider's saved models, as in the app.
            data: Some(serde_json::json!({ "models": [{ "id": model_id }] }).to_string()),
        })
        .await?;
    let value = serde_json::to_string(model).map_err(|e| ApiError::new("invalid_input", e.to_string()))?;
    backend.set_setting("chatModel".into(), value).await
}

async fn run_chat(
    backend: &Backend,
    prompt: String,
    model: Option<String>,
    base_url: Option<String>,
    model_file: Option<PathBuf>,
) -> Result<(), ApiError> {
    if let Some(model) = &model {
        choose_chat_model(backend, model, base_url).await?;
    }
    let mut stream = backend
        .stream_chat(ChatInput {
            session_id: None,
            text: prompt,
            meeting_id: None,
            mentioned_meeting_ids: Vec::new(),
            reasoning_effort: Default::default(),
            model_file: model_file.map(|p| p.display().to_string()),
        })
        .await?;
    let mut out = std::io::stdout();
    while let Some(event) = stream.next_event().await {
        match event {
            ChatEvent::TextDelta { text } => {
                print!("{text}");
                let _ = out.flush();
            }
            ChatEvent::ReasoningDelta { .. } => {}
            ChatEvent::ToolCallStarted {
                tool_name, input_json, ..
            } => {
                eprintln!("\n→ {tool_name} {input_json}");
            }
            ChatEvent::ToolCallFinished {
                tool_name,
                content,
                is_error,
                ..
            } => {
                let mark = if is_error { "✗" } else { "←" };
                eprintln!("{mark} {tool_name}: {} chars", content.chars().count());
            }
            ChatEvent::SourcesFound { sources } => {
                eprintln!("sources: {}", sources.len());
            }
            ChatEvent::Finished { usage, .. } => {
                println!();
                eprintln!("[done: {usage:?}]");
            }
            ChatEvent::Failed { error } => return Err(error),
        }
    }
    Ok(())
}

async fn run_search(backend: &Backend, query: String, limit: u32) -> Result<(), ApiError> {
    for hit in backend.search_meetings(query, limit, None).await? {
        let text: String = hit.chunk_text.chars().take(160).collect();
        println!("{:.4}  {}  {}", hit.score, hit.meeting_title, text.replace('\n', " "));
    }
    Ok(())
}

async fn list_meetings(backend: &Backend, limit: u32) -> Result<(), ApiError> {
    let filter = ItemFilter {
        kind: Some(ItemKind::Meeting),
        ..Default::default()
    };
    for item in backend.list_items(None, limit, filter).await? {
        if let Some(meeting) = item.meeting {
            println!(
                "{}  {:<11}  {}",
                meeting.created_at, meeting.status.status, meeting.title
            );
        }
    }
    Ok(())
}

/// The environment variable `tracing`'s filter reads (the usual one).
const RUST_LOG_VAR: &str = "RUST_LOG";
/// The variable that lowers the native engines' threshold (core's `models::native_log`).
const LLAMA_LOG_VAR: &str = "LLAMA_LOG";

/// Logs go to `<logs>/cli.log`, never the terminal: stdout carries the answer, stderr the tool calls. `RUST_LOG` sets
/// the filter (default `warn`); `LLAMA_LOG` lets the native engines' messages through at its level.
fn install_logging(logs: &std::path::Path) -> Result<(), ApiError> {
    let io_error = |e: std::io::Error| ApiError::new("io", e.to_string());
    std::fs::create_dir_all(logs).map_err(io_error)?;
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(logs.join("cli.log"))
        .map_err(io_error)?;
    let mut filter = std::env::var(RUST_LOG_VAR).unwrap_or_else(|_| "warn".to_string());
    if let Ok(level) = std::env::var(LLAMA_LOG_VAR) {
        filter.push_str(&format!(",llama={level},transcribe={level}"));
    }
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new(filter))
        .with_writer(std::sync::Mutex::new(file))
        .with_ansi(false)
        .try_init()
        .map_err(|e| ApiError::new("internal", e.to_string()))
}

async fn run_command(cli: Cli) -> Result<(), ApiError> {
    let config = build_config(cli.data)?;
    install_logging(&config.paths.logs)?;
    let backend = Backend::start(config).await?;
    let result = match cli.command {
        Command::Chat {
            prompt,
            model,
            base_url,
            model_file,
        } => run_chat(&backend, prompt, model, base_url, model_file).await,
        Command::Search { query, limit } => run_search(&backend, query, limit).await,
        Command::Meetings {
            command: MeetingsCommand::List { limit },
        } => list_meetings(&backend, limit).await,
    };
    backend.shutdown().await;
    result
}

#[tokio::main]
async fn main() -> ExitCode {
    match run_command(Cli::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error [{}]: {}", error.code, error.message);
            ExitCode::FAILURE
        }
    }
}
