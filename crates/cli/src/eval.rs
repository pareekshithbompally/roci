//! `eval`: asks a fixed question set over synthetic meetings and measures how the agent works (docs/plans/agent-flow.md,
//! phase 0): tool calls per turn, calls past what the turn needs, repeats, calls in follow-up turns, time, tokens, and
//! whether the answer states the facts it must. A developer tool on a real model, never a test.
//!
//! It runs only on a scratch data folder (`--data`): it imports the meetings there once, and every question is saved
//! there as a chat.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use roci_api::types::{ItemFilter, ItemKind, MemoryInput, NewAsset};
use roci_api::{ApiError, Backend, ChatEvent, ChatInput, ImportInput};
use serde::Deserialize;
use serde_json::{Value, json};

/// How long the imported meetings may take to become searchable.
const INDEX_TIMEOUT: Duration = Duration::from_secs(600);
const EMBEDDER_ID: &str = roci_api::types::DEFAULT_MODEL;

#[derive(Deserialize)]
struct MeetingFile {
    meeting: Vec<Meeting>,
}

#[derive(Deserialize)]
struct Meeting {
    title: String,
    date: String,
    transcript: String,
}

#[derive(Deserialize)]
struct QuestionFile {
    question: Vec<Question>,
}

#[derive(Deserialize)]
struct Question {
    id: String,
    kind: String,
    turns: Vec<Turn>,
}

#[derive(Deserialize)]
struct Turn {
    ask: String,
    #[serde(default)]
    must: Vec<String>,
    /// Tools the turn must call; each counts as a fact found when it was called.
    #[serde(default)]
    must_call: Vec<String>,
    max_calls: usize,
}

#[derive(Deserialize, Default)]
struct MemoryFile {
    #[serde(default)]
    memory: Vec<SeedMemory>,
}

#[derive(Deserialize)]
struct SeedMemory {
    text: String,
}

#[derive(Deserialize, Default)]
struct ChatFile {
    #[serde(default)]
    chat: Vec<SeedChat>,
}

#[derive(Deserialize)]
struct SeedChat {
    ask: String,
}

/// One turn as it ran.
struct TurnRun {
    calls: Vec<(String, String)>,
    failed_calls: usize,
    answer: String,
    error: Option<String>,
    seconds: f64,
    tokens: u64,
    found: usize,
    must: usize,
}

fn invalid(message: impl Into<String>) -> ApiError {
    ApiError::new("invalid_input", message.into())
}

fn read_toml<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, ApiError> {
    let text = std::fs::read_to_string(path).map_err(|e| invalid(format!("{}: {e}", path.display())))?;
    toml::from_str(&text).map_err(|e| invalid(format!("{}: {e}", path.display())))
}

/// The meeting's date as Unix ms, at 10:00 UTC.
fn parse_date_ms(date: &str) -> Result<i64, ApiError> {
    let day: jiff::civil::Date = date.parse().map_err(|e| invalid(format!("date {date}: {e}")))?;
    let zoned = day
        .at(10, 0, 0, 0)
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .map_err(|e| invalid(format!("date {date}: {e}")))?;
    Ok(zoned.timestamp().as_millisecond())
}

/// Search needs the embedding model in the scratch folder: say how to link the app's copy when it's missing.
pub(crate) fn check_embedder(data: &Path) -> Result<(), ApiError> {
    let linked = data.join("models").join(EMBEDDER_ID);
    if linked.exists() {
        return Ok(());
    }
    Err(invalid(format!(
        "search needs the embedding model in the eval folder; link the app's copy:\n  mkdir -p '{}' && ln -s \"$HOME/Library/Application Support/ai.roci.roci/models/{EMBEDDER_ID}\" '{}'",
        data.join("models").display(),
        linked.display()
    )))
}

