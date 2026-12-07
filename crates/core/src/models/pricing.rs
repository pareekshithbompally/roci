//! The one price rule: free when a model runs on this Mac or a server you run, else the price you set, else models.dev's;
//! unknown otherwise (never free). Every cost the app shows or saves comes from here.

use serde::{Deserialize, Serialize};

use super::facts::Catalog;
use super::registry::ModelProvider;
use super::registry::records::{ModelSource, read_model_source};
use super::registry::spine::strip_cloud_suffix;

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

/// On this Mac or a server you run, and not passed on to its maker's cloud (Ollama's `-cloud` models are).
pub fn runs_locally(provider: &str, model_id: &str) -> bool {
    read_model_source(provider) != ModelSource::Cloud && strip_cloud_suffix(model_id) == model_id
}

/// A model's price: free when it runs locally, else `user_price` (the price the user set on its saved provider), else
/// `catalog_price()` (models.dev's: `find_model_price` passes the loaded catalog's); None when unknown.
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

/// A model's price from the loaded models.dev `catalog` and the price the user set on its saved provider (`providers`,
/// on or off); None when unknown.
pub fn find_model_price(
    catalog: &Catalog,
    providers: &[ModelProvider],
    provider: &str,
    model_id: &str,
) -> Option<ModelPrice> {
    let user_price = providers
        .iter()
        .find(|p| p.provider == provider)
        .and_then(|p| p.models.iter().find(|m| m.id == model_id))
        .and_then(|m| m.price)
        .map(|price| keep_cache_rates(price.into(), catalog.get_pricing(provider, model_id)));
    get_model_price(provider, model_id, user_price, || {
        catalog.get_pricing(provider, model_id)
    })
}

/// The user's price with models.dev's cache rates, which the user doesn't set: cached tokens keep their own (lower)
/// rate rather than being charged as plain input.
pub fn keep_cache_rates(price: ModelPrice, catalog: Option<ModelPrice>) -> ModelPrice {
    ModelPrice {
        cache_read_per_1m: price.cache_read_per_1m.or(catalog.and_then(|c| c.cache_read_per_1m)),
        cache_write_per_1m: price.cache_write_per_1m.or(catalog.and_then(|c| c.cache_write_per_1m)),
        ..price
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::registry::{SavedModel, SavedPrice};
    use serde_json::json;

    fn catalog() -> Catalog {
        Catalog::from_json(json!({
            "google": { "models": { "flash": { "id": "flash", "cost": { "input": 0.3, "output": 2.5, "cache_read": 0.03 } } } },
        }))
        .unwrap()
    }

    fn priced(id: &str, input_per_1m: f64, output_per_1m: f64) -> SavedModel {
        SavedModel {
            price: Some(SavedPrice {
                input_per_1m,
                output_per_1m,
                per_minute: None,
            }),
            ..SavedModel::new(id)
        }
    }

    fn provider(provider: &str, models: Vec<SavedModel>) -> ModelProvider {
        ModelProvider {
            provider: provider.into(),
            active: true,
            models,
            ..Default::default()
        }
    }

    fn price(input_per_1m: f64, output_per_1m: f64, per_minute: Option<f64>) -> ModelPrice {
        ModelPrice {
            input_per_1m,
            output_per_1m,
            per_minute,
            ..Default::default()
        }
    }

    // T1: a model is priced from the wrong source: a local model costs money, the user's price loses to models.dev
    // (or drops models.dev's cache rate, charging cached tokens as input), or a model nobody prices counts as free.
    #[test]
    fn a_price_comes_from_this_device_then_yours_then_models_dev() {
        let providers = [
            provider("gemini", vec![priced("flash", 1.0, 1.0)]),
            provider("openrouter", vec![priced("new-model", 2.0, 8.0)]),
            provider("local:ollama", vec![priced("gemma4:31b", 5.0, 5.0)]),
        ];
        let models_dev = ModelPrice {
            cache_read_per_1m: Some(0.03),
            ..price(0.3, 2.5, None)
        };
        // (provider, model, the user's prices?) → price
        let cases = [
            ("on-device", "gemma-4-e2b", true, Some(FREE)),
            ("apple-intelligence", "apple-intelligence", true, Some(FREE)),
            ("local:ollama", "gemma4:31b", true, Some(FREE)),
            ("local:ollama", "gemma4:31b-cloud", true, None),
            (
                "gemini",
                "flash",
                true,
                Some(ModelPrice {
                    cache_read_per_1m: Some(0.03),
                    ..price(1.0, 1.0, None)
                }),
            ),
            ("gemini", "flash", false, Some(models_dev)),
            ("openrouter", "new-model", true, Some(price(2.0, 8.0, None))),
            ("openrouter", "mystery", true, None),
        ];
        for (provider, model, yours, expected) in cases {
            let providers: &[ModelProvider] = if yours { &providers } else { &[] };
            assert_eq!(
                find_model_price(&catalog(), providers, provider, model),
                expected,
                "{provider} {model} yours={yours}"
            );
        }
    }

    // T2: a call's cost is wrong: cached input at the full rate, tokens and audio minutes not added together, or a
    // call billed by what has no price shown as free.
    #[test]
    fn a_calls_cost_adds_tokens_cache_and_minutes_or_stays_unknown() {
        let usage = TokenUsage {
            input_tokens: Some(11_722),
            output_tokens: Some(123),
            cache_read_tokens: Some(3_806),
            cache_write_tokens: None,
        };
        let one_token = TokenUsage {
            input_tokens: Some(1),
            ..Default::default()
        };
        let flash = find_model_price(&catalog(), &[], "gemini", "flash");
        // (price, tokens, audio seconds) → USD
        let cases = [
            (flash, Some(usage), 0.0, Some(0.00279648)),
            (Some(price(0.0, 0.0, Some(0.006))), None, 90.0, Some(0.009)),
            (
                Some(price(1_000_000.0, 0.0, Some(0.006))),
                Some(one_token),
                60.0,
                Some(1.006),
            ),
            (Some(price(2.0, 8.0, None)), None, 90.0, None),
            (Some(FREE), None, 90.0, Some(0.0)),
            (None, Some(usage), 0.0, None),
        ];
        for (n, (price, usage, seconds, expected)) in cases.into_iter().enumerate() {
            let cost = calculate_cost(price.as_ref(), usage.as_ref(), seconds);
            match (cost, expected) {
                (Some(cost), Some(expected)) => assert!((cost - expected).abs() < 1e-9, "case {n}: {cost}"),
                _ => assert_eq!(cost, expected, "case {n}"),
            }
        }
    }
}
