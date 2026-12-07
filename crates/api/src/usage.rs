//! Settings › Analytics: the usage report. A period (this week, this month, all time) stepped back by `offset`, every
//! bucket in it (days still to come too, empty ones as zeros), the lead measure (cost, else requests), its average over
//! the buckets that have started and its change from the period before, the five largest models or use cases with the
//! rest as Other, the busiest bucket, and tokens with their cached share. Days are local, in this Mac's time zone, as
//! the stored usage is bucketed.

use std::collections::HashMap;

use jiff::ToSpan;
use jiff::civil::{Date, Weekday};
use jiff::tz::TimeZone;
use roci_core::models::Catalog;
use roci_core::models::pricing::{ModelPrice, runs_locally};
use roci_core::models::registry::ModelProvider;
use roci_core::models::registry::sources::get_provider_title;
use roci_core::models::usage::{
    ToolBreakdown, UsageBucketPart, UsageBucketSize, UsageQuery, UsageSummary, summarize_usage,
};

use crate::{ApiError, ApiResult, Backend};

/// How many models or use cases the report names (and colours); the rest are Other.
const NAMED_PARTS: usize = 5;
/// A model part's key, as the stored usage joins it.
const MODEL_KEY_SEPARATOR: char = '/';

/// Which stretch of time the report covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsagePeriod {
    Week,
    Month,
    All,
}

/// What the report's parts are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsageSplit {
    Model,
    UseCase,
}

/// What the report leads with: cost when anything in it was priced, else requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsageMeasure {
    Cost,
    Requests,
}

/// One model or use case in the report.
#[derive(Debug, Clone, PartialEq)]
pub struct UsagePart {
    /// `provider/model`, or the use case.
    pub key: String,
    /// The model's provider and its name as the user sees it; None for a use case.
    pub model: Option<UsageModelName>,
    pub cost: f64,
    pub calls: i64,
    pub tokens: i64,
    /// Its lead measure (cost or requests), what Most Used and the chart show.
    pub value: f64,
    /// Among the named parts (coloured in the chart); the rest add up to Other.
    pub named: bool,
}

/// A model's provider and name, as the app shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageModelName {
    /// `provider/model`: the model's id in the report and in Prices.
    pub key: String,
    pub provider: String,
    pub provider_title: String,
    pub model: String,
    pub label: String,
}

/// One bucket: a local day, or a month for all time.
#[derive(Debug, Clone, PartialEq)]
pub struct UsageReportBucket {
    /// When it starts (Unix ms).
    pub start_at: i64,
    /// It has begun (a day still to come hasn't).
    pub started: bool,
    pub cost: f64,
    pub calls: i64,
    pub tokens: i64,
    /// The bucket's lead measure.
    pub value: f64,
    /// The lead measure of each named part, in the order of `parts`' named ones.
    pub named: Vec<f64>,
    /// The lead measure of everything else.
    pub other: f64,
}

/// The usage report for one period.
#[derive(Debug, Clone, PartialEq)]
pub struct UsageReport {
    pub measure: UsageMeasure,
    pub bucket_size: UsageBucketSize,
    /// The window `[since_at, until_at)` (Unix ms); no start for all time.
    pub since_at: Option<i64>,
    pub until_at: i64,
    pub buckets: Vec<UsageReportBucket>,
    /// Every model or use case in the period, largest first by the lead measure.
    pub parts: Vec<UsagePart>,
    /// The lead measure: its total, its average over the started buckets, and the change from the period before
    /// (a fraction; None for all time or when the period before had none).
    pub total: f64,
    pub average: f64,
    pub change: Option<f64>,
    pub total_cost: f64,
    pub total_calls: i64,
    /// Calls with no known price, left out of the cost.
    pub unpriced_calls: i64,
    /// Requests per started bucket, and the busiest bucket's index.
    pub calls_average: f64,
    pub busiest: Option<usize>,
    pub input_tokens: i64,
    pub output_tokens: i64,
    /// Cached input as a share of input (0 to 1).
    pub cached_share: f64,
    pub tokens_average: f64,
    /// Tools the AI used in the period (Settings shows them on their own page).
    pub tools: usize,
    /// Models with no known price (the Prices page's count).
    pub unpriced_models: usize,
    /// The app has recorded no usage at all (not just none in this period).
    pub never_used: bool,
}

