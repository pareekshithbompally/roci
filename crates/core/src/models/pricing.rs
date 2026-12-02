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
        .map(ModelPrice::from);
    get_model_price(provider, model_id, user_price, || {
        catalog.get_pricing(provider, model_id)
    })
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

    const USAGE: TokenUsage = TokenUsage {
        input_tokens: Some(11_722),
        output_tokens: Some(123),
        cache_read_tokens: Some(3_806),
        cache_write_tokens: None,
    };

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

    fn providers() -> Vec<ModelProvider> {
        vec![ModelProvider {
            provider: "openrouter".into(),
            active: true,
            models: vec![priced("new-model", 2.0, 8.0), priced("flash", 1.0, 1.0)],
            ..Default::default()
        }]
    }

    fn price(input_per_1m: f64, output_per_1m: f64, per_minute: Option<f64>) -> ModelPrice {
        ModelPrice {
            input_per_1m,
            output_per_1m,
            per_minute,
            ..Default::default()
        }
    }

    // tests/unit/extensions/pricing.test.ts

    #[test]
    fn prices_a_cloud_model_from_models_dev_cached_input_at_the_cache_rate() {
        let found = find_model_price(&catalog(), &[], "gemini", "flash");
        let cost = calculate_cost(found.as_ref(), Some(&USAGE), 0.0).unwrap();
        assert!((cost - 0.00279648).abs() < 1e-9);
    }

    #[test]
    fn uses_the_price_the_user_set_over_models_dev() {
        let providers = providers();
        assert_eq!(
            find_model_price(&catalog(), &providers, "openrouter", "new-model"),
            Some(price(2.0, 8.0, None))
        );
        assert_eq!(
            find_model_price(&catalog(), &providers, "openrouter", "flash"),
            Some(price(1.0, 1.0, None))
        );
    }

    #[test]
    fn leaves_a_cloud_model_with_no_price_unknown_not_free() {
        assert_eq!(find_model_price(&catalog(), &[], "openrouter", "mystery"), None);
        assert_eq!(calculate_cost(None, Some(&USAGE), 0.0), None);
    }

    #[test]
    fn counts_models_on_this_mac_or_your_own_server_as_free_but_not_a_servers_cloud_models() {
        let free = |provider, model| {
            calculate_cost(
                find_model_price(&catalog(), &[], provider, model).as_ref(),
                Some(&USAGE),
                0.0,
            )
        };
        assert_eq!(free("on-device", "gemma-4-e2b"), Some(0.0));
        assert_eq!(free("apple-intelligence", "apple-intelligence"), Some(0.0));
        assert_eq!(free("local:ollama", "gemma4:31b"), Some(0.0));
        assert_eq!(
            find_model_price(&catalog(), &[], "local:ollama", "gemma4:31b-cloud"),
            None
        );
    }

    #[test]
    fn prices_a_call_by_its_audio_minutes_tokens_and_minutes_added_together() {
        let minutes = calculate_cost(Some(&price(0.0, 0.0, Some(0.006))), None, 90.0).unwrap();
        assert!((minutes - 0.009).abs() < 1e-12);
        let one_token = TokenUsage {
            input_tokens: Some(1),
            ..Default::default()
        };
        let both = calculate_cost(Some(&price(1_000_000.0, 0.0, Some(0.006))), Some(&one_token), 60.0).unwrap();
        assert!((both - 1.006).abs() < 1e-12);
    }

    #[test]
    fn a_speech_call_with_no_per_minute_price_is_unknown_and_on_this_mac_free() {
        assert_eq!(calculate_cost(Some(&price(2.0, 8.0, None)), None, 90.0), None);
        let on_device = find_model_price(&catalog(), &[], "on-device", "parakeet-unified-en");
        assert_eq!(calculate_cost(on_device.as_ref(), None, 90.0), Some(0.0));
    }

    // tests/unit/ai/modelSeed.test.ts

    #[test]
    fn a_seeded_model_is_priced_by_the_minute_where_one_is_published_and_unknown_where_none_is() {
        let empty = Catalog::empty();
        let per_hour = calculate_cost(
            find_model_price(&empty, &[], "elevenlabs", "scribe_v3").as_ref(),
            None,
            3600.0,
        );
        assert!((per_hour.unwrap() - 0.2).abs() < 1e-12);
        let flux = calculate_cost(
            find_model_price(&empty, &[], "deepgram", "flux-general-en").as_ref(),
            None,
            60.0,
        );
        assert!((flux.unwrap() - 0.0065).abs() < 1e-12);
        // recorded and live audio are billed apart, which one price can't hold
        assert_eq!(find_model_price(&empty, &[], "deepgram", "nova-3"), None);
        assert_eq!(find_model_price(&empty, &[], "elevenlabs", "eleven_v3"), None);
    }

    #[test]
    fn add_model_offers_a_speech_providers_seeded_models_reporting_nothing() {
        let empty = Catalog::empty();
        let seeded = empty.list_seeded_models("deepgram");
        assert!(seeded.iter().all(|m| m.report.is_empty()));
        let ids: Vec<&str> = seeded.iter().map(|m| m.id.as_str()).collect();
        assert!(ids.contains(&"nova-3") && ids.contains(&"flux-general-en"));
        assert!(empty.list_seeded_models("openai").is_empty());
    }
}