/// Imports the meetings not already in the folder (known by date: summarizing renames a meeting), then waits until
/// search finds each one by a line of its own words.
async fn import_meetings(backend: &Backend, meetings: &[Meeting]) -> Result<(), ApiError> {
    let filter = ItemFilter {
        kind: Some(ItemKind::Meeting),
        ..Default::default()
    };
    let existing: HashMap<i64, String> = backend
        .list_items(None, 500, filter)
        .await?
        .into_iter()
        .filter_map(|item| item.meeting)
        .map(|m| (m.created_at, m.id.0))
        .collect();
    let mut wanted = Vec::new();
    for meeting in meetings {
        let created_at = parse_date_ms(&meeting.date)?;
        let id = match existing.get(&created_at) {
            Some(id) => id.clone(),
            None => {
                let id = backend
                    .import_meeting(ImportInput {
                        title: meeting.title.clone(),
                        audio_path: None,
                        transcript: Some(meeting.transcript.clone()),
                        created_at: Some(created_at),
                    })
                    .await?;
                eprintln!("imported: {} ({})", meeting.title, meeting.date);
                id
            }
        };
        let probe = meeting
            .transcript
            .lines()
            .find(|l| l.len() > 40)
            .unwrap_or(&meeting.title);
        wanted.push((id, probe.to_string(), meeting.date.as_str()));
    }
    let started = Instant::now();
    loop {
        let mut missing = Vec::new();
        for (id, probe, date) in &wanted {
            let hits = backend.search_meetings(probe.clone(), 10, None).await?;
            if !hits.iter().any(|h| &h.meeting_id == id) {
                missing.push(*date);
            }
        }
        if missing.is_empty() {
            eprintln!("all {} meetings searchable", wanted.len());
            return Ok(());
        }
        if started.elapsed() > INDEX_TIMEOUT {
            return Err(ApiError::new(
                "timeout",
                format!("not searchable yet: {}", missing.join(", ")),
            ));
        }
        eprintln!("waiting for search: {}", missing.join(", "));
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

/// A seed file of the suite, or none when the suite has no such file.
fn read_seed<T: for<'de> Deserialize<'de> + Default>(suite: &Path, name: &str) -> Result<T, ApiError> {
    let path = suite.join(name);
    if path.exists() {
        read_toml(&path)
    } else {
        Ok(T::default())
    }
}

/// Saves the suite's memories not already saved (by their text).
async fn seed_memories(backend: &Backend, suite: &Path) -> Result<(), ApiError> {
    let seeds: MemoryFile = read_seed(suite, "memories.toml")?;
    let saved: HashSet<String> = backend
        .get_memory_graph()
        .await?
        .memories
        .into_iter()
        .map(|m| m.text)
        .collect();
    for memory in seeds.memory.iter().filter(|m| !saved.contains(&m.text)) {
        backend
            .save_memory(MemoryInput {
                id: None,
                text: memory.text.clone(),
                // Saved as the user would in Settings › Memory.
                source: "you".into(),
                about: None,
                pinned: false,
            })
            .await?;
        eprintln!("remembered: {}", memory.text);
    }
    Ok(())
}

/// Keeps the suite's documents (`documents/*.md`) in Knowledge, once each, and waits until search finds each one.
pub(crate) async fn seed_documents(backend: &Backend, data: &Path, suite: &Path) -> Result<(), ApiError> {
    let Ok(entries) = std::fs::read_dir(suite.join("documents")) else {
        return Ok(());
    };
    let mut wanted = Vec::new();
    for entry in entries.flatten() {
        let source = entry.path();
        let Some(name) = source.file_name().and_then(|n| n.to_str()).map(str::to_owned) else {
            continue;
        };
        let path = format!("assets/eval-{name}");
        if !backend.has_asset(path.clone()).await? {
            let target = data.join(&path);
            if let Some(folder) = target.parent() {
                std::fs::create_dir_all(folder).map_err(|e| ApiError::new("io", e.to_string()))?;
            }
            std::fs::copy(&source, &target).map_err(|e| ApiError::new("io", e.to_string()))?;
            backend
                .create_asset(NewAsset {
                    kind: "file".into(),
                    path: path.clone(),
                    preview_path: None,
                    duration_seconds: None,
                    meta: Some(json!({ "name": name, "mediaType": "text/markdown" }).to_string()),
                    kept: true,
                })
                .await?;
            eprintln!("kept in Knowledge: {name}");
        }
        let text = std::fs::read_to_string(&source).map_err(|e| ApiError::new("io", e.to_string()))?;
        let probe = text.lines().find(|l| l.len() > 40).unwrap_or(&name).to_owned();
        wanted.push((path, probe));
    }
    let started = Instant::now();
    loop {
        let mut missing = Vec::new();
        for (path, probe) in &wanted {
            let hits = backend.search_documents(probe.clone(), 5, None).await?;
            if !hits.iter().any(|h| &h.path == path) {
                missing.push(path.as_str());
            }
        }
        if missing.is_empty() {
            return Ok(());
        }
        if started.elapsed() > INDEX_TIMEOUT {
            return Err(ApiError::new(
                "timeout",
                format!("not searchable yet: {}", missing.join(", ")),
            ));
        }
        eprintln!("waiting for search: {}", missing.join(", "));
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

/// Whether search finds a chat holding `ask`.
async fn is_chat_found(backend: &Backend, ask: &str) -> Result<bool, ApiError> {
    let hits = backend.search_chats(ask.to_owned(), 5).await?;
    Ok(hits.iter().any(|h| h.chunk_text.contains(ask)))
}

/// Asks each of the suite's earlier chats once, as its own chat, unless search already finds it; then waits until it does.
async fn seed_chats(backend: &Backend, suite: &Path) -> Result<(), ApiError> {
    let seeds: ChatFile = read_seed(suite, "chats.toml")?;
    for chat in &seeds.chat {
        if is_chat_found(backend, &chat.ask).await? {
            continue;
        }
        let turn = Turn {
            ask: chat.ask.clone(),
            must: Vec::new(),
            must_call: Vec::new(),
            max_calls: 0,
        };
        ask_turn(backend, None, &turn).await?;
        eprintln!("asked earlier chat: {}", chat.ask);
        let started = Instant::now();
        while !is_chat_found(backend, &chat.ask).await? {
            if started.elapsed() > INDEX_TIMEOUT {
                return Err(ApiError::new("timeout", "the earlier chat isn't searchable yet"));
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    }
    Ok(())
}

/// Whether the answer states the fact: any of its `|` spellings, case ignored.
fn states_fact(answer: &str, fact: &str) -> bool {
    let answer = answer.to_lowercase();
    fact.split('|').any(|f| answer.contains(&f.trim().to_lowercase()))
}

/// Asks one turn (in `session`, or a new chat) and reads the stream to its end, follow-ups included, so the next turn
/// finds the chat saved.
async fn ask_turn(backend: &Backend, session: Option<String>, turn: &Turn) -> Result<(String, TurnRun), ApiError> {
    let started = Instant::now();
    let mut stream = backend
        .stream_chat(ChatInput {
            session_id: session,
            text: turn.ask.clone(),
            meeting_id: None,
            mentioned_meeting_ids: Vec::new(),
            reasoning_effort: Default::default(),
            model_file: None,
            attachments: Vec::new(),
        })
        .await?;
    let session = stream.session_id();
    let mut run = TurnRun {
        calls: Vec::new(),
        failed_calls: 0,
        answer: String::new(),
        error: None,
        seconds: 0.0,
        tokens: 0,
        found: 0,
        must: turn.must.len() + turn.must_call.len(),
    };
    while let Some(event) = stream.next_event().await {
        match event {
            ChatEvent::ToolCall { call } => match &call.output {
                None => run.calls.push((call.name.clone(), call.input_json.clone())),
                Some(_) if call.state == roci_api::ToolState::Failed => run.failed_calls += 1,
                Some(_) => {}
            },
            ChatEvent::Finished { message } => {
                run.seconds = started.elapsed().as_secs_f64();
                run.answer = message.text;
                run.tokens = message.usage.and_then(|u| u.total_tokens).unwrap_or(0);
            }
            ChatEvent::Failed { error, .. } => {
                run.seconds = started.elapsed().as_secs_f64();
                run.error = Some(format!("[{}] {}", error.code, error.message));
            }
            _ => {}
        }
    }
    run.found = turn.must.iter().filter(|f| states_fact(&run.answer, f)).count()
        + turn
            .must_call
            .iter()
            .filter(|tool| run.calls.iter().any(|(name, _)| name == *tool))
            .count();
    Ok((session, run))
}

/// Same tool with the same input more than once in the chat so far.
fn count_repeats(calls: &[(String, String)]) -> usize {
    let mut seen = HashSet::new();
    calls
        .iter()
        .filter(|(name, input)| {
            let input: Value = serde_json::from_str(input).unwrap_or(Value::Null);
            !seen.insert(format!("{name}:{input}"))
        })
        .count()
}

/// Runs the set on the chosen chat model and prints one row per question, then the totals; returns the rows as JSON.
pub async fn run_eval(
    backend: &Backend,
    data: &Path,
    suite: &Path,
    model: &str,
    runs: usize,
    only: &[String],
) -> Result<Value, ApiError> {
    check_embedder(data)?;
    let meetings: MeetingFile = read_toml(&suite.join("meetings.toml"))?;
    let questions: QuestionFile = read_toml(&suite.join("questions.toml"))?;
    let mut questions = questions;
    if !only.is_empty() {
        questions.question.retain(|q| only.contains(&q.id));
        if questions.question.is_empty() {
            return Err(invalid(format!("no question has the id(s): {}", only.join(", "))));
        }
    }
    import_meetings(backend, &meetings.meeting).await?;
    seed_memories(backend, suite).await?;
    seed_documents(backend, data, suite).await?;
    seed_chats(backend, suite).await?;

    println!("model {model}, {runs} run(s)");
    println!(
        "{:<20} {:<6} {:>3} {:>5} {:>6} {:>4} {:>7} {:>6} {:>7}",
        "question", "kind", "run", "calls", "excess", "rep", "follow", "facts", "secs"
    );
    let mut rows = Vec::new();
    let mut totals = Vec::new();
    for run_index in 1..=runs {
        let mut total = RunTotals::default();
        for question in &questions.question {
            let mut session = None;
            let mut chat_calls: Vec<(String, String)> = Vec::new();
            let mut turns = Vec::new();
            for turn in &question.turns {
                let (id, run) = ask_turn(backend, session.take(), turn).await?;
                session = Some(id);
                chat_calls.extend(run.calls.iter().cloned());
                turns.push(run);
            }
            let calls: usize = turns.iter().map(|t| t.calls.len()).sum();
            let excess: usize = question
                .turns
                .iter()
                .zip(&turns)
                .map(|(want, ran)| ran.calls.len().saturating_sub(want.max_calls))
                .sum();
            let follow: usize = turns.iter().skip(1).map(|t| t.calls.len()).sum();
            let reads = chat_calls.iter().filter(|(name, _)| name == "read").count();
            let repeats = count_repeats(&chat_calls);
            let found: usize = turns.iter().map(|t| t.found).sum();
            let must: usize = turns.iter().map(|t| t.must).sum();
            let secs: f64 = turns.iter().map(|t| t.seconds).sum();
            let failed = turns.iter().any(|t| t.error.is_some());
            println!(
                "{:<20} {:<6} {:>3} {:>5} {:>6} {:>4} {:>7} {:>6} {:>7.1}{}",
                question.id,
                question.kind,
                run_index,
                calls,
                excess,
                repeats,
                if question.turns.len() > 1 {
                    follow.to_string()
                } else {
                    "-".into()
                },
                format!("{found}/{must}"),
                secs,
                if failed { "  FAILED" } else { "" }
            );
            total.calls += calls;
            total.excess += excess;
            total.follow += follow;
            total.reads += reads;
            total.repeats += repeats;
            total.found += found;
            total.must += must;
            total.failed += usize::from(failed);
            rows.push(json!({
                "question": question.id,
                "kind": question.kind,
                "run": run_index,
                "turns": turns.iter().map(|t| json!({
                    "calls": t.calls.iter().map(|(n, i)| json!({"tool": n, "input": i})).collect::<Vec<_>>(),
                    "failed_calls": t.failed_calls,
                    "answer": t.answer,
                    "error": t.error,
                    "seconds": t.seconds,
                    "tokens": t.tokens,
                    "facts_found": t.found,
                    "facts_must": t.must,
                })).collect::<Vec<_>>(),
            }));
        }
        println!("run {run_index}: {}", total.describe());
        totals.push(total);
    }
    let median = RunTotals::median(&totals);
    println!("median of {runs}: {}", median.describe());
    Ok(json!({ "model": model, "runs": runs, "median": median.to_json(), "rows": rows }))
}

/// One run's sums over the set.
#[derive(Default, Clone, Copy)]
struct RunTotals {
    calls: usize,
    excess: usize,
    follow: usize,
    reads: usize,
    repeats: usize,
    found: usize,
    must: usize,
    failed: usize,
}

impl RunTotals {
    fn describe(&self) -> String {
        format!(
            "calls {}, follow-up calls {}, reads {}, excess {}, repeats {}, facts {}/{}, failed {}",
            self.calls, self.follow, self.reads, self.excess, self.repeats, self.found, self.must, self.failed
        )
    }

    /// Each figure's median across runs, taken on its own; facts take the lowest run.
    fn median(runs: &[RunTotals]) -> RunTotals {
        let pick = |get: fn(&RunTotals) -> usize| {
            let mut values: Vec<usize> = runs.iter().map(get).collect();
            values.sort_unstable();
            values.get(values.len() / 2).copied().unwrap_or(0)
        };
        RunTotals {
            calls: pick(|r| r.calls),
            excess: pick(|r| r.excess),
            follow: pick(|r| r.follow),
            reads: pick(|r| r.reads),
            repeats: pick(|r| r.repeats),
            found: runs.iter().map(|r| r.found).min().unwrap_or(0),
            must: runs.first().map_or(0, |r| r.must),
            failed: pick(|r| r.failed),
        }
    }

    fn to_json(self) -> Value {
        json!({
            "calls": self.calls, "follow_up_calls": self.follow, "reads": self.reads, "excess": self.excess,
            "repeats": self.repeats, "facts_found": self.found, "facts_must": self.must, "failed": self.failed,
        })
    }
}

/// Where the run's JSON goes: the data folder, named by model and time.
pub fn make_report_path(data: &Path, model: &str) -> PathBuf {
    let stamp = jiff::Timestamp::now().as_second();
    data.join(format!("eval-{}-{stamp}.json", model.replace([':', '/'], "_")))
}
