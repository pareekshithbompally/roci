//! AI token usage (docs/adr/0006): every AI call's tokens, audio and cost in `usage_log`, and the summaries Settings ›
//! Usage shows (totals, per model and use case, per tool, and trends per local day or month).

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::UsageId;
use super::facts::ModelsDev;
use super::pricing::{ModelPrice, TokenUsage, calculate_cost, find_model_price};
use super::registry::ModelProvider;
use crate::store::Store;
use crate::{Result, now_ms};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct UsageRecord {
    pub id: UsageId,
    /// When the call was made (Unix ms; the `timestamp` column).
    pub created_at: i64,
    pub category: String,
    pub session_id: Option<String>,
    pub provider: String,
    pub model: String,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: Option<i64>,
    pub cache_write_tokens: Option<i64>,
    pub reasoning_tokens: Option<i64>,
    /// USD; None when a cloud model's price is unknown (stored as NULL, never as free).
    pub estimated_cost: Option<f64>,
    /// Length of the audio a speech call heard or spoke, in seconds (0 for text calls).
    pub audio_seconds: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ProviderModelBreakdown {
    pub provider: String,
    pub model: String,
    pub calls: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub cache_write_tokens: i64,
    pub reasoning_tokens: i64,
    pub estimated_cost: f64,
    /// Calls with no known price (cloud models models.dev doesn't price): left out of `estimated_cost`, never counted as
    /// free.
    pub unpriced_calls: i64,
    /// Audio the model heard or spoke, in seconds (0 for text models).
    pub audio_seconds: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CategoryBreakdown {
    pub category: String,
    pub calls: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub estimated_cost: f64,
    /// Calls with no known price, left out of `estimated_cost`.
    pub unpriced_calls: i64,
}

/// One tool's calls in a window: how many, how many failed, how long they took on average, and the last one.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ToolBreakdown {
    pub tool: String,
    pub calls: i64,
    pub failed: i64,
    /// None when no call recorded its time.
    pub avg_ms: Option<f64>,
    /// When the last call was made (Unix ms).
    pub last_used_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct UsageSummary {
    pub total_cost: f64,
    pub total_input_tokens: i64,
    pub total_output_tokens: i64,
    pub total_cache_read_tokens: i64,
    pub total_calls: i64,
    /// Calls whose cost is unknown (NULL: a cloud model with no known price); left out of `total_cost`.
    pub unpriced_calls: i64,
    /// Earliest record in the window (Unix ms); none when the window is empty.
    pub first_at: Option<i64>,
    pub by_provider_model: Vec<ProviderModelBreakdown>,
    pub by_category: Vec<CategoryBreakdown>,
    /// The AI's tool calls in chats, most used first.
    pub by_tool: Vec<ToolBreakdown>,
    /// Totals per local day or month, oldest first; only buckets with records, empty unless `bucket` was asked for.
    pub trend: Vec<UsageBucket>,
    /// Each bucket split by model (`provider/model`), for a trend stacked by model; empty unless `bucket` was asked for.
    pub trend_by_model: Vec<UsageBucketPart>,
    /// Each bucket split by use case, for a trend stacked by use case; empty unless `bucket` was asked for.
    pub trend_by_use_case: Vec<UsageBucketPart>,
    /// What each model was used for: its totals per use case, costliest first.
    pub by_model_use_case: Vec<ModelUseCase>,
}

/// What one model (`provider/model`) or one use case added to a trend bucket.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct UsageBucketPart {
    pub key: String,
    pub part: String,
    pub calls: i64,
    pub tokens: i64,
    pub estimated_cost: f64,
}

/// One model's totals for one use case.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ModelUseCase {
    pub provider: String,
    pub model: String,
    pub category: String,
    pub calls: i64,
    pub tokens: i64,
    pub estimated_cost: f64,
}

/// Calendar bucket for a usage trend, in the machine's local time zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UsageBucketSize {
    Day,
    Month,
}

/// Which usage rows to sum: a time window `[since_at, until_at)` (Unix ms), and the trend's bucket.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct UsageQuery {
    pub since_at: Option<i64>,
    pub until_at: Option<i64>,
    pub bucket: Option<UsageBucketSize>,
}

/// One trend bucket: `key` is the local date (`YYYY-MM-DD`) or month (`YYYY-MM`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct UsageBucket {
    pub key: String,
    pub calls: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub estimated_cost: f64,
}