/// A report's window and buckets, in local days.
struct Window {
    since: Option<Date>,
    until: Date,
    size: UsageBucketSize,
    starts: Vec<Date>,
}

/// The window `period` stepped back by `offset` covers on `today`, with every bucket in it. All time starts at
/// `first` (the first record's day), or today when there is none.
fn make_window(period: UsagePeriod, offset: u32, today: Date, first_weekday: Weekday, first: Option<Date>) -> Window {
    let offset = i64::from(offset);
    let days = |start: Date, count: i64| -> Vec<Date> {
        (0..count).filter_map(|n| start.checked_add(n.days()).ok()).collect()
    };
    match period {
        UsagePeriod::Week => {
            let back = i64::from(first_weekday.until(today.weekday()));
            let since = today.checked_sub((back + 7 * offset).days()).unwrap_or(today);
            let until = since.checked_add(7.days()).unwrap_or(since);
            Window {
                since: Some(since),
                until,
                size: UsageBucketSize::Day,
                starts: days(since, 7),
            }
        }
        UsagePeriod::Month => {
            let since = today.first_of_month().checked_sub(offset.months()).unwrap_or(today);
            let until = since.checked_add(1.month()).unwrap_or(since);
            let count = i64::from(since.days_in_month());
            Window {
                since: Some(since),
                until,
                size: UsageBucketSize::Day,
                starts: days(since, count),
            }
        }
        UsagePeriod::All => {
            let until = today.tomorrow().unwrap_or(today);
            let mut month = first.unwrap_or(today).first_of_month();
            let mut starts = Vec::new();
            while month <= today {
                starts.push(month);
                match month.checked_add(1.month()) {
                    Ok(next) => month = next,
                    Err(_) => break,
                }
            }
            Window {
                since: None,
                until,
                size: UsageBucketSize::Month,
                starts,
            }
        }
    }
}

/// Where the period before stops for a fair comparison: as many days in as the current period has begun (all of it once
/// the current period is over), so a Tuesday is compared with last Monday and Tuesday, not the whole week before.
fn read_comparable_end(current: &Window, earlier: &Window, today: Date) -> Date {
    let begun = current.starts.iter().filter(|start| **start <= today).count();
    if begun >= current.starts.len() {
        return earlier.until;
    }
    earlier.starts.get(begun).copied().unwrap_or(earlier.until)
}

/// The key the stored usage gives a bucket: `YYYY-MM-DD`, or `YYYY-MM` for a month.
fn make_bucket_key(start: Date, size: UsageBucketSize) -> String {
    match size {
        UsageBucketSize::Day => start.to_string(),
        UsageBucketSize::Month => format!("{:04}-{:02}", start.year(), start.month()),
    }
}

fn read_millis(date: Date, tz: &TimeZone) -> i64 {
    date.to_zoned_datetime(tz.clone())
        .map(|at| at.timestamp().as_millisecond())
        .unwrap_or_default()
}

/// The lead measure of a part or bucket.
fn read_measure(measure: UsageMeasure, cost: f64, calls: i64) -> f64 {
    match measure {
        UsageMeasure::Cost => cost,
        UsageMeasure::Requests => calls as f64,
    }
}

/// The period's parts, largest first by the lead measure (then by the other one), the first five named.
fn rank_parts(summary: &UsageSummary, split: UsageSplit, measure: UsageMeasure) -> Vec<UsagePart> {
    let mut parts: Vec<UsagePart> = match split {
        UsageSplit::Model => summary
            .by_provider_model
            .iter()
            .map(|row| UsagePart {
                key: format!("{}{MODEL_KEY_SEPARATOR}{}", row.provider, row.model),
                model: None,
                cost: row.estimated_cost,
                calls: row.calls,
                tokens: row.input_tokens + row.output_tokens,
                value: 0.0,
                named: false,
            })
            .collect(),
        UsageSplit::UseCase => summary
            .by_category
            .iter()
            .map(|row| UsagePart {
                key: row.category.clone(),
                model: None,
                cost: row.estimated_cost,
                calls: row.calls,
                tokens: row.input_tokens + row.output_tokens,
                value: 0.0,
                named: false,
            })
            .collect(),
    };
    let other = |part: &UsagePart| match measure {
        UsageMeasure::Cost => part.calls as f64,
        UsageMeasure::Requests => part.cost,
    };
    parts.sort_by(|a, b| {
        let lead = read_measure(measure, b.cost, b.calls).total_cmp(&read_measure(measure, a.cost, a.calls));
        lead.then(other(b).total_cmp(&other(a)))
    });
    for part in &mut parts {
        part.value = read_measure(measure, part.cost, part.calls);
    }
    for part in parts.iter_mut().take(NAMED_PARTS) {
        part.named = true;
    }
    parts
}

