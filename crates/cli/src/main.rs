//! Developer CLI over the backend API: `chat`, `search`, `meetings list`, `dictate`, `eval` and `retrieval`.
//!
//! By default it keeps its own data folder and Keychain item, beside the app's, so it never writes to the app's data;
//! `--data <folder>` points it at another one (the app's own included, on purpose only).

mod eval;
mod retrieval;

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use roci_api::types::{
    ChatTool, DefaultModelsChange, DictationEnding, DictationIntent, DictationStart, Event, ItemFilter, ItemKind,
    KeychainItem, Paths, ProviderUpsertInput,
};
use roci_api::{AddServerOutcome, ApiError, ApiEvent, Backend, BackendConfig, ChatEvent, ChatInput, ToolState};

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
    /// Dictate from the microphone for `--seconds`: the dictation's events on stderr, its text on stdout.
    Dictate {
        #[arg(long, default_value_t = 5)]
        seconds: u64,
    },
    /// Measure the chat agent on the synthetic question set (needs `--data` on a scratch folder).
    Eval {
        /// The chat model as `provider::model` (its key from `<PROVIDER>_API_KEY`); with `--server`, the server's model id.
        #[arg(long)]
        model: String,
        /// The provider's base URL, for an OpenAI-compatible server.
        #[arg(long, conflicts_with = "server")]
        base_url: Option<String>,
        /// A model server's address (e.g. `localhost:9931`), added as Settings › Add Server does: the server reports
        /// its models' tools and context window, as in the app.
        #[arg(long)]
        server: Option<String>,
        /// How many times each question is asked.
        #[arg(long, default_value_t = 1)]
        runs: usize,
        /// Keep the provider's web search on (off by default: the questions are about meetings only).
        #[arg(long)]
        web_search: bool,
        /// Ask only these questions (ids, comma-separated): a cheap check while changing the agent.
        #[arg(long, value_delimiter = ',')]
        only: Vec<String>,
        /// The folder with meetings.toml and questions.toml.
        #[arg(long, default_value = concat!(env!("CARGO_MANIFEST_DIR"), "/evals/agent"))]
        suite: PathBuf,
    },
    /// Measure document search on the labelled retrieval set, with no model calls (needs `--data` on a scratch folder).
    Retrieval {
        /// The folder with documents/ and queries.toml.
        #[arg(long, default_value = concat!(env!("CARGO_MANIFEST_DIR"), "/evals/retrieval"))]
        suite: PathBuf,
        /// A reranking llama-server (e.g. `http://127.0.0.1:9944`): search's top passages are reordered by it.
        #[arg(long)]
        rerank: Option<String>,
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
    backend
        .update_default_models(DefaultModelsChange::SetChatModel(model.to_string()))
        .await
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
            attachments: Vec::new(),
        })
        .await?;
    let mut out = std::io::stdout();
    while let Some(event) = stream.next_event().await {
        match event {
            ChatEvent::TextDelta { text } => {
                print!("{text}");
                let _ = out.flush();
            }
            ChatEvent::ReasoningDelta { .. }
            | ChatEvent::ModelLoad { .. }
            | ChatEvent::ToolCallPreparing { .. }
            | ChatEvent::ToolCallPrepared { .. }
            | ChatEvent::Proposed { .. }
            | ChatEvent::ApprovalNeeded { .. }
            | ChatEvent::ApprovalWithdrawn { .. } => {}
            ChatEvent::ToolCall { call } => match call.output {
                None => eprintln!("\n→ {} {}", call.name, call.input_json),
                Some(output) => {
                    let mark = if call.state == ToolState::Failed { "✗" } else { "←" };
                    eprintln!("{mark} {}: {} chars", call.name, output.content.chars().count());
                }
            },
            ChatEvent::SourcesFound { sources } => {
                eprintln!("sources: {}", sources.len());
            }
            ChatEvent::Finished { message } => {
                println!();
                eprintln!("[done: {:?}]", message.usage);
            }
            ChatEvent::Suggestions { suggestions, .. } => eprintln!("follow-ups: {}", suggestions.join(" | ")),
            ChatEvent::Stopped { .. } => eprintln!("\n[stopped]"),
            ChatEvent::Failed { error, .. } => return Err(error),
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

/// Dictates for `seconds`, then stops for the box; prints each dictation event until it ends, then its text.
async fn run_dictate(backend: &Backend, seconds: u64) -> Result<(), ApiError> {
    let mut events = backend.subscribe_events();
    let id = match backend.start_dictation().await? {
        DictationStart::Started { id } => id,
        DictationStart::MissingPermission { kind, state } => {
            return Err(ApiError::new("unavailable", format!("{kind:?} permission: {state:?}")));
        }
    };
    let stop = tokio::time::sleep(std::time::Duration::from_secs(seconds));
    tokio::pin!(stop);
    loop {
        tokio::select! {
            () = &mut stop, if !stop.is_elapsed() => backend.stop_dictation(id.clone(), DictationIntent::Box),
            event = events.next_event() => match event {
                Some(ApiEvent::Core { event: Event::DictationEnded { ending, failure, text, .. } }) => {
                    eprintln!("ended: {ending:?} {failure:?}");
                    if matches!(ending, DictationEnding::Failed) {
                        return Err(ApiError::new("internal", "the dictation failed"));
                    }
                    println!("{text}");
                    return Ok(());
                }
                Some(ApiEvent::Core {
                    event:
                        event @ (Event::DictationStateChanged { .. }
                        | Event::DictationTextChanged { .. }
                        | Event::DictationLiveLost { .. }),
                }) => eprintln!("{event:?}"),
                Some(_) => {}
                None => return Err(ApiError::new("internal", "the event stream closed")),
            },
        }
    }
}

/// What `eval` was asked to run.
struct EvalRun {
    model: String,
    base_url: Option<String>,
    server: Option<String>,
    runs: usize,
    web_search: bool,
    only: Vec<String>,
}

/// Adds the server at `address` as the app's Add Server and Test Connection do, and makes its model `model_id` the chat
/// model; returns the chat model's key (`local:<host:port>::<model>`).
async fn choose_server_model(backend: &Backend, address: &str, model_id: &str) -> Result<String, ApiError> {
    let provider = match backend.add_local_server(address.to_string(), true).await? {
        AddServerOutcome::Saved { provider } => provider,
        AddServerOutcome::NoAnswer { base_url } => {
            return Err(ApiError::new(
                "unavailable",
                format!("no model server answered at {base_url}"),
            ));
        }
        AddServerOutcome::Invalid | AddServerOutcome::NeedsHttps => {
            return Err(ApiError::new(
                "invalid_input",
                format!("not a server address: {address}"),
            ));
        }
    };
    // Test Connection, as in the app: it records what each model reports, tools among them. llama-server reports a
    // model's tools only once it is loaded, so a model not loaded yet runs without tools until a later eval.
    backend.test_provider(provider.clone()).await?;
    let model = format!("{provider}::{model_id}");
    backend
        .update_default_models(DefaultModelsChange::SetChatModel(model.clone()))
        .await?;
    Ok(model)
}

/// Chooses the model, runs the set, and writes its JSON beside the data.
async fn run_eval(backend: &Backend, data: PathBuf, run: EvalRun, suite: &std::path::Path) -> Result<(), ApiError> {
    let EvalRun {
        model,
        base_url,
        server,
        runs,
        web_search,
        only,
    } = run;
    let model = match server {
        Some(address) => choose_server_model(backend, &address, &model).await?,
        None => {
            choose_chat_model(backend, &model, base_url).await?;
            model
        }
    };
    let model = model.as_str();
    backend
        .update_default_models(DefaultModelsChange::SetChatTool {
            tool: ChatTool::WebSearch,
            on: web_search,
        })
        .await?;
    let report = eval::run_eval(backend, &data, suite, model, runs.max(1), &only).await?;
    let path = eval::make_report_path(&data, model);
    std::fs::write(&path, report.to_string()).map_err(|e| ApiError::new("io", e.to_string()))?;
    println!("report: {}", path.display());
    Ok(())
}

/// Runs the retrieval set and writes its JSON beside the data.
async fn run_retrieval(
    backend: &Backend,
    data: PathBuf,
    suite: &std::path::Path,
    rerank: Option<&str>,
) -> Result<(), ApiError> {
    let report = retrieval::run_retrieval(backend, &data, suite, rerank).await?;
    let stamp = jiff::Timestamp::now().as_second();
    let path = data.join(format!("retrieval-{stamp}.json"));
    std::fs::write(&path, serde_json::to_string_pretty(&report).unwrap_or_default())
        .map_err(|e| ApiError::new("io", e.to_string()))?;
    for form in ["questions", "keywords"] {
        println!("{form}: {}", report[form]["overall"]);
    }
    println!("report: {}", path.display());
    Ok(())
}

async fn run_command(cli: Cli) -> Result<(), ApiError> {
    if matches!(cli.command, Command::Eval { .. } | Command::Retrieval { .. }) && cli.data.is_none() {
        return Err(ApiError::new(
            "invalid_input",
            "evals write to their data folder: give it a scratch --data folder",
        ));
    }
    let data = cli.data.clone();
    let config = build_config(cli.data)?;
    roci_api::start_logging(&config.paths.logs, "cli.log")?;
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
        Command::Dictate { seconds } => run_dictate(&backend, seconds).await,
        Command::Eval {
            model,
            base_url,
            server,
            runs,
            web_search,
            only,
            suite,
        } => {
            let run = EvalRun {
                model,
                base_url,
                server,
                runs,
                web_search,
                only,
            };
            run_eval(&backend, data.unwrap_or_default(), run, &suite).await
        }
        Command::Retrieval { suite, rerank } => {
            run_retrieval(&backend, data.unwrap_or_default(), &suite, rerank.as_deref()).await
        }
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