/// One AI call made for a session (a meeting, a dictation), newest first.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct SessionUsageRow {
    pub category: String,
    pub provider: String,
    pub model: String,
    pub input_tokens: i64,
    pub output_tokens: i64,
    /// None when the call's price is unknown (never shown as free).
    pub estimated_cost: Option<f64>,
    pub audio_seconds: f64,
    /// When the call was made (Unix ms; the `timestamp` column).
    pub created_at: i64,
}

/// A call saved without a price: what it used, for `pricing::calculate_cost` to price.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct UnpricedUsageRow {
    pub id: UsageId,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub cache_write_tokens: i64,
    pub audio_seconds: f64,
}

/// A call's cost, worked out by `pricing::calculate_cost`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct UsageCost {
    pub id: UsageId,
    pub cost: f64,
}

/// Records one AI call.
pub fn insert_usage(conn: &Connection, record: &UsageRecord) -> Result<()> {
    conn.execute(
        "INSERT INTO usage_log (id, timestamp, category, session_id, provider, model,
         input_tokens, output_tokens, cache_read_tokens, cache_write_tokens,
         reasoning_tokens, estimated_cost, audio_seconds)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        rusqlite::params![
            record.id,
            record.created_at,
            record.category,
            record.session_id,
            record.provider,
            record.model,
            record.input_tokens,
            record.output_tokens,
            record.cache_read_tokens.unwrap_or(0),
            record.cache_write_tokens.unwrap_or(0),
            record.reasoning_tokens.unwrap_or(0),
            record.estimated_cost,
            record.audio_seconds.unwrap_or(0.0),
        ],
    )?;
    Ok(())
}