/// Shapes the period's summary (`current`, bucketed) into the report; `before` is the period before's summary.
#[allow(clippy::too_many_arguments)]
fn make_report(
    window: &Window,
    today: Date,
    tz: &TimeZone,
    split: UsageSplit,
    current: &UsageSummary,
    before: Option<&UsageSummary>,
    never_used: bool,
) -> UsageReport {
    let measure = if current.total_cost > 0.0 {
        UsageMeasure::Cost
    } else {
        UsageMeasure::Requests
    };
    let parts = rank_parts(current, split, measure);
    let named: Vec<&str> = parts.iter().filter(|p| p.named).map(|p| p.key.as_str()).collect();
    let trend: HashMap<&str, _> = current.trend.iter().map(|b| (b.key.as_str(), b)).collect();
    let trend_parts: &[UsageBucketPart] = match split {
        UsageSplit::Model => &current.trend_by_model,
        UsageSplit::UseCase => &current.trend_by_use_case,
    };
    let buckets: Vec<UsageReportBucket> = window
        .starts
        .iter()
        .map(|&start| {
            let key = make_bucket_key(start, window.size);
            let totals = trend.get(key.as_str());
            let mut named_values = vec![0.0; named.len()];
            let mut other = 0.0;
            for part in trend_parts.iter().filter(|p| p.key == key) {
                let value = read_measure(measure, part.estimated_cost, part.calls);
                match named.iter().position(|n| *n == part.part) {
                    Some(index) => named_values[index] += value,
                    None => other += value,
                }
            }
            let cost = totals.map_or(0.0, |b| b.estimated_cost);
            let calls = totals.map_or(0, |b| b.calls);
            UsageReportBucket {
                start_at: read_millis(start, tz),
                started: start <= today,
                cost,
                calls,
                value: read_measure(measure, cost, calls),
                tokens: totals.map_or(0, |b| b.input_tokens + b.output_tokens),
                named: named_values,
                other,
            }
        })
        .collect();
    let started = buckets.iter().filter(|b| b.started).count().max(1) as f64;
    let total = read_measure(measure, current.total_cost, current.total_calls);
    let change = before
        .map(|before| read_measure(measure, before.total_cost, before.total_calls))
        .filter(|before| *before > 0.0)
        .map(|before| (total - before) / before);
    let busiest = buckets
        .iter()
        .enumerate()
        .filter(|(_, b)| b.calls > 0)
        .max_by_key(|(_, b)| b.calls)
        .map(|(index, _)| index);
    let tokens = current.total_input_tokens + current.total_output_tokens;
    UsageReport {
        measure,
        bucket_size: window.size,
        since_at: window.since.map(|since| read_millis(since, tz)),
        until_at: read_millis(window.until, tz),
        buckets,
        parts,
        total,
        average: total / started,
        change,
        total_cost: current.total_cost,
        total_calls: current.total_calls,
        unpriced_calls: current.unpriced_calls,
        calls_average: current.total_calls as f64 / started,
        busiest,
        input_tokens: current.total_input_tokens,
        output_tokens: current.total_output_tokens,
        cached_share: if current.total_input_tokens > 0 {
            current.total_cache_read_tokens as f64 / current.total_input_tokens as f64
        } else {
            0.0
        },
        tokens_average: tokens as f64 / started,
        tools: current.by_tool.len(),
        unpriced_models: 0,
        never_used,
    }
}

