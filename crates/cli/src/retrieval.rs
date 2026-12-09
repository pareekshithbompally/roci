//! `retrieval`: how well document search finds the passage that answers a question (docs/plans/retrieval-quality.md),
//! with no model calls. It keeps the suite's documents in a scratch data folder, waits until each is indexed, asks every
//! query through the `find` tool's own `search_documents`, and scores the ranked passages against labelled answer spans.
//! A developer tool, never a test.

use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

use roci_api::types::{ItemKind, MatchReport, SourceState, assess_match};
use roci_api::{ApiError, Backend};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::eval::{check_embedder, seed_documents};

/// Passages asked for per query: the deepest cut the metrics read.
const DEPTH: u32 = 10;
/// The cuts Recall is reported at.
const CUTS: [usize; 4] = [1, 3, 5, 10];
/// The token budgets Recall is reported at: what the agent may read, however the passages are cut.
const BUDGETS: [usize; 3] = [500, 1000, 2000];
/// What the `find` tool returns by default: the cut whose tokens the agent would read.
const FIND_DEFAULT: usize = 5;
/// A rough token count from characters, the same for every variant.
const CHARS_PER_TOKEN: usize = 4;
/// Passages search gives the reranker to order, when there is one.
const RERANK_POOL: u32 = 30;
/// Reranker scores at which a search could say "nothing fits": each is reported with what it keeps out and what it loses.
const ABSTAIN_AT: [f64; 5] = [0.01, 0.05, 0.1, 0.2, 0.5];
/// How long the documents may take to be indexed, vectors and all.
const INDEX_TIMEOUT: Duration = Duration::from_secs(900);

#[derive(Deserialize)]
struct QueryFile {
    query: Vec<Query>,
}

#[derive(Deserialize)]
struct Query {
    id: String,
    kind: String,
    ask: String,
    /// The question as the agent would search for it: a few words.
    keywords: String,
    #[serde(default)]
    answer: Vec<Answer>,
}

/// A labelled answer: verbatim text of one document, so every way of cutting passages is judged alike.
#[derive(Deserialize)]
struct Answer {
    doc: String,
    span: String,
}

/// One query's ranked passages, scored.
struct Scored {
    kind: String,
    /// Each answer's rank (1-based) among the passages, `None` when it isn't in them.
    ranks: Vec<Option<usize>>,
    /// The rank at which each passage first holds an answer not held by one above it.
    gains: Vec<bool>,
    tokens: Vec<usize>,
    found_any: bool,
    millis: f64,
    /// The reranker's score for the best passage, when one ordered them.
    top_score: Option<f64>,
    /// How well the passages match, as the agent is told.
    report: MatchReport,
}

