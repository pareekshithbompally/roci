//! From the backend's usage types to the wire's, and back.

use roci_core::models::pricing;
use roci_core::models::usage;

use super::*;
use crate::*;

impl From<UsageQuery> for usage::UsageQuery {
    fn from(query: UsageQuery) -> Self {
        Self {
            since_at: query.since_at,
            until_at: query.until_at,
            bucket: query.bucket.map(Into::into),
        }
    }
}

impl From<UsageBucketSize> for usage::UsageBucketSize {
    fn from(size: UsageBucketSize) -> Self {
        match size {
            UsageBucketSize::Day => Self::Day,
            UsageBucketSize::Month => Self::Month,
        }
    }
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

impl From<UsagePeriod> for roci_api::UsagePeriod {
    fn from(period: UsagePeriod) -> Self {
        match period {
            UsagePeriod::Week => Self::Week,
            UsagePeriod::Month => Self::Month,
            UsagePeriod::All => Self::All,
        }
    }
}

impl From<UsageSplit> for roci_api::UsageSplit {
    fn from(split: UsageSplit) -> Self {
        match split {
            UsageSplit::Model => Self::Model,
            UsageSplit::UseCase => Self::UseCase,
        }
    }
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