/// The part page for `key` from the period's read summary.
fn make_part_page(
    read: &PeriodRead,
    split: UsageSplit,
    key: &str,
    providers: &[ModelProvider],
    price: Option<PriceRow>,
) -> UsagePartPage {
    let current = &read.current;
    let measure = if current.total_cost > 0.0 {
        UsageMeasure::Cost
    } else {
        UsageMeasure::Requests
    };
    let trend_parts = match split {
        UsageSplit::Model => &current.trend_by_model,
        UsageSplit::UseCase => &current.trend_by_use_case,
    };
    let buckets: Vec<(i64, bool, f64)> = read
        .window
        .starts
        .iter()
        .map(|&start| {
            let bucket = make_bucket_key(start, read.window.size);
            let value = trend_parts
                .iter()
                .filter(|p| p.key == bucket && p.part == key)
                .map(|p| read_measure(measure, p.estimated_cost, p.calls))
                .sum();
            (read_millis(start, &read.tz), start <= read.today, value)
        })
        .collect();
    let started = buckets.iter().filter(|b| b.1).count().max(1) as f64;
    let total: f64 = buckets.iter().map(|b| b.2).sum();
    let (provider, model) = key.split_once(MODEL_KEY_SEPARATOR).unwrap_or_default();
    let mut pairs: Vec<UsagePart> = current
        .by_model_use_case
        .iter()
        .filter(|row| match split {
            UsageSplit::Model => row.provider == provider && row.model == model,
            UsageSplit::UseCase => row.category == key,
        })
        .map(|row| {
            let model_key = format!("{}{MODEL_KEY_SEPARATOR}{}", row.provider, row.model);
            let (pair_key, name) = match split {
                UsageSplit::Model => (row.category.clone(), None),
                UsageSplit::UseCase => (model_key.clone(), name_model(&model_key, providers)),
            };
            UsagePart {
                key: pair_key,
                model: name,
                cost: row.estimated_cost,
                calls: row.calls,
                tokens: row.tokens,
                value: read_measure(measure, row.estimated_cost, row.calls),
                named: false,
            }
        })
        .collect();
    pairs.sort_by(|a, b| read_measure(measure, b.cost, b.calls).total_cmp(&read_measure(measure, a.cost, a.calls)));
    let (calls, input_tokens, output_tokens, audio_seconds, cost, unpriced_calls) = match split {
        UsageSplit::Model => current
            .by_provider_model
            .iter()
            .find(|row| row.provider == provider && row.model == model)
            .map_or((0, 0, 0, 0.0, 0.0, 0), |row| {
                (
                    row.calls,
                    row.input_tokens,
                    row.output_tokens,
                    row.audio_seconds,
                    row.estimated_cost,
                    row.unpriced_calls,
                )
            }),
        UsageSplit::UseCase => {
            current
                .by_category
                .iter()
                .find(|row| row.category == key)
                .map_or((0, 0, 0, 0.0, 0.0, 0), |row| {
                    (
                        row.calls,
                        row.input_tokens,
                        row.output_tokens,
                        0.0,
                        row.estimated_cost,
                        row.unpriced_calls,
                    )
                })
        }
    };
    UsagePartPage {
        measure,
        bucket_size: read.window.size,
        buckets,
        total,
        average: total / started,
        pairs,
        calls,
        input_tokens,
        output_tokens,
        audio_seconds,
        cost,
        unpriced_calls,
        cost_per_request: u32::try_from(calls - unpriced_calls)
            .ok()
            .filter(|priced| *priced > 0)
            .map(|priced| cost / f64::from(priced)),
        price,
    }
}

/// The name a model part shows: its saved name (a rename) on its provider, and the provider's title.
fn name_model(key: &str, providers: &[ModelProvider]) -> Option<UsageModelName> {
    let (provider, model) = key.split_once(MODEL_KEY_SEPARATOR)?;
    let label = providers
        .iter()
        .find(|p| p.provider == provider)
        .and_then(|p| p.models.iter().find(|m| m.id == model))
        .map_or_else(|| model.to_string(), |m| m.display_name().to_string());
    Some(UsageModelName {
        key: key.to_string(),
        provider: provider.to_string(),
        provider_title: get_provider_title(provider, providers),
        model: model.to_string(),
        label,
    })
}

/// Where a model's price comes from, in the order that decides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceSource {
    /// It runs on this Mac or a server the user runs.
    Free,
    /// The user set it.
    Yours,
    /// models.dev's.
    Catalog,
    /// None is known: its calls are left out of the cost.
    None,
}

