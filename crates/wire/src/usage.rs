//! Usage and prices: the AI calls summed over time, by model and by use, and the prices they are counted at.

use serde::{Deserialize, Serialize};

/// Which usage rows to sum: a time window `[since_at, until_at)` (Unix ms), and the trend's bucket.
#[derive(Debug, Clone, Default, Serialize, Deserialize, uniffi::Record)]
pub struct UsageQuery {
    pub since_at: Option<i64>,
    pub until_at: Option<i64>,
    pub bucket: Option<UsageBucketSize>,
}

/// Calendar bucket for a usage trend, in the machine's local time zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum UsageBucketSize {
    Day,
    Month,
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct UsageSummary {
    pub total_cost: f64,
    pub total_input_tokens: i64,
    pub total_output_tokens: i64,
    pub total_cache_read_tokens: i64,
    pub total_calls: i64,
    /// Calls whose cost is unknown; left out of `total_cost`.
    pub unpriced_calls: i64,
    /// Earliest record in the window (Unix ms).
    pub first_at: Option<i64>,
    pub by_provider_model: Vec<ProviderModelBreakdown>,
    pub by_category: Vec<CategoryBreakdown>,
    /// The AI's tool calls in chats, most used first.
    pub by_tool: Vec<ToolBreakdown>,
    /// Totals per local day or month, oldest first; empty unless a bucket was asked for.
    pub trend: Vec<UsageBucket>,
    pub trend_by_model: Vec<UsageBucketPart>,
    pub trend_by_use_case: Vec<UsageBucketPart>,
    /// Each model's totals per use case, costliest first.
    pub by_model_use_case: Vec<ModelUseCase>,
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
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
    pub unpriced_calls: i64,
    pub audio_seconds: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct CategoryBreakdown {
    pub category: String,
    pub calls: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub estimated_cost: f64,
    pub unpriced_calls: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct ToolBreakdown {
    pub tool: String,
    pub calls: i64,
    pub failed: i64,
    pub avg_ms: Option<f64>,
    pub last_used_at: i64,
}

/// One trend bucket: `key` is the local date (`YYYY-MM-DD`) or month (`YYYY-MM`).
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct UsageBucket {
    pub key: String,
    pub calls: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub estimated_cost: f64,
}

/// What one model or use case added to a trend bucket.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct UsageBucketPart {
    pub key: String,
    pub part: String,
    pub calls: i64,
    pub tokens: i64,
    pub estimated_cost: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct ModelUseCase {
    pub provider: String,
    pub model: String,
    pub category: String,
    pub calls: i64,
    pub tokens: i64,
    pub estimated_cost: f64,
}

/// One AI call made for a session, newest first.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct SessionUsageRow {
    pub category: String,
    pub provider: String,
    pub model: String,
    pub input_tokens: i64,
    pub output_tokens: i64,
    /// None when the call's price is unknown.
    pub estimated_cost: Option<f64>,
    pub audio_seconds: f64,
    pub created_at: i64,
}

/// A model's price in USD: per million tokens, and per minute of audio for speech billed by the minute.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, uniffi::Record)]
pub struct ModelPrice {
    pub input_per_1m: f64,
    pub output_per_1m: f64,
    pub per_minute: Option<f64>,
    pub cache_read_per_1m: Option<f64>,
    pub cache_write_per_1m: Option<f64>,
}

/// Which stretch of time the usage report covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum UsagePeriod {
    Week,
    Month,
    All,
}

/// What the report's parts are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum UsageSplit {
    Model,
    UseCase,
}

/// What the report leads with: cost when anything was priced, else requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum UsageMeasure {
    Cost,
    Requests,
}

/// A model's provider and name, as the app shows them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct UsageModelName {
    /// `provider/model`: the model's id in the report and in Prices.
    pub key: String,
    pub provider: String,
    pub provider_title: String,
    pub model: String,
    pub label: String,
}

/// One model (`provider/model`) or use case in the report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct UsagePart {
    pub key: String,
    /// None for a use case.
    pub model: Option<UsageModelName>,
    pub cost: f64,
    pub calls: i64,
    pub tokens: i64,
    /// Its lead measure (cost or requests).
    pub value: f64,
    /// Among the five named (coloured) parts; the rest add up to Other.
    pub named: bool,
}

/// One bucket: a local day, or a month for all time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct UsageReportBucket {
    pub start_at: i64,
    pub started: bool,
    pub cost: f64,
    pub calls: i64,
    pub tokens: i64,
    /// The bucket's lead measure.
    pub value: f64,
    /// The lead measure of each named part, in the parts' order.
    pub named: Vec<f64>,
    pub other: f64,
}

/// Settings › Analytics: the usage report for one period.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct UsageReport {
    pub measure: UsageMeasure,
    pub bucket_size: UsageBucketSize,
    pub since_at: Option<i64>,
    pub until_at: i64,
    pub buckets: Vec<UsageReportBucket>,
    pub parts: Vec<UsagePart>,
    pub total: f64,
    pub average: f64,
    /// A fraction; None for all time or when the period before had none.
    pub change: Option<f64>,
    pub total_cost: f64,
    pub total_calls: i64,
    pub unpriced_calls: i64,
    pub calls_average: f64,
    pub busiest: Option<u32>,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cached_share: f64,
    pub tokens_average: f64,
    pub tools: u32,
    /// Models with no known price.
    pub unpriced_models: u32,
    pub never_used: bool,
}

/// Where a model's price comes from, in the order that decides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum PriceSource {
    /// It runs on this Mac or a server the user runs.
    Free,
    Yours,
    /// models.dev's.
    Catalog,
    None,
}

/// One model in Settings › Analytics › Prices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct PriceRow {
    pub name: UsageModelName,
    pub source: PriceSource,
    pub yours: Option<ModelPrice>,
    pub catalog: Option<ModelPrice>,
    /// Still saved on its provider, and not free: a price can be set.
    pub editable: bool,
}

/// Why a price can't be saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum PriceProblem {
    /// A rate is negative or not a number.
    NegativeRate,
    /// Only one of the input and output rates was given.
    RatesApart,
}

/// One bucket of a part page: when it starts, whether it has begun, and the part's lead measure in it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct UsagePartBucket {
    pub start_at: i64,
    pub started: bool,
    pub value: f64,
}

/// Settings › Analytics › a model or use case in the period.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct UsagePartPage {
    pub measure: UsageMeasure,
    pub bucket_size: UsageBucketSize,
    pub buckets: Vec<UsagePartBucket>,
    pub total: f64,
    pub average: f64,
    /// Its use cases (a model) or its models (a use case), largest first.
    pub pairs: Vec<UsagePart>,
    pub calls: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub audio_seconds: f64,
    pub cost: f64,
    pub unpriced_calls: i64,
    /// The cost of a priced call; None when no call was priced.
    pub cost_per_request: Option<f64>,
    /// A model's price row; None for a use case.
    pub price: Option<PriceRow>,
}
