//! The one price rule: free when a model runs on this Mac or a server you run, else the price you set, else models.dev's;
//! unknown otherwise (never free). Every cost the app shows or saves comes from here.

use serde::{Deserialize, Serialize};

/// The on-device provider's id.
const ON_DEVICE_PROVIDER: &str = "on-device";
/// What a server you run (Ollama, LM Studio …) has its provider id start with.
const LOCAL_PROVIDER_PREFIX: &str = "local:";
/// Providers that are apps on this Mac (transcription integrations): Hex and Apple Intelligence.
const INTEGRATION_PROVIDERS: &[&str] = &["hex", "apple-intelligence"];
/// The ending a server's model id has when the server passes it on to its maker's cloud (Ollama's `-cloud` models):
/// `-cloud` or `:cloud`.
const CLOUD_MODEL_SUFFIXES: &[&str] = &["-cloud", ":cloud"];

/// A model's price in USD: per million tokens (cached input at the cache rates when stated, else the input rate), and
/// per minute of audio for speech billed by the minute.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ModelPrice {
    pub input_per_1m: f64,
    pub output_per_1m: f64,
    pub per_minute: Option<f64>,
    /// USD per 1M cached input tokens (read from cache).
    pub cache_read_per_1m: Option<f64>,
    /// USD per 1M cache write tokens.
    pub cache_write_per_1m: Option<f64>,
}

const FREE: ModelPrice = ModelPrice {
    input_per_1m: 0.0,
    output_per_1m: 0.0,
    per_minute: Some(0.0),
    cache_read_per_1m: None,
    cache_write_per_1m: None,
};

/// A models.dev entry's `cost` (USD per 1M tokens), plus `per_minute` (USD per minute of audio), which only the app's
/// seed for speech providers states.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CatalogCost {
    pub input: Option<f64>,
    pub output: Option<f64>,
    pub cache_read: Option<f64>,
    pub cache_write: Option<f64>,
    pub per_minute: Option<f64>,
}

/// A call's tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct TokenUsage {
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub cache_read_tokens: Option<i64>,
    pub cache_write_tokens: Option<i64>,
}

/// Where a provider's models run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ModelSource {
    OnDevice,
    YourServer,
    Integration,
    Cloud,
}

fn read_model_source(provider: &str) -> ModelSource {
    if provider == ON_DEVICE_PROVIDER {
        ModelSource::OnDevice
    } else if provider.starts_with(LOCAL_PROVIDER_PREFIX) {
        ModelSource::YourServer
    } else if INTEGRATION_PROVIDERS.contains(&provider) {
        ModelSource::Integration
    } else {
        ModelSource::Cloud
    }
}

/// On this Mac or a server you run, and not passed on to its maker's cloud (Ollama's `-cloud` models are).
pub fn runs_locally(provider: &str, model_id: &str) -> bool {
    read_model_source(provider) != ModelSource::Cloud && !CLOUD_MODEL_SUFFIXES.iter().any(|s| model_id.ends_with(s))
}

/// A model's price: free when it runs locally, else `user_price` (the price the user set on its saved provider), else
/// `catalog_price()` (models.dev's, through `read_catalog_price`); None when unknown.
pub fn get_model_price(
    provider: &str,
    model_id: &str,
    user_price: Option<ModelPrice>,
    catalog_price: impl FnOnce() -> Option<ModelPrice>,
) -> Option<ModelPrice> {
    if runs_locally(provider, model_id) {
        return Some(FREE);
    }
    user_price.or_else(catalog_price)
}

/// A model's price from its catalog entry's cost: per 1M tokens when both token rates are stated, per minute of audio
/// when that is; None when neither is.
pub fn read_catalog_price(cost: &CatalogCost) -> Option<ModelPrice> {
    // a stated 0 is a price (a free model), not a missing one
    let tokens = cost.input.zip(cost.output);
    if tokens.is_none() && cost.per_minute.is_none() {
        return None;
    }
    let (input, output) = tokens.unwrap_or((0.0, 0.0));
    Some(ModelPrice {
        input_per_1m: input,
        output_per_1m: output,
        cache_read_per_1m: cost.cache_read,
        cache_write_per_1m: cost.cache_write,
        per_minute: cost.per_minute,
    })
}

/// USD for a call's tokens and audio seconds at `price`; None when the price, or what the call is billed by, is unknown.
pub fn calculate_cost(price: Option<&ModelPrice>, usage: Option<&TokenUsage>, audio_seconds: f64) -> Option<f64> {
    let price = price?;
    let minutes = match price.per_minute {
        Some(per_minute) if audio_seconds > 0.0 => Some((audio_seconds / 60.0) * per_minute),
        _ => None,
    };
    let Some(usage) = usage else { return minutes };
    Some(calculate_token_cost(price, usage) + minutes.unwrap_or(0.0))
}

/// USD for `usage`'s tokens at `price`. Cached input is a subset of input, at the cache rate.
fn calculate_token_cost(price: &ModelPrice, usage: &TokenUsage) -> f64 {
    let cache_read = usage.cache_read_tokens.unwrap_or(0) as f64;
    let cache_write = usage.cache_write_tokens.unwrap_or(0) as f64;
    let standard_input = (usage.input_tokens.unwrap_or(0) as f64 - cache_read - cache_write).max(0.0);
    (standard_input * price.input_per_1m
        + cache_read * price.cache_read_per_1m.unwrap_or(price.input_per_1m)
        + cache_write * price.cache_write_per_1m.unwrap_or(price.input_per_1m)
        + usage.output_tokens.unwrap_or(0) as f64 * price.output_per_1m)
        / 1_000_000.0
}