/// One model in Settings › Analytics › Prices.
#[derive(Debug, Clone, PartialEq)]
pub struct PriceRow {
    pub name: UsageModelName,
    pub source: PriceSource,
    /// The user's price, and models.dev's (shown beside it, and what Use models.dev Price goes back to).
    pub yours: Option<ModelPrice>,
    pub catalog: Option<ModelPrice>,
    /// Still saved on its provider, and not free: a price can be set.
    pub editable: bool,
}

/// Every model with a price question: the ones used (most used first), then the ones on active providers with the
/// user's price or none.
fn list_price_rows(used: &[(String, String)], providers: &[ModelProvider], catalog: &Catalog) -> Vec<PriceRow> {
    let saved = providers
        .iter()
        .filter(|p| p.active)
        .flat_map(|p| p.models.iter().map(|m| (p.provider.clone(), m.id.clone())));
    let mut seen = std::collections::HashSet::new();
    used.iter()
        .cloned()
        .map(|key| (key, true))
        .chain(saved.map(|key| (key, false)))
        .filter(|(key, _)| seen.insert(key.clone()))
        .filter_map(|((provider, model), was_used)| {
            let saved_model = providers
                .iter()
                .find(|p| p.provider == provider)
                .and_then(|p| p.models.iter().find(|m| m.id == model));
            let yours = saved_model.and_then(|m| m.price).map(ModelPrice::from);
            let catalog_price = catalog.get_pricing(&provider, &model);
            let source = if runs_locally(&provider, &model) {
                PriceSource::Free
            } else if yours.is_some() {
                PriceSource::Yours
            } else if catalog_price.is_some() {
                PriceSource::Catalog
            } else {
                PriceSource::None
            };
            let listed = was_used || matches!(source, PriceSource::Yours | PriceSource::None);
            if !listed {
                return None;
            }
            Some(PriceRow {
                name: name_model(&format!("{provider}{MODEL_KEY_SEPARATOR}{model}"), providers)?,
                source,
                yours,
                catalog: catalog_price,
                editable: saved_model.is_some() && source != PriceSource::Free,
            })
        })
        .collect()
}

/// One period's usage, read: its window and buckets, its summary (bucketed), and the period before's summary.
struct PeriodRead {
    window: Window,
    today: Date,
    tz: TimeZone,
    current: UsageSummary,
    before: Option<UsageSummary>,
    never_used: bool,
}

/// What a part page shows: the part's own bars and lead figure, what it pairs with (a model's use cases, or a use
/// case's models), and its facts.
#[derive(Debug, Clone, PartialEq)]
pub struct UsagePartPage {
    pub measure: UsageMeasure,
    pub bucket_size: UsageBucketSize,
    /// The part's lead measure in each bucket, and whether the bucket has begun.
    pub buckets: Vec<(i64, bool, f64)>,
    pub total: f64,
    pub average: f64,
    /// Its use cases (a model) or its models (a use case), largest first.
    pub pairs: Vec<UsagePart>,
    pub calls: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub audio_seconds: f64,
    pub cost: f64,
    /// Calls with no known price, left out of the cost.
    pub unpriced_calls: i64,
    /// The cost of a priced call; None when no call was priced.
    pub cost_per_request: Option<f64>,
    /// A model's price row (None for a use case).
    pub price: Option<PriceRow>,
}

impl Backend {
    /// Settings › Analytics › Prices: every used or saved model with its price and where it comes from.
    pub async fn list_model_prices(&self) -> ApiResult<Vec<PriceRow>> {
        let ever = summarize_usage(self.store(), UsageQuery::default()).await?;
        let used: Vec<(String, String)> = ever
            .by_provider_model
            .iter()
            .map(|row| (row.provider.clone(), row.model.clone()))
            .collect();
        let (_, providers) = self.read_settings_and_providers().await?;
        Ok(list_price_rows(&used, &providers, &self.inner.models_dev.get_catalog()))
    }