/// The AI calls made for `session_id`, newest first.
pub fn get_session_usage(conn: &Connection, session_id: &str) -> Result<Vec<SessionUsageRow>> {
    let mut stmt = conn.prepare(
        "SELECT category, provider, model, input_tokens, output_tokens, estimated_cost, timestamp, audio_seconds
         FROM usage_log WHERE session_id = ?1 ORDER BY timestamp DESC",
    )?;
    let rows = stmt
        .query_map([session_id], |row| {
            Ok(SessionUsageRow {
                category: row.get(0)?,
                provider: row.get(1)?,
                model: row.get(2)?,
                input_tokens: row.get(3)?,
                output_tokens: row.get(4)?,
                estimated_cost: row.get(5)?,
                created_at: row.get(6)?,
                audio_seconds: row.get(7)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// The calls of one model saved without a price.
pub fn get_unpriced_usage(conn: &Connection, provider: &str, model: &str) -> Result<Vec<UnpricedUsageRow>> {
    let mut stmt = conn.prepare(
        "SELECT id, input_tokens, output_tokens, COALESCE(cache_read_tokens, 0), COALESCE(cache_write_tokens, 0), audio_seconds
         FROM usage_log WHERE provider = ?1 AND model = ?2 AND estimated_cost IS NULL",
    )?;
    let rows = stmt
        .query_map([provider, model], |row| {
            Ok(UnpricedUsageRow {
                id: row.get(0)?,
                input_tokens: row.get(1)?,
                output_tokens: row.get(2)?,
                cache_read_tokens: row.get(3)?,
                cache_write_tokens: row.get(4)?,
                audio_seconds: row.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Saves the costs in one transaction, each only on a call still without a price; returns how many.
pub fn set_usage_costs(conn: &Connection, costs: &[UsageCost]) -> Result<usize> {
    let tx = conn.unchecked_transaction()?;
    let mut priced = 0;
    for UsageCost { id, cost } in costs {
        priced += tx.execute(
            "UPDATE usage_log SET estimated_cost = ?2 WHERE id = ?1 AND estimated_cost IS NULL",
            rusqlite::params![id, cost],
        )?;
    }
    tx.commit()?;
    Ok(priced)
}

/// The window every usage query reads (`[since, until)`, on the timestamp index); parameters ?1–?2 in `read_window`
/// order.
const USAGE_WHERE: &str = "timestamp >= ?1 AND timestamp < ?2";

fn read_window(q: &UsageQuery) -> (i64, i64) {
    (q.since_at.unwrap_or(0), q.until_at.unwrap_or(i64::MAX))
}

/// The SQL that names a record's bucket: its local date or month.
fn build_bucket_key_sql(bucket: UsageBucketSize) -> &'static str {
    match bucket {
        UsageBucketSize::Day => "date(timestamp / 1000, 'unixepoch', 'localtime')",
        UsageBucketSize::Month => "strftime('%Y-%m', timestamp / 1000, 'unixepoch', 'localtime')",
    }
}

/// A model's key in a split: `provider/model`, as the app keys it.
const MODEL_PART: &str = "provider || '/' || model";

fn list_usage_trend(conn: &Connection, q: &UsageQuery) -> Result<Vec<UsageBucket>> {
    let Some(bucket) = q.bucket else {
        return Ok(Vec::new());
    };
    let key = build_bucket_key_sql(bucket);
    let sql = format!(
        "SELECT {key} AS bucket, COUNT(*), SUM(input_tokens), SUM(output_tokens),
         SUM(COALESCE(cache_read_tokens, 0)), SUM(COALESCE(estimated_cost, 0))
         FROM usage_log WHERE {USAGE_WHERE} GROUP BY bucket ORDER BY bucket"
    );
    let p = read_window(q);
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map(rusqlite::params![p.0, p.1], |row| {
            Ok(UsageBucket {
                key: row.get(0)?,
                calls: row.get(1)?,
                input_tokens: row.get(2)?,
                output_tokens: row.get(3)?,
                cache_read_tokens: row.get(4)?,
                estimated_cost: row.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Each bucket's totals split by `part` (a SQL expression: the model's key, or the use case), oldest bucket first.
fn list_usage_trend_parts(conn: &Connection, q: &UsageQuery, part: &str) -> Result<Vec<UsageBucketPart>> {
    let Some(bucket) = q.bucket else {
        return Ok(Vec::new());
    };
    let key = build_bucket_key_sql(bucket);
    let sql = format!(
        "SELECT {key} AS bucket, {part} AS part, COUNT(*), SUM(input_tokens + output_tokens), SUM(COALESCE(estimated_cost, 0))
         FROM usage_log WHERE {USAGE_WHERE} GROUP BY bucket, part ORDER BY bucket, part"
    );
    let p = read_window(q);
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map(rusqlite::params![p.0, p.1], |row| {
            Ok(UsageBucketPart {
                key: row.get(0)?,
                part: row.get(1)?,
                calls: row.get(2)?,
                tokens: row.get(3)?,
                estimated_cost: row.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// The window's totals per model and use case, costliest first.
fn list_model_use_cases(conn: &Connection, q: &UsageQuery) -> Result<Vec<ModelUseCase>> {
    let p = read_window(q);
    let mut stmt = conn.prepare(&format!(
        "SELECT provider, model, category, COUNT(*), SUM(input_tokens + output_tokens), SUM(COALESCE(estimated_cost, 0))
         FROM usage_log WHERE {USAGE_WHERE}
         GROUP BY provider, model, category ORDER BY SUM(COALESCE(estimated_cost, 0)) DESC, COUNT(*) DESC"
    ))?;
    let rows = stmt
        .query_map(rusqlite::params![p.0, p.1], |row| {
            Ok(ModelUseCase {
                provider: row.get(0)?,
                model: row.get(1)?,
                category: row.get(2)?,
                calls: row.get(3)?,
                tokens: row.get(4)?,
                estimated_cost: row.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// The window's tool calls per tool, most used first (on the tool calls' time index).
fn list_tool_usage(conn: &Connection, q: &UsageQuery) -> Result<Vec<ToolBreakdown>> {
    let p = read_window(q);
    let rows = conn
        .prepare(
            "SELECT tool, COUNT(*), SUM(ok = 0), AVG(duration_ms), MAX(created_at) FROM tool_calls
             WHERE created_at >= ?1 AND created_at < ?2 GROUP BY tool ORDER BY COUNT(*) DESC, tool",
        )?
        .query_map(rusqlite::params![p.0, p.1], |row| {
            Ok(ToolBreakdown {
                tool: row.get(0)?,
                calls: row.get(1)?,
                failed: row.get(2)?,
                avg_ms: row.get(3)?,
                last_used_at: row.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// The window's usage: totals, per model, per use case, per tool, and the trend when a bucket is asked for.
pub fn get_usage_summary(conn: &Connection, q: &UsageQuery) -> Result<UsageSummary> {
    let params = read_window(q);
    #[allow(clippy::type_complexity)]
    let (total_cost, total_input, total_output, total_cache_read, total_calls, unpriced_calls, first_at): (
        f64,
        i64,
        i64,
        i64,
        i64,
        i64,
        Option<i64>,
    ) = conn.query_row(
        &format!(
            "SELECT COALESCE(SUM(estimated_cost), 0), COALESCE(SUM(input_tokens), 0),
             COALESCE(SUM(output_tokens), 0), COALESCE(SUM(cache_read_tokens), 0), COUNT(*),
             COALESCE(SUM(estimated_cost IS NULL), 0), MIN(timestamp)
             FROM usage_log WHERE {USAGE_WHERE}"
        ),
        rusqlite::params![params.0, params.1],
        |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
            ))
        },
    )?;

    let mut stmt = conn.prepare(&format!(
        "SELECT provider, model, COUNT(*), SUM(input_tokens), SUM(output_tokens),
         SUM(COALESCE(cache_read_tokens, 0)), SUM(COALESCE(cache_write_tokens, 0)), SUM(COALESCE(reasoning_tokens, 0)),
         SUM(COALESCE(estimated_cost, 0)), SUM(estimated_cost IS NULL), SUM(audio_seconds)
         FROM usage_log WHERE {USAGE_WHERE}
         GROUP BY provider, model ORDER BY SUM(COALESCE(estimated_cost, 0)) DESC, COUNT(*) DESC"
    ))?;
    let by_provider_model = stmt
        .query_map(rusqlite::params![params.0, params.1], |row| {
            Ok(ProviderModelBreakdown {
                provider: row.get(0)?,
                model: row.get(1)?,
                calls: row.get(2)?,
                input_tokens: row.get(3)?,
                output_tokens: row.get(4)?,
                cache_read_tokens: row.get(5)?,
                cache_write_tokens: row.get(6)?,
                reasoning_tokens: row.get(7)?,
                estimated_cost: row.get(8)?,
                unpriced_calls: row.get(9)?,
                audio_seconds: row.get(10)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut stmt = conn.prepare(&format!(
        "SELECT category, COUNT(*), SUM(input_tokens), SUM(output_tokens), SUM(COALESCE(estimated_cost, 0)), SUM(estimated_cost IS NULL)
         FROM usage_log WHERE {USAGE_WHERE}
         GROUP BY category ORDER BY SUM(COALESCE(estimated_cost, 0)) DESC, COUNT(*) DESC"
    ))?;
    let by_category = stmt
        .query_map(rusqlite::params![params.0, params.1], |row| {
            Ok(CategoryBreakdown {
                category: row.get(0)?,
                calls: row.get(1)?,
                input_tokens: row.get(2)?,
                output_tokens: row.get(3)?,
                estimated_cost: row.get(4)?,
                unpriced_calls: row.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(UsageSummary {
        total_cost,
        total_input_tokens: total_input,
        total_output_tokens: total_output,
        total_cache_read_tokens: total_cache_read,
        total_calls,
        unpriced_calls,
        first_at,
        by_provider_model,
        by_category,
        by_tool: list_tool_usage(conn, q)?,
        trend: list_usage_trend(conn, q)?,
        trend_by_model: list_usage_trend_parts(conn, q, MODEL_PART)?,
        trend_by_use_case: list_usage_trend_parts(conn, q, "category")?,
        by_model_use_case: list_model_use_cases(conn, q)?,
    })
}

/// Records one AI call (on the store's blocking pool).
pub async fn record_usage(store: &Store, record: UsageRecord) -> Result<()> {
    store.write_blocking(move |conn| insert_usage(conn, &record)).await
}

/// The window's usage summary (on the store's blocking pool).
pub async fn summarize_usage(store: &Store, query: UsageQuery) -> Result<UsageSummary> {
    store.read_blocking(move |conn| get_usage_summary(conn, &query)).await
}

/// The AI calls made for `session_id`, newest first (on the store's blocking pool).
pub async fn list_session_usage(store: &Store, session_id: String) -> Result<Vec<SessionUsageRow>> {
    store
        .read_blocking(move |conn| get_session_usage(conn, &session_id))
        .await
}

/// The calls of one model saved without a price (on the store's blocking pool).
pub async fn list_unpriced_usage(store: &Store, provider: String, model: String) -> Result<Vec<UnpricedUsageRow>> {
    store
        .read_blocking(move |conn| get_unpriced_usage(conn, &provider, &model))
        .await
}

/// Saves calls' costs, each only on a call still without a price; returns how many (on the store's blocking pool).
pub async fn price_usage(store: &Store, costs: Vec<UsageCost>) -> Result<usize> {
    store.write_blocking(move |conn| set_usage_costs(conn, &costs)).await
}

/// One AI call to log: which model it ran on, for what (`category`: chat, image, transcription, summary, readAloud), its
/// tokens and the audio it heard or spoke.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct UsageCall {
    pub category: String,
    pub session_id: Option<String>,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub usage: Option<TokenUsage>,
    /// Tokens the model spent thinking.
    pub reasoning_tokens: Option<i64>,
    /// Audio a speech call heard or spoke, in seconds.
    pub audio_seconds: Option<f64>,
}

/// The record a call is saved as, priced by the one price rule at `price` (None: unknown, never free).
fn make_usage_record(call: UsageCall, provider: String, model: String, price: Option<&ModelPrice>) -> UsageRecord {
    let usage = call.usage.unwrap_or_default();
    UsageRecord {
        id: UsageId::new_random(),
        created_at: now_ms(),
        estimated_cost: calculate_cost(price, call.usage.as_ref(), call.audio_seconds.unwrap_or(0.0)),
        category: call.category,
        session_id: call.session_id,
        provider,
        model,
        input_tokens: usage.input_tokens.unwrap_or(0),
        output_tokens: usage.output_tokens.unwrap_or(0),
        cache_read_tokens: Some(usage.cache_read_tokens.unwrap_or(0)),
        cache_write_tokens: Some(usage.cache_write_tokens.unwrap_or(0)),
        reasoning_tokens: Some(call.reasoning_tokens.unwrap_or(0)),
        audio_seconds: call.audio_seconds,
    }
}

/// Logs one AI call, priced by the one price rule (the user's prices, then models.dev's, loaded first). A call without its
/// provider or model isn't logged; a logging failure is only logged, never reaches the caller. Gives what the call cost, in
/// USD; None when its price is unknown.
pub async fn log_usage(store: &Store, models_dev: &ModelsDev, call: UsageCall) -> Option<f64> {
    let (Some(provider), Some(model)) = (call.provider.clone(), call.model.clone()) else {
        return None;
    };
    let category = call.category.clone();
    let logged = async {
        models_dev.ensure_loaded().await;
        let providers: Vec<ModelProvider> = crate::settings::list_providers(store)
            .await?
            .iter()
            .map(ModelProvider::from_row)
            .collect();
        let price = find_model_price(&models_dev.get_catalog(), &providers, &provider, &model);
        let record = make_usage_record(call, provider.clone(), model.clone(), price.as_ref());
        let cost = record.estimated_cost;
        record_usage(store, record).await.map(|_| cost)
    };
    match logged.await {
        Ok(cost) => cost,
        Err(error) => {
            tracing::error!("{category} usage not logged ({provider} {model}): {error}");
            None
        }
    }
}

/// What a saved call used, as `calculate_cost` takes it: no tokens means it was billed by its audio alone, as when it was
/// logged.
fn read_token_usage(row: &UnpricedUsageRow) -> Option<TokenUsage> {
    if row.input_tokens + row.output_tokens == 0 {
        return None;
    }
    Some(TokenUsage {
        input_tokens: Some(row.input_tokens),
        output_tokens: Some(row.output_tokens),
        cache_read_tokens: Some(row.cache_read_tokens),
        cache_write_tokens: Some(row.cache_write_tokens),
    })
}

/// The costs of calls saved without a price at `price`, by the same rule every call is logged with; a call the price
/// can't bill (audio without a per-minute rate) stays unknown.
pub fn price_unpriced_rows(rows: &[UnpricedUsageRow], price: &ModelPrice) -> Vec<UsageCost> {
    rows.iter()
        .filter_map(|row| {
            calculate_cost(Some(price), read_token_usage(row).as_ref(), row.audio_seconds).map(|cost| UsageCost {
                id: row.id.clone(),
                cost,
            })
        })
        .collect()
}

/// Prices a model's earlier calls saved without a price, at the price the user just set; returns how many were priced.
pub async fn price_unpriced_usage(store: &Store, provider: String, model: String, price: ModelPrice) -> Result<usize> {
    let rows = list_unpriced_usage(store, provider, model).await?;
    let costs = price_unpriced_rows(&rows, &price);
    if costs.is_empty() {
        return Ok(0);
    }
    price_usage(store, costs).await
}

/// What some calls cost, as each was priced when logged (a price set later fills the unpriced ones): the USD total of the
/// priced ones and how many have no price.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct SessionCost {
    pub total: f64,
    pub unpriced: usize,
}

/// The one cost rule meetings and dictations read; None when there are no calls.
pub fn sum_session_cost(usage: &[SessionUsageRow]) -> Option<SessionCost> {
    if usage.is_empty() {
        return None;
    }
    Some(SessionCost {
        total: usage.iter().filter_map(|row| row.estimated_cost).sum(),
        unpriced: usage.iter().filter(|row| row.estimated_cost.is_none()).count(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::Events;
    use crate::secrets::Secrets;
    use crate::{Paths, store::Store};

    /// An in-memory database at the current schema.
    fn open_db() -> Store {
        let paths = Paths {
            app_data: "/tmp/app".into(),
            database: "/tmp/app/db.sqlite".into(),
            resources: "/tmp/app/resources".into(),
            logs: "/tmp/app/logs".into(),
            downloads: "/tmp/downloads".into(),
            llama_server: None,
        };
        Store::open_memory_store(paths, Events::new(), Secrets::from_key([7; 32])).unwrap()
    }

    // T1: a meeting's usage shows another session's calls, or out of order.
    #[test]
    fn session_usage_lists_only_that_session_newest_first() {
        open_db()
            .write_now(|conn| {
                for (id, session, category, ts) in [
                    ("u1", "m1", "transcription", 1),
                    ("u2", "m1", "summary", 2),
                    ("u3", "m2", "summary", 3),
                ] {
                    conn.execute(
                        "INSERT INTO usage_log (id, timestamp, category, session_id, provider, model, input_tokens, output_tokens)
                         VALUES (?1, ?2, ?3, ?4, 'openai', 'gpt', 10, 5)",
                        rusqlite::params![id, ts, category, session],
                    )
                    .unwrap();
                }
                let rows = get_session_usage(conn, "m1").unwrap();
                assert_eq!(
                    rows.iter().map(|r| r.category.as_str()).collect::<Vec<_>>(),
                    vec!["summary", "transcription"]
                );
                Ok(())
            })
            .unwrap();
    }

    #[allow(clippy::too_many_arguments)]
    fn seed_usage(
        conn: &Connection,
        id: &str,
        ts: i64,
        provider: &str,
        model: &str,
        category: &str,
        input: i64,
        cost: f64,
    ) {
        conn.execute(
            "INSERT INTO usage_log (id, timestamp, category, provider, model, input_tokens, output_tokens, estimated_cost)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7)",
            rusqlite::params![id, ts, category, provider, model, input, cost],
        )
        .unwrap();
    }

    const DAY_MS: i64 = 86_400_000;

    // T2: repricing picks up another model's calls or already priced ones.
    #[test]
    fn unpriced_usage_lists_only_that_models_calls_without_a_price() {
        open_db()
            .write_now(|conn| {
                let unpriced = |id: &str, model: &str| {
                    conn.execute(
                        "INSERT INTO usage_log (id, timestamp, category, provider, model, input_tokens, output_tokens, cache_read_tokens, estimated_cost, audio_seconds)
                         VALUES (?1, 1, 'chat', 'openrouter', ?2, 1000, 500, 200, NULL, 90)",
                        rusqlite::params![id, model],
                    )
                    .unwrap();
                };
                unpriced("a", "new-model");
                unpriced("b", "other-model");
                seed_usage(conn, "c", 2, "openrouter", "new-model", "chat", 100, 0.5);

                let rows = get_unpriced_usage(conn, "openrouter", "new-model").unwrap();
                assert_eq!(rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), vec!["a"]);
                assert_eq!(
                    (
                        rows[0].input_tokens,
                        rows[0].output_tokens,
                        rows[0].cache_read_tokens,
                        rows[0].audio_seconds
                    ),
                    (1000, 500, 200, 90.0)
                );
                Ok(())
            })
            .unwrap();
    }

    // T3: setting a price overwrites the cost a call was logged at.
    #[test]
    fn usage_costs_fill_only_calls_still_without_a_price() {
        open_db()
            .write_now(|conn| {
                conn.execute(
                    "INSERT INTO usage_log (id, timestamp, category, provider, model, estimated_cost) VALUES ('a', 1, 'chat', 'openrouter', 'm', NULL)",
                    [],
                )
                .unwrap();
                seed_usage(conn, "c", 2, "openrouter", "m", "chat", 100, 0.5);

                let costs = [
                    UsageCost { id: "a".into(), cost: 6.0 },
                    UsageCost { id: "c".into(), cost: 9.0 },
                ];
                assert_eq!(set_usage_costs(conn, &costs).unwrap(), 1);
                let cost = |id: &str| -> Option<f64> {
                    conn.query_row("SELECT estimated_cost FROM usage_log WHERE id = ?1", [id], |r| r.get(0))
                        .unwrap()
                };
                assert_eq!(cost("a"), Some(6.0));
                assert_eq!(cost("c"), Some(0.5), "an already priced call keeps its price");
                Ok(())
            })
            .unwrap();
    }

    // T4: an unpriced call is counted as free (or a free one as unknown).
    #[test]
    fn usage_summary_counts_unknown_prices_apart_from_free() {
        open_db()
            .write_now(|conn| {
                seed_usage(conn, "priced", 1, "gemini", "flash", "chat", 100, 0.10);
                seed_usage(conn, "free", 2, "on-device", "gemma", "chat", 100, 0.0);
                conn.execute(
                    "INSERT INTO usage_log (id, timestamp, category, provider, model, input_tokens, output_tokens, estimated_cost)
                     VALUES ('unknown', 3, 'chat', 'openrouter', 'new-model', 100, 1, NULL)",
                    [],
                )
                .unwrap();
                let all = get_usage_summary(conn, &UsageQuery::default()).unwrap();
                assert_eq!(all.total_calls, 3);
                assert_eq!(all.unpriced_calls, 1, "only the NULL cost is unknown; 0 is free");
                assert!((all.total_cost - 0.10).abs() < 1e-9);
                Ok(())
            })
            .unwrap();
    }

    // T5: a period's window leaks the next day, or its bars and splits don't add up to the total.
    #[test]
    fn usage_summary_filters_windows_and_buckets_add_up() {
        open_db()
            .write_now(|conn| {
                let noon = 20_000 * DAY_MS + DAY_MS / 2; // midday UTC, far from any local midnight
                seed_usage(conn, "a", noon, "gemini", "flash", "chat", 100, 0.10);
                seed_usage(conn, "b", noon + 60_000, "gemini", "flash", "summary", 50, 0.05);
                seed_usage(conn, "c", noon + DAY_MS, "gemini", "pro", "chat", 10, 0.20);
                seed_usage(conn, "d", noon + 2 * DAY_MS, "openai", "gpt", "chat", 7, 0.30);

                let all = get_usage_summary(
                    conn,
                    &UsageQuery {
                        bucket: Some(UsageBucketSize::Day),
                        ..Default::default()
                    },
                )
                .unwrap();
                assert_eq!(all.total_calls, 4);
                assert_eq!(all.first_at, Some(noon));
                assert_eq!(all.trend.len(), 3);
                assert_eq!(all.trend.iter().map(|b| b.calls).sum::<i64>(), all.total_calls);
                assert_eq!(
                    all.trend.iter().map(|b| b.input_tokens).sum::<i64>(),
                    all.total_input_tokens
                );
                assert!((all.trend.iter().map(|b| b.estimated_cost).sum::<f64>() - all.total_cost).abs() < 1e-9);

                // Each split of a bucket adds back up to the bucket: by model, and by use case.
                for parts in [&all.trend_by_model, &all.trend_by_use_case] {
                    for bucket in &all.trend {
                        let mine = parts.iter().filter(|p| p.key == bucket.key);
                        assert_eq!(mine.clone().map(|p| p.calls).sum::<i64>(), bucket.calls);
                        assert!((mine.map(|p| p.estimated_cost).sum::<f64>() - bucket.estimated_cost).abs() < 1e-9);
                    }
                }
                assert!(
                    all.trend_by_model
                        .iter()
                        .any(|p| p.part == "gemini/flash" && p.calls == 2)
                );
                assert_eq!(all.trend_by_use_case.iter().filter(|p| p.part == "summary").count(), 1);
                let flash: Vec<_> = all.by_model_use_case.iter().filter(|m| m.model == "flash").collect();
                assert_eq!(flash.len(), 2, "flash ran for chat and for a summary");

                // [since, until): the first day only; the record exactly at `until` is excluded.
                let window = get_usage_summary(
                    conn,
                    &UsageQuery {
                        since_at: Some(noon),
                        until_at: Some(noon + DAY_MS),
                        ..Default::default()
                    },
                )
                .unwrap();
                assert_eq!(window.total_calls, 2);

                let empty = get_usage_summary(
                    conn,
                    &UsageQuery {
                        since_at: Some(i64::MAX - 1),
                        bucket: Some(UsageBucketSize::Month),
                        ..Default::default()
                    },
                )
                .unwrap();
                assert_eq!((empty.total_calls, empty.first_at, empty.trend.len()), (0, None, 0));
                Ok(())
            })
            .unwrap();
    }

    // T6: earlier calls are repriced wrong, or audio with no per-minute rate gets a made-up cost.
    #[test]
    fn earlier_unpriced_calls_are_priced_at_the_price_set_and_audio_without_a_minute_rate_stays_unknown() {
        let row = |id: &str, input_tokens, output_tokens, audio_seconds| UnpricedUsageRow {
            id: id.into(),
            input_tokens,
            output_tokens,
            cache_read_tokens: 0,
            cache_write_tokens: 0,
            audio_seconds,
        };
        let rows = [row("tokens", 1_000_000, 0, 0.0), row("audio", 0, 0, 60.0)];
        let by_tokens = ModelPrice {
            input_per_1m: 2.0,
            ..Default::default()
        };
        let costs = price_unpriced_rows(&rows, &by_tokens);
        assert_eq!(costs.len(), 1);
        assert_eq!((costs[0].id.as_str(), costs[0].cost), ("tokens", 2.0));
        let by_minute = ModelPrice {
            per_minute: Some(0.5),
            ..by_tokens
        };
        assert_eq!(price_unpriced_rows(&rows, &by_minute)[1].cost, 0.5);
    }

    // T7: a meeting's cost counts unpriced calls as 0 instead of reporting them.
    #[test]
    fn a_sessions_cost_sums_the_priced_calls_and_counts_the_rest() {
        let call = |estimated_cost| SessionUsageRow {
            category: "summary".into(),
            provider: "openai".into(),
            model: "gpt".into(),
            input_tokens: 1,
            output_tokens: 1,
            estimated_cost,
            audio_seconds: 0.0,
            created_at: 0,
        };
        assert_eq!(sum_session_cost(&[]), None);
        assert_eq!(
            sum_session_cost(&[call(Some(1.5)), call(None), call(Some(0.5))]),
            Some(SessionCost {
                total: 2.0,
                unpriced: 1
            })
        );
    }

    // T8: a call isn't logged at the user's price, or an unknown model's call is logged as free.
    #[tokio::test]
    async fn a_call_is_logged_at_the_price_the_user_set() {
        let store = open_db();
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths {
            app_data: dir.path().to_path_buf(),
            ..store.paths().clone()
        };
        // a fresh saved catalog, so nothing is fetched
        std::fs::write(
            dir.path().join("models-dev.json"),
            serde_json::json!({ "fetchedAt": now_ms(), "data": { "x": { "models": {} } } }).to_string(),
        )
        .unwrap();
        let models_dev = ModelsDev::new(&paths, Events::new());
        crate::settings::save_provider(
            &store,
            crate::settings::providers::ProviderUpsertInput {
                provider: "openrouter".into(),
                active: Some(true),
                api_key: None,
                base_url: None,
                data: Some(
                    serde_json::json!({ "models": [{ "id": "m", "price": { "inputPer1M": 1_000_000.0, "outputPer1M": 0.0 } }] })
                        .to_string(),
                ),
            },
        )
        .await
        .unwrap();
        let call = |model: &str| UsageCall {
            category: "chat".into(),
            session_id: Some("s1".into()),
            provider: Some("openrouter".into()),
            model: Some(model.into()),
            usage: Some(TokenUsage {
                input_tokens: Some(3),
                ..Default::default()
            }),
            ..Default::default()
        };
        log_usage(&store, &models_dev, call("m")).await;
        log_usage(&store, &models_dev, call("unknown")).await;
        log_usage(
            &store,
            &models_dev,
            UsageCall {
                model: None,
                ..call("m")
            },
        )
        .await;
        let mut rows = list_session_usage(&store, "s1".into()).await.unwrap();
        rows.sort_by(|a, b| a.model.cmp(&b.model));
        assert_eq!(
            rows.iter()
                .map(|r| (r.model.as_str(), r.estimated_cost))
                .collect::<Vec<_>>(),
            vec![("m", Some(3.0)), ("unknown", None)]
        );
    }
}
