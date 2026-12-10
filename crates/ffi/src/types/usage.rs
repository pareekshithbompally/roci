//! Usage and prices: the AI calls summed over time, by model and by use, and the prices they are counted at.

use roci_core::models::{pricing, usage};

use super::convert_all;

/// Which usage rows to sum: a time window `[since_at, until_at)` (Unix ms), and the trend's bucket.
#[derive(Debug, Clone, Default, uniffi::Record)]
pub struct UsageQuery {
    pub since_at: Option<i64>,
    pub until_at: Option<i64>,
    pub bucket: Option<UsageBucketSize>,
}

impl From<UsageQuery> for usage::UsageQuery {
    fn from(query: UsageQuery) -> Self {
        Self {
            since_at: query.since_at,
            until_at: query.until_at,
            bucket: query.bucket.map(Into::into),
        }
    }
}

/// Calendar bucket for a usage trend, in the machine's local time zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum UsageBucketSize {
    Day,
    Month,
}

impl From<UsageBucketSize> for usage::UsageBucketSize {
    fn from(size: UsageBucketSize) -> Self {
        match size {
            UsageBucketSize::Day => Self::Day,
            UsageBucketSize::Month => Self::Month,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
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

impl From<usage::UsageSummary> for UsageSummary {
    fn from(summary: usage::UsageSummary) -> Self {
        Self {
            total_cost: summary.total_cost,
            total_input_tokens: summary.total_input_tokens,
            total_output_tokens: summary.total_output_tokens,
            total_cache_read_tokens: summary.total_cache_read_tokens,
            total_calls: summary.total_calls,
            unpriced_calls: summary.unpriced_calls,
            first_at: summary.first_at,
            by_provider_model: convert_all(summary.by_provider_model),
            by_category: convert_all(summary.by_category),
            by_tool: convert_all(summary.by_tool),
            trend: convert_all(summary.trend),
            trend_by_model: convert_all(summary.trend_by_model),
            trend_by_use_case: convert_all(summary.trend_by_use_case),
            by_model_use_case: convert_all(summary.by_model_use_case),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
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

impl From<usage::ProviderModelBreakdown> for ProviderModelBreakdown {
    fn from(row: usage::ProviderModelBreakdown) -> Self {
        Self {
            provider: row.provider,
            model: row.model,
            calls: row.calls,
            input_tokens: row.input_tokens,
            output_tokens: row.output_tokens,
            cache_read_tokens: row.cache_read_tokens,
            cache_write_tokens: row.cache_write_tokens,
            reasoning_tokens: row.reasoning_tokens,
            estimated_cost: row.estimated_cost,
            unpriced_calls: row.unpriced_calls,
            audio_seconds: row.audio_seconds,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct CategoryBreakdown {
    pub category: String,
    pub calls: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub estimated_cost: f64,
    pub unpriced_calls: i64,
}

impl From<usage::CategoryBreakdown> for CategoryBreakdown {
    fn from(row: usage::CategoryBreakdown) -> Self {
        Self {
            category: row.category,
            calls: row.calls,
            input_tokens: row.input_tokens,
            output_tokens: row.output_tokens,
            estimated_cost: row.estimated_cost,
            unpriced_calls: row.unpriced_calls,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ToolBreakdown {
    pub tool: String,
    pub calls: i64,
    pub failed: i64,
    pub avg_ms: Option<f64>,
    pub last_used_at: i64,
}

impl From<usage::ToolBreakdown> for ToolBreakdown {
    fn from(row: usage::ToolBreakdown) -> Self {
        Self {
            tool: row.tool,
            calls: row.calls,
            failed: row.failed,
            avg_ms: row.avg_ms,
            last_used_at: row.last_used_at,
        }
    }
}

/// One trend bucket: `key` is the local date (`YYYY-MM-DD`) or month (`YYYY-MM`).
#[derive(Debug, Clone, uniffi::Record)]
pub struct UsageBucket {
    pub key: String,
    pub calls: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub estimated_cost: f64,
}

impl From<usage::UsageBucket> for UsageBucket {
    fn from(row: usage::UsageBucket) -> Self {
        Self {
            key: row.key,
            calls: row.calls,
            input_tokens: row.input_tokens,
            output_tokens: row.output_tokens,
            cache_read_tokens: row.cache_read_tokens,
            estimated_cost: row.estimated_cost,
        }
    }
}

/// What one model or use case added to a trend bucket.
#[derive(Debug, Clone, uniffi::Record)]
pub struct UsageBucketPart {
    pub key: String,
    pub part: String,
    pub calls: i64,
    pub tokens: i64,
    pub estimated_cost: f64,
}

impl From<usage::UsageBucketPart> for UsageBucketPart {
    fn from(row: usage::UsageBucketPart) -> Self {
        Self {
            key: row.key,
            part: row.part,
            calls: row.calls,
            tokens: row.tokens,
            estimated_cost: row.estimated_cost,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ModelUseCase {
    pub provider: String,
    pub model: String,
    pub category: String,
    pub calls: i64,
    pub tokens: i64,
    pub estimated_cost: f64,
}

impl From<usage::ModelUseCase> for ModelUseCase {
    fn from(row: usage::ModelUseCase) -> Self {
        Self {
            provider: row.provider,
            model: row.model,
            category: row.category,
            calls: row.calls,
            tokens: row.tokens,
            estimated_cost: row.estimated_cost,
        }
    }
}

/// One AI call made for a session, newest first.
#[derive(Debug, Clone, uniffi::Record)]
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

impl From<usage::SessionUsageRow> for SessionUsageRow {
    fn from(row: usage::SessionUsageRow) -> Self {
        Self {
            category: row.category,
            provider: row.provider,
            model: row.model,
            input_tokens: row.input_tokens,
            output_tokens: row.output_tokens,
            estimated_cost: row.estimated_cost,
            audio_seconds: row.audio_seconds,
            created_at: row.created_at,
        }
    }
}

/// A model's price in USD: per million tokens, and per minute of audio for speech billed by the minute.
#[derive(Debug, Clone, Copy, PartialEq, Default, uniffi::Record)]
pub struct ModelPrice {
    pub input_per_1m: f64,
    pub output_per_1m: f64,
    pub per_minute: Option<f64>,
    pub cache_read_per_1m: Option<f64>,
    pub cache_write_per_1m: Option<f64>,
}

impl From<pricing::ModelPrice> for ModelPrice {
    fn from(price: pricing::ModelPrice) -> Self {
        Self {
            input_per_1m: price.input_per_1m,
            output_per_1m: price.output_per_1m,
            per_minute: price.per_minute,
            cache_read_per_1m: price.cache_read_per_1m,
            cache_write_per_1m: price.cache_write_per_1m,
        }
    }
}

impl From<usage::UsageBucketSize> for UsageBucketSize {
    fn from(size: usage::UsageBucketSize) -> Self {
        match size {
            usage::UsageBucketSize::Day => Self::Day,
            usage::UsageBucketSize::Month => Self::Month,
        }
    }
}

/// Which stretch of time the usage report covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum UsagePeriod {
    Week,
    Month,
    All,
}

impl From<UsagePeriod> for roci_api::UsagePeriod {
    fn from(period: UsagePeriod) -> Self {
        match period {
            UsagePeriod::Week => Self::Week,
            UsagePeriod::Month => Self::Month,
            UsagePeriod::All => Self::All,
        }
    }
}

/// What the report's parts are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum UsageSplit {
    Model,
    UseCase,
}

impl From<UsageSplit> for roci_api::UsageSplit {
    fn from(split: UsageSplit) -> Self {
        match split {
            UsageSplit::Model => Self::Model,
            UsageSplit::UseCase => Self::UseCase,
        }
    }
}

/// What the report leads with: cost when anything was priced, else requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum UsageMeasure {
    Cost,
    Requests,
}

/// A model's provider and name, as the app shows them.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct UsageModelName {
    /// `provider/model`: the model's id in the report and in Prices.
    pub key: String,
    pub provider: String,
    pub provider_title: String,
    pub model: String,
    pub label: String,
}

/// One model (`provider/model`) or use case in the report.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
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
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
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
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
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

impl From<roci_api::UsageReport> for UsageReport {
    fn from(report: roci_api::UsageReport) -> Self {
        Self {
            measure: report.measure.into(),
            bucket_size: report.bucket_size.into(),
            since_at: report.since_at,
            until_at: report.until_at,
            buckets: report
                .buckets
                .into_iter()
                .map(|bucket| UsageReportBucket {
                    start_at: bucket.start_at,
                    started: bucket.started,
                    cost: bucket.cost,
                    calls: bucket.calls,
                    tokens: bucket.tokens,
                    value: bucket.value,
                    named: bucket.named,
                    other: bucket.other,
                })
                .collect(),
            parts: report.parts.into_iter().map(Into::into).collect(),
            total: report.total,
            average: report.average,
            change: report.change,
            total_cost: report.total_cost,
            total_calls: report.total_calls,
            unpriced_calls: report.unpriced_calls,
            calls_average: report.calls_average,
            busiest: report.busiest.and_then(|index| u32::try_from(index).ok()),
            input_tokens: report.input_tokens,
            output_tokens: report.output_tokens,
            cached_share: report.cached_share,
            tokens_average: report.tokens_average,
            tools: u32::try_from(report.tools).unwrap_or(u32::MAX),
            unpriced_models: u32::try_from(report.unpriced_models).unwrap_or(u32::MAX),
            never_used: report.never_used,
        }
    }
}

/// Where a model's price comes from, in the order that decides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum PriceSource {
    /// It runs on this Mac or a server the user runs.
    Free,
    Yours,
    /// models.dev's.
    Catalog,
    None,
}

/// One model in Settings › Analytics › Prices.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PriceRow {
    pub name: UsageModelName,
    pub source: PriceSource,
    pub yours: Option<ModelPrice>,
    pub catalog: Option<ModelPrice>,
    /// Still saved on its provider, and not free: a price can be set.
    pub editable: bool,
}

impl From<roci_api::PriceRow> for PriceRow {
    fn from(row: roci_api::PriceRow) -> Self {
        Self {
            name: row.name.into(),
            source: match row.source {
                roci_api::PriceSource::Free => PriceSource::Free,
                roci_api::PriceSource::Yours => PriceSource::Yours,
                roci_api::PriceSource::Catalog => PriceSource::Catalog,
                roci_api::PriceSource::None => PriceSource::None,
            },
            yours: row.yours.map(Into::into),
            catalog: row.catalog.map(Into::into),
            editable: row.editable,
        }
    }
}

impl From<roci_api::UsageModelName> for UsageModelName {
    fn from(name: roci_api::UsageModelName) -> Self {
        Self {
            key: name.key,
            provider: name.provider,
            provider_title: name.provider_title,
            model: name.model,
            label: name.label,
        }
    }
}

/// Why a price can't be saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum PriceProblem {
    /// A rate is negative or not a number.
    NegativeRate,
    /// Only one of the input and output rates was given.
    RatesApart,
}

/// One bucket of a part page: when it starts, whether it has begun, and the part's lead measure in it.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct UsagePartBucket {
    pub start_at: i64,
    pub started: bool,
    pub value: f64,
}

/// Settings › Analytics › a model or use case in the period.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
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

impl From<roci_api::UsageMeasure> for UsageMeasure {
    fn from(measure: roci_api::UsageMeasure) -> Self {
        match measure {
            roci_api::UsageMeasure::Cost => Self::Cost,
            roci_api::UsageMeasure::Requests => Self::Requests,
        }
    }
}

impl From<roci_api::UsagePart> for UsagePart {
    fn from(part: roci_api::UsagePart) -> Self {
        Self {
            key: part.key,
            model: part.model.map(Into::into),
            cost: part.cost,
            calls: part.calls,
            tokens: part.tokens,
            value: part.value,
            named: part.named,
        }
    }
}

impl From<roci_api::UsagePartPage> for UsagePartPage {
    fn from(page: roci_api::UsagePartPage) -> Self {
        Self {
            measure: page.measure.into(),
            bucket_size: page.bucket_size.into(),
            buckets: page
                .buckets
                .into_iter()
                .map(|(start_at, started, value)| UsagePartBucket {
                    start_at,
                    started,
                    value,
                })
                .collect(),
            total: page.total,
            average: page.average,
            pairs: page.pairs.into_iter().map(Into::into).collect(),
            calls: page.calls,
            input_tokens: page.input_tokens,
            output_tokens: page.output_tokens,
            audio_seconds: page.audio_seconds,
            cost: page.cost,
            unpriced_calls: page.unpriced_calls,
            cost_per_request: page.cost_per_request,
            price: page.price.map(Into::into),
        }
    }
}