    /// Reads `period` stepped back `offset` times; `with_before` also reads the period before.
    async fn read_period(
        &self,
        period: UsagePeriod,
        offset: u32,
        first_weekday: u8,
        with_before: bool,
    ) -> ApiResult<PeriodRead> {
        let first_weekday = i8::try_from(first_weekday)
            .ok()
            .and_then(|day| Weekday::from_sunday_one_offset(day).ok())
            .ok_or_else(|| ApiError::new("invalid_input", "the first weekday is 1 (Sunday) to 7 (Saturday)"))?;
        let tz = TimeZone::system();
        let today = jiff::ZonedDateTime::now().date();
        let ever = summarize_usage(self.store(), UsageQuery::default()).await?;
        let first = ever
            .first_at
            .and_then(|at| jiff::Timestamp::from_millisecond(at).ok())
            .map(|at| at.to_zoned_datetime(tz.clone()).date());
        let window = make_window(period, offset, today, first_weekday, first);
        let query = |since: Option<Date>, until: Date, bucket| UsageQuery {
            since_at: since.map(|since| read_millis(since, &tz)),
            until_at: Some(read_millis(until, &tz)),
            bucket,
        };
        let current = summarize_usage(self.store(), query(window.since, window.until, Some(window.size))).await?;
        let before = if with_before && period != UsagePeriod::All {
            let earlier = make_window(period, offset + 1, today, first_weekday, first);
            let until = read_comparable_end(&window, &earlier, today);
            Some(summarize_usage(self.store(), query(earlier.since, until, None)).await?)
        } else {
            None
        };
        Ok(PeriodRead {
            window,
            today,
            tz,
            current,
            before,
            never_used: ever.total_calls == 0,
        })
    }

    /// Settings › Analytics › Tools: the tools the AI used in the period, most used first.
    pub async fn list_usage_tools(
        &self,
        period: UsagePeriod,
        offset: u32,
        first_weekday: u8,
    ) -> ApiResult<Vec<ToolBreakdown>> {
        Ok(self
            .read_period(period, offset, first_weekday, false)
            .await?
            .current
            .by_tool)
    }

    /// Settings › Analytics › a model or use case (`key`, as the report gives it) in the period.
    pub async fn get_usage_part(
        &self,
        period: UsagePeriod,
        offset: u32,
        split: UsageSplit,
        key: String,
        first_weekday: u8,
    ) -> ApiResult<UsagePartPage> {
        let read = self.read_period(period, offset, first_weekday, false).await?;
        let (_, providers) = self.read_settings_and_providers().await?;
        let price = match split {
            UsageSplit::Model => self
                .list_model_prices()
                .await?
                .into_iter()
                .find(|row| format!("{}{MODEL_KEY_SEPARATOR}{}", row.name.provider, row.name.model) == key),
            UsageSplit::UseCase => None,
        };
        Ok(make_part_page(&read, split, &key, &providers, price))
    }