/// Text compared as words: lower case, whitespace and Markdown table bars collapsed.
fn normalize(text: &str) -> String {
    text.to_lowercase()
        .replace('|', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Refuses a suite whose answers aren't verbatim in their documents (a mislabel would score as a miss).
fn check_labels(suite: &Path, queries: &[Query]) -> Result<(), ApiError> {
    let mut texts: HashMap<String, String> = HashMap::new();
    for query in queries {
        for answer in &query.answer {
            if !texts.contains_key(&answer.doc) {
                let path = suite.join("documents").join(&answer.doc);
                let text =
                    std::fs::read_to_string(&path).map_err(|e| ApiError::new("io", format!("{}: {e}", answer.doc)))?;
                texts.insert(answer.doc.clone(), normalize(&text));
            }
            if !texts[&answer.doc].contains(&normalize(&answer.span)) {
                return Err(ApiError::new(
                    "invalid_input",
                    format!("{}: its answer isn't in {}: {}", query.id, answer.doc, answer.span),
                ));
            }
        }
    }
    Ok(())
}

/// Waits until every kept document is indexed with its vectors (or failed, which fails the run).
async fn wait_until_indexed(backend: &Backend, count: usize) -> Result<(), ApiError> {
    let started = Instant::now();
    loop {
        let states = backend.list_index_states(ItemKind::File).await?;
        if let Some(failed) = states.iter().find(|s| s.state == SourceState::Failed) {
            return Err(ApiError::new(
                "failed",
                format!("a document wasn't indexed: {:?}", failed.error),
            ));
        }
        let ready = states.iter().filter(|s| s.state == SourceState::Ready).count();
        if ready >= count {
            return Ok(());
        }
        if started.elapsed() > INDEX_TIMEOUT {
            return Err(ApiError::new(
                "timeout",
                format!("{ready} of {count} documents indexed"),
            ));
        }
        eprintln!("indexed {ready} of {count}");
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

/// A reranker's order for `passages` against `text` (llama-server's `/v1/rerank`): each passage's index, best first,
/// with its score.
async fn rerank(server: &str, text: &str, passages: &[String]) -> Result<Vec<(usize, f64)>, ApiError> {
    #[derive(Deserialize)]
    struct Ranked {
        index: usize,
        relevance_score: f64,
    }
    #[derive(Deserialize)]
    struct Reply {
        results: Vec<Ranked>,
    }
    let failed = |e: reqwest::Error| ApiError::new("unavailable", format!("reranker at {server}: {e}"));
    let reply: Reply = reqwest::Client::new()
        .post(format!("{server}/v1/rerank"))
        .json(&json!({ "query": text, "documents": passages }))
        .send()
        .await
        .map_err(failed)?
        .json()
        .await
        .map_err(failed)?;
    let mut order: Vec<(usize, f64)> = reply
        .results
        .into_iter()
        .map(|r| (r.index, r.relevance_score))
        .collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1));
    Ok(order)
}

/// Searches `text` (a query's question or its keywords), reordered by the reranker at `reranker` when given, and scores
/// the passages against the query's answers.
async fn score(backend: &Backend, query: &Query, text: &str, reranker: Option<&str>) -> Result<Scored, ApiError> {
    let started = Instant::now();
    let pool = if reranker.is_some() { RERANK_POOL } else { DEPTH };
    let mut hits = backend.search_documents(text.to_owned(), pool, None).await?;
    let mut top_score = None;
    if let Some(server) = reranker.filter(|_| !hits.is_empty()) {
        let texts: Vec<String> = hits.iter().map(|h| h.chunk_text.clone()).collect();
        let order = rerank(server, text, &texts).await?;
        top_score = order.first().map(|(_, score)| *score);
        let mut slots: Vec<_> = hits.into_iter().map(Some).collect();
        hits = order
            .iter()
            .filter_map(|(index, _)| slots.get_mut(*index)?.take())
            .collect();
    }
    hits.truncate(DEPTH as usize);
    let report = assess_match(text, &hits);
    let millis = started.elapsed().as_secs_f64() * 1000.0;
    let passages: Vec<String> = hits.iter().map(|h| normalize(&h.chunk_text)).collect();
    let spans: Vec<(String, String)> = query
        .answer
        .iter()
        .map(|a| (format!("assets/eval-{}", a.doc), normalize(&a.span)))
        .collect();
    let ranks = spans
        .iter()
        .map(|(path, span)| {
            hits.iter()
                .zip(&passages)
                .position(|(hit, text)| &hit.path == path && text.contains(span.as_str()))
                .map(|i| i + 1)
        })
        .collect::<Vec<_>>();
    let gains = (1..=hits.len()).map(|rank| ranks.contains(&Some(rank))).collect();
    Ok(Scored {
        kind: query.kind.clone(),
        ranks,
        gains,
        tokens: hits
            .iter()
            .map(|h| h.chunk_text.chars().count().div_ceil(CHARS_PER_TOKEN))
            .collect(),
        found_any: !hits.is_empty(),
        millis,
        top_score,
        report,
    })
}

/// The metrics over a set of scored queries that have answers.
fn summarize(scored: &[&Scored]) -> Value {
    let answered: Vec<&&Scored> = scored.iter().filter(|s| !s.ranks.is_empty()).collect();
    let n = answered.len().max(1) as f64;
    let recall = |k: usize| {
        answered
            .iter()
            .map(|s| s.ranks.iter().filter(|r| r.is_some_and(|r| r <= k)).count() as f64 / s.ranks.len() as f64)
            .sum::<f64>()
            / n
    };
    // Within a budget: the passages, best first, that fit in `budget` tokens (always the first).
    let recall_within = |budget: usize| {
        answered
            .iter()
            .map(|s| {
                let mut spent = 0;
                let fit = s
                    .tokens
                    .iter()
                    .take_while(|t| {
                        spent += **t;
                        spent <= budget || spent == **t
                    })
                    .count();
                s.ranks.iter().filter(|r| r.is_some_and(|r| r <= fit)).count() as f64 / s.ranks.len() as f64
            })
            .sum::<f64>()
            / n
    };
    let mrr = answered
        .iter()
        .map(|s| s.ranks.iter().flatten().min().map_or(0.0, |r| 1.0 / *r as f64))
        .sum::<f64>()
        / n;
    let ndcg = answered
        .iter()
        .map(|s| {
            let dcg: f64 = s
                .gains
                .iter()
                .enumerate()
                .filter(|(_, g)| **g)
                .map(|(i, _)| 1.0 / (i as f64 + 2.0).log2())
                .sum();
            let ideal: f64 = (0..s.ranks.len()).map(|i| 1.0 / (i as f64 + 2.0).log2()).sum();
            dcg / ideal
        })
        .sum::<f64>()
        / n;
    let tokens_at_find = answered
        .iter()
        .map(|s| s.tokens.iter().take(FIND_DEFAULT).sum::<usize>())
        .sum::<usize>() as f64
        / n;
    let to_first_hit: Vec<usize> = answered
        .iter()
        .filter_map(|s| s.ranks.iter().flatten().min().map(|r| s.tokens.iter().take(*r).sum()))
        .collect();
    let mut cuts = serde_json::Map::new();
    for k in CUTS {
        cuts.insert(format!("recall@{k}"), json!(round(recall(k))));
    }
    for budget in BUDGETS {
        cuts.insert(format!("recall@{budget}_tokens"), json!(round(recall_within(budget))));
    }
    json!({
        "queries": answered.len(),
        "recall": cuts,
        "mrr@10": round(mrr),
        "ndcg@10": round(ndcg),
        "tokens_at_find_default": tokens_at_find.round(),
        "tokens_to_first_hit": median(to_first_hit.iter().map(|t| *t as f64).collect()),
    })
}

fn round(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

fn median(mut values: Vec<f64>) -> f64 {
    percentile(&mut values, 0.5)
}

fn percentile(values: &mut [f64], at: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f64::total_cmp);
    values[((values.len() - 1) as f64 * at).round() as usize]
}

/// Seeds the suite, searches every query as its question and as its keywords, and returns a report for each form.
pub async fn run_retrieval(
    backend: &Backend,
    data: &Path,
    suite: &Path,
    reranker: Option<&str>,
) -> Result<Value, ApiError> {
    check_embedder(data)?;
    let text = std::fs::read_to_string(suite.join("queries.toml")).map_err(|e| ApiError::new("io", e.to_string()))?;
    let queries: QueryFile = toml::from_str(&text).map_err(|e| ApiError::new("invalid_input", e.to_string()))?;
    check_labels(suite, &queries.query)?;
    seed_documents(backend, data, suite).await?;
    let documents = std::fs::read_dir(suite.join("documents"))
        .map_err(|e| ApiError::new("io", e.to_string()))?
        .count();
    wait_until_indexed(backend, documents).await?;
    let mut report = serde_json::Map::new();
    report.insert("documents".into(), json!(documents));
    for (form, text_of) in [("questions", ask_of as fn(&Query) -> &str), ("keywords", keywords_of)] {
        let mut scored = Vec::with_capacity(queries.query.len());
        for query in &queries.query {
            scored.push(score(backend, query, text_of(query), reranker).await?);
        }
        report.insert(form.into(), report_form(&queries.query, &scored));
    }
    Ok(Value::Object(report))
}

fn ask_of(query: &Query) -> &str {
    &query.ask
}

fn keywords_of(query: &Query) -> &str {
    &query.keywords
}

/// One form's report: overall, by kind, absent queries that return passages anyway, latency, and the misses.
fn report_form(queries: &[Query], scored: &[Scored]) -> Value {
    let all: Vec<&Scored> = scored.iter().collect();
    let mut by_kind = serde_json::Map::new();
    let mut kinds: Vec<&str> = scored
        .iter()
        .map(|s| s.kind.as_str())
        .filter(|k| *k != "absent")
        .collect();
    kinds.sort_unstable();
    kinds.dedup();
    for kind in kinds {
        let of_kind: Vec<&Scored> = scored.iter().filter(|s| s.kind == kind).collect();
        by_kind.insert(kind.to_owned(), summarize(&of_kind));
    }
    let absent: Vec<&Scored> = scored.iter().filter(|s| s.kind == "absent").collect();
    let leaks = absent.iter().filter(|s| s.found_any).count();
    let mut millis: Vec<f64> = scored.iter().map(|s| s.millis).collect();
    let misses: Vec<Value> = queries
        .iter()
        .zip(scored)
        .filter(|(_, s)| s.ranks.iter().any(|r| r.is_none_or(|r| r > FIND_DEFAULT)))
        .map(|(q, s)| json!({ "id": q.id, "ranks": s.ranks }))
        .collect();
    // Saying "nothing fits" below a reranker score: the share of absent queries kept out, of answered ones lost.
    let abstain: Vec<Value> = ABSTAIN_AT
        .iter()
        .filter(|_| scored.iter().any(|s| s.top_score.is_some()))
        .map(|at| {
            let share_below = |of: &[&Scored]| {
                let below = of.iter().filter(|s| s.top_score.is_none_or(|top| top < *at)).count();
                round(below as f64 / of.len().max(1) as f64)
            };
            let answered: Vec<&Scored> = scored.iter().filter(|s| s.kind != "absent").collect();
            json!({ "below": at, "absent_kept_out": share_below(&absent), "answered_lost": share_below(&answered) })
        })
        .collect();
    // The match labels absent and answered queries get, and each query's signals, to set the labels' thresholds on.
    let labels = |answered: bool| {
        let mut counts = serde_json::Map::new();
        for s in scored.iter().filter(|s| (s.kind != "absent") == answered) {
            let key = serde_json::to_value(s.report.strength).unwrap_or_default();
            let count = counts.entry(key.as_str().unwrap_or_default()).or_insert(json!(0));
            *count = json!(count.as_u64().unwrap_or(0) + 1);
        }
        Value::Object(counts)
    };
    let signals: Vec<Value> = queries
        .iter()
        .zip(scored)
        .map(|(q, s)| {
            let found = s.ranks.iter().any(|r| r.is_some_and(|r| r <= FIND_DEFAULT));
            json!({ "id": q.id, "kind": q.kind, "found": found, "coverage": round(s.report.coverage),
                    "similarity": s.report.similarity.map(round), "strength": s.report.strength })
        })
        .collect();
    json!({
        "overall": summarize(&all),
        "by_kind": by_kind,
        "match": { "answered": labels(true), "absent": labels(false), "signals": signals },
        "abstain": abstain,
        "absent": { "queries": absent.len(), "returned_passages": leaks },
        "latency_ms": { "p50": round(percentile(&mut millis, 0.5)), "p95": round(percentile(&mut millis, 0.95)) },
        "missed_at_find_default": misses,
    })
}