    /// Settings › Analytics: `period` stepped back `offset` times, split by model or use case. `first_weekday` is the
    /// user's (1 is Sunday … 7 is Saturday).
    pub async fn get_usage_report(
        &self,
        period: UsagePeriod,
        offset: u32,
        split: UsageSplit,
        first_weekday: u8,
    ) -> ApiResult<UsageReport> {
        let read = self.read_period(period, offset, first_weekday, true).await?;
        let mut report = make_report(
            &read.window,
            read.today,
            &read.tz,
            split,
            &read.current,
            read.before.as_ref(),
            read.never_used,
        );
        if split == UsageSplit::Model {
            let (_, providers) = self.read_settings_and_providers().await?;
            for part in &mut report.parts {
                part.model = name_model(&part.key, &providers);
            }
        }
        report.unpriced_models = self
            .list_model_prices()
            .await?
            .iter()
            .filter(|row| row.source == PriceSource::None)
            .count();
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use roci_core::models::usage::{CategoryBreakdown, UsageBucket};

    // T1: windows: a week starts on the user's first weekday and steps back by weeks; a month has every day; all time
    // is a month per month since the first record. Each bucket's key matches the stored usage's.
    #[test]
    fn windows_cover_their_period() {
        let thursday = date(2026, 12, 10);
        let week = make_window(UsagePeriod::Week, 0, thursday, Weekday::Monday, None);
        assert_eq!(week.starts.first(), Some(&date(2026, 12, 7)));
        assert_eq!((week.starts.len(), week.until), (7, date(2026, 12, 14)));
        let sunday_week = make_window(UsagePeriod::Week, 1, thursday, Weekday::Sunday, None);
        assert_eq!(sunday_week.since, Some(date(2026, 11, 29)));
        let february = make_window(UsagePeriod::Month, 10, thursday, Weekday::Monday, None);
        assert_eq!((february.since, february.starts.len()), (Some(date(2026, 2, 1)), 28));
        let all = make_window(UsagePeriod::All, 0, thursday, Weekday::Monday, Some(date(2026, 10, 20)));
        assert_eq!(all.starts, [date(2026, 10, 1), date(2026, 11, 1), date(2026, 12, 1)]);
        assert_eq!(make_bucket_key(date(2026, 3, 5), UsageBucketSize::Day), "2026-03-05");
        // On a Thursday this week is compared with last Monday to Thursday; a past week with the whole week before.
        let last = make_window(UsagePeriod::Week, 1, thursday, Weekday::Monday, None);
        assert_eq!(read_comparable_end(&week, &last, thursday), date(2026, 12, 4));
        let before_last = make_window(UsagePeriod::Week, 2, thursday, Weekday::Monday, None);
        assert_eq!(read_comparable_end(&last, &before_last, thursday), before_last.until);
        assert_eq!(make_bucket_key(date(2026, 3, 5), UsageBucketSize::Month), "2026-03");
    }

    fn category(name: &str, calls: i64, cost: f64) -> CategoryBreakdown {
        CategoryBreakdown {
            category: name.into(),
            calls,
            input_tokens: 100,
            output_tokens: 10,
            estimated_cost: cost,
            unpriced_calls: 0,
        }
    }

    fn bucket(key: &str, calls: i64, cost: f64) -> UsageBucket {
        UsageBucket {
            key: key.into(),
            calls,
            input_tokens: 0,
            output_tokens: 0,
            cache_read_tokens: 0,
            estimated_cost: cost,
        }
    }

    fn part(key: &str, part: &str, calls: i64, cost: f64) -> UsageBucketPart {
        UsageBucketPart {
            key: key.into(),
            part: part.into(),
            calls,
            tokens: 0,
            estimated_cost: cost,
        }
    }

    fn summary(categories: Vec<CategoryBreakdown>) -> UsageSummary {
        let total_cost = categories.iter().map(|c| c.estimated_cost).sum();
        let total_calls = categories.iter().map(|c| c.calls).sum();
        UsageSummary {
            total_cost,
            total_input_tokens: 200,
            total_output_tokens: 20,
            total_cache_read_tokens: 50,
            total_calls,
            unpriced_calls: 0,
            first_at: None,
            by_provider_model: Vec::new(),
            by_category: categories,
            by_tool: Vec::new(),
            trend: Vec::new(),
            trend_by_model: Vec::new(),
            trend_by_use_case: Vec::new(),
            by_model_use_case: Vec::new(),
        }
    }

    // T2: the report leads with cost when anything was priced (else requests), averages over the days that have begun,
    // names the five largest parts and adds the rest up as Other in each bucket, compares with the period before, and
    // picks the busiest day.
    #[test]
    fn the_report_leads_averages_ranks_and_compares() {
        let today = date(2026, 12, 9);
        let window = make_window(UsagePeriod::Week, 0, today, Weekday::Monday, None);
        let names = ["a", "b", "c", "d", "e", "f"];
        let mut current = summary(
            names
                .iter()
                .enumerate()
                .map(|(i, n)| category(n, 1, 6.0 - i as f64))
                .collect(),
        );
        current.trend = vec![bucket("2026-12-07", 2, 11.0), bucket("2026-12-08", 4, 10.0)];
        current.trend_by_use_case = vec![part("2026-12-07", "a", 1, 6.0), part("2026-12-07", "f", 1, 1.0)];
        let before = summary(vec![category("a", 3, 10.5)]);
        let tz = TimeZone::UTC;
        let report = make_report(&window, today, &tz, UsageSplit::UseCase, &current, Some(&before), false);

        assert_eq!(report.measure, UsageMeasure::Cost);
        assert_eq!(report.total, 21.0);
        assert_eq!(report.average, 7.0);
        assert_eq!(report.change, Some(1.0));
        assert_eq!(report.busiest, Some(1));
        assert_eq!(report.cached_share, 0.25);
        let named: Vec<&str> = report
            .parts
            .iter()
            .filter(|p| p.named)
            .map(|p| p.key.as_str())
            .collect();
        assert_eq!(named, ["a", "b", "c", "d", "e"]);
        assert_eq!(report.buckets[0].named[0], 6.0);
        assert_eq!(report.buckets[0].other, 1.0);
        assert!(report.buckets[2].started && !report.buckets[3].started);

        let free = summary(vec![category("a", 3, 0.0)]);
        let requests = make_report(&window, today, &tz, UsageSplit::UseCase, &free, None, false);
        assert_eq!(
            (requests.measure, requests.total, requests.change),
            (UsageMeasure::Requests, 3.0, None)
        );
    }

    // T3: Prices lists the models used (most used first), then saved models with the user's price or none; a model run
    // locally is free and can't be priced; one no longer saved can't either.
    #[test]
    fn prices_list_used_then_saved_models_with_their_source() {
        use roci_core::models::registry::{SavedModel, SavedPrice};
        let mut priced = SavedModel::new("mine");
        priced.price = Some(SavedPrice {
            input_per_1m: 1.0,
            output_per_1m: 2.0,
            per_minute: None,
        });
        let providers = [
            ModelProvider {
                provider: "openai".into(),
                active: true,
                models: vec![SavedModel::new("used"), priced, SavedModel::new("unpriced")],
                ..Default::default()
            },
            ModelProvider {
                provider: "local:ollama".into(),
                active: true,
                models: vec![SavedModel::new("llama")],
                ..Default::default()
            },
        ];
        let used = [
            ("local:ollama".to_string(), "llama".to_string()),
            ("openai".to_string(), "gone".to_string()),
            ("openai".to_string(), "used".to_string()),
        ];
        let rows = list_price_rows(&used, &providers, &Catalog::empty());
        let shown: Vec<(&str, PriceSource, bool)> = rows
            .iter()
            .map(|r| (r.name.model.as_str(), r.source, r.editable))
            .collect();
        assert_eq!(
            shown,
            [
                ("llama", PriceSource::Free, false),
                ("gone", PriceSource::None, false),
                ("used", PriceSource::None, true),
                ("mine", PriceSource::Yours, true),
                ("unpriced", PriceSource::None, true),
            ]
        );
    }

    // T4: a model's page shows only its own bars, its use cases largest first, and its own figures.
    #[test]
    fn a_part_page_shows_its_own_usage() {
        use roci_core::models::usage::{ModelUseCase, ProviderModelBreakdown};
        let today = date(2026, 12, 9);
        let mut current = summary(vec![category("chat", 3, 3.0)]);
        current.trend_by_model = vec![
            part("2026-12-07", "openai/gpt", 1, 2.0),
            part("2026-12-07", "openai/other", 1, 5.0),
        ];
        let use_case = |category: &str, cost: f64| ModelUseCase {
            provider: "openai".into(),
            model: "gpt".into(),
            category: category.into(),
            calls: 1,
            tokens: 10,
            estimated_cost: cost,
        };
        current.by_model_use_case = vec![use_case("summary", 0.5), use_case("chat", 1.5)];
        current.by_provider_model = vec![ProviderModelBreakdown {
            provider: "openai".into(),
            model: "gpt".into(),
            calls: 2,
            input_tokens: 40,
            output_tokens: 4,
            cache_read_tokens: 0,
            cache_write_tokens: 0,
            reasoning_tokens: 0,
            estimated_cost: 2.0,
            unpriced_calls: 0,
            audio_seconds: 0.0,
        }];
        let read = PeriodRead {
            window: make_window(UsagePeriod::Week, 0, today, Weekday::Monday, None),
            today,
            tz: TimeZone::UTC,
            current,
            before: None,
            never_used: false,
        };
        let page = make_part_page(&read, UsageSplit::Model, "openai/gpt", &[], None);
        assert_eq!(page.buckets[0].2, 2.0);
        assert_eq!((page.total, page.average), (2.0, 2.0 / 3.0));
        let pairs: Vec<&str> = page.pairs.iter().map(|p| p.key.as_str()).collect();
        assert_eq!(pairs, ["chat", "summary"]);
        assert_eq!((page.calls, page.input_tokens, page.cost), (2, 40, 2.0));
    }
}
