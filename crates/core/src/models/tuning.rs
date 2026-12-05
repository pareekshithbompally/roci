//! Settings › Personalization › Model Tuning: an on-device chat model's options in llama-server's names, the maker's
//! and Roci's defaults beneath the user's, the simple presets (Style, Avoid Repeating) over them, and the choices the
//! screen offers. The resolved options are what the Mac's server loads each model with (`llama_server`).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// A KV cache type (`cache-type-k` and `-v`): f16 is llama.cpp's own (Memory Saver Off).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KvType {
    F16,
    Q8_0,
    Q4_0,
}

impl KvType {
    /// Its llama.cpp name (`cache-type-k`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::F16 => "f16",
            Self::Q8_0 => "q8_0",
            Self::Q4_0 => "q4_0",
        }
    }
}

/// Speculative drafting's setting: only `none` (off) is saved; unset drafts as the model can.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpecType {
    None,
}

/// One chat model's options, as saved (what the user changed) or resolved (over the defaults). Unset is llama.cpp's own.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelTuning {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temp: Option<f64>,
    #[serde(rename = "top-p", skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,
    #[serde(rename = "top-k", skip_serializing_if = "Option::is_none")]
    pub top_k: Option<f64>,
    #[serde(rename = "min-p", skip_serializing_if = "Option::is_none")]
    pub min_p: Option<f64>,
    #[serde(rename = "repeat-penalty", skip_serializing_if = "Option::is_none")]
    pub repeat_penalty: Option<f64>,
    #[serde(rename = "presence-penalty", skip_serializing_if = "Option::is_none")]
    pub presence_penalty: Option<f64>,
    #[serde(rename = "frequency-penalty", skip_serializing_if = "Option::is_none")]
    pub frequency_penalty: Option<f64>,
    #[serde(rename = "dry-multiplier", skip_serializing_if = "Option::is_none")]
    pub dry_multiplier: Option<f64>,
    #[serde(rename = "repeat-last-n", skip_serializing_if = "Option::is_none")]
    pub repeat_last_n: Option<f64>,
    /// The longest reply, tokens; -1: no limit.
    #[serde(rename = "n-predict", skip_serializing_if = "Option::is_none")]
    pub n_predict: Option<i64>,
    /// The most thinking, tokens; -1: no limit, 0: none.
    #[serde(rename = "reasoning-budget", skip_serializing_if = "Option::is_none")]
    pub reasoning_budget: Option<i64>,
    #[serde(rename = "ctx-size", skip_serializing_if = "Option::is_none")]
    pub ctx_size: Option<i64>,
    #[serde(rename = "cache-type-k", skip_serializing_if = "Option::is_none")]
    pub cache_type_k: Option<KvType>,
    #[serde(rename = "cache-type-v", skip_serializing_if = "Option::is_none")]
    pub cache_type_v: Option<KvType>,
    /// `none`: no speculative drafting (Speed-Up off).
    #[serde(rename = "spec-type", skip_serializing_if = "Option::is_none")]
    pub spec_type: Option<SpecType>,
}

impl ModelTuning {
    /// `top` over `self`: every option `top` sets wins.
    pub fn overlay(self, top: ModelTuning) -> ModelTuning {
        let pick = |a: Value, b: Value| -> Value {
            let (Value::Object(mut base), Value::Object(over)) = (a, b) else {
                return Value::Null;
            };
            base.extend(over);
            Value::Object(base)
        };
        let merged = pick(to_value(&self), to_value(&top));
        serde_json::from_value(merged).unwrap_or(top)
    }

    /// Its options as the server's preset takes them.
    pub fn to_options(self) -> HashMap<String, Value> {
        match to_value(&self) {
            Value::Object(map) => map.into_iter().collect(),
            _ => HashMap::new(),
        }
    }

    /// The tuning saved for a model, read leniently (unknown keys and wrong types dropped).
    pub fn read(saved: Option<&Map<String, Value>>) -> ModelTuning {
        saved
            .and_then(|map| serde_json::from_value(Value::Object(map.clone())).ok())
            .unwrap_or_default()
    }
}

fn to_value(tuning: &ModelTuning) -> Value {
    serde_json::to_value(tuning).unwrap_or(Value::Null)
}

/// Every chat model's options where its maker states none: 16K of context (the app's chat with its tools needs about 5K
/// before any history), and Llama.app's reply and thinking limits.
pub const ROCI_DEFAULTS: ModelTuning = ModelTuning {
    ctx_size: Some(16_384),
    n_predict: Some(8_192),
    reasoning_budget: Some(1_024),
    temp: None,
    top_p: None,
    top_k: None,
    min_p: None,
    repeat_penalty: None,
    presence_penalty: None,
    frequency_penalty: None,
    dry_multiplier: None,
    repeat_last_n: None,
    cache_type_k: None,
    cache_type_v: None,
    spec_type: None,
};

/// llama.cpp's own value of each sampling option no preset sets (`common_params_sampling`).
pub const ENGINE_SAMPLING: ModelTuning = ModelTuning {
    temp: Some(0.8),
    top_p: Some(0.95),
    top_k: Some(40.0),
    min_p: Some(0.05),
    repeat_penalty: Some(1.0),
    presence_penalty: Some(0.0),
    frequency_penalty: Some(0.0),
    dry_multiplier: Some(0.0),
    repeat_last_n: Some(64.0),
    ..ROCI_DEFAULTS
};

/// The maker's settings for `model` (its model card), or none.
pub fn get_maker_defaults(model: &str) -> ModelTuning {
    let gemma = ModelTuning {
        temp: Some(1.0),
        top_p: Some(0.95),
        top_k: Some(64.0),
        min_p: Some(0.0),
        presence_penalty: Some(0.0),
        repeat_penalty: Some(1.0),
        ..ModelTuning::default()
    };
    match model {
        "gemma-4-e4b" | "gemma-4-e2b" | "nemotron-3.5-bolt-e4b" => gemma,
        "lfm3-omni-2b" => ModelTuning {
            temp: Some(0.3),
            top_p: Some(1.0),
            top_k: Some(0.0),
            min_p: Some(0.15),
            presence_penalty: Some(0.0),
            repeat_penalty: Some(1.05),
            dry_multiplier: Some(0.8),
            ..ModelTuning::default()
        },
        _ => ModelTuning::default(),
    }
}

/// What `model` runs with: the user's over the maker's over Roci's.
pub fn resolve_tuning(model: &str, saved: ModelTuning) -> ModelTuning {
    ROCI_DEFAULTS.overlay(get_maker_defaults(model)).overlay(saved)
}

/// Style: how freely the model writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StyleChoice {
    Precise,
    /// The maker's own setting (sets nothing).
    Balanced,
    Creative,
}

/// Avoid Repeating.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatsChoice {
    Off,
    Light,
    Strong,
}

impl StyleChoice {
    pub const ALL: [StyleChoice; 3] = [StyleChoice::Precise, StyleChoice::Balanced, StyleChoice::Creative];

    fn tuning(self) -> ModelTuning {
        match self {
            StyleChoice::Precise => ModelTuning {
                temp: Some(0.2),
                top_p: Some(0.9),
                ..ModelTuning::default()
            },
            StyleChoice::Balanced => ModelTuning::default(),
            StyleChoice::Creative => ModelTuning {
                temp: Some(1.0),
                top_p: Some(1.0),
                ..ModelTuning::default()
            },
        }
    }
}

impl RepeatsChoice {
    pub const ALL: [RepeatsChoice; 3] = [RepeatsChoice::Off, RepeatsChoice::Light, RepeatsChoice::Strong];

    fn tuning(self) -> ModelTuning {
        let penalty = match self {
            RepeatsChoice::Off => 1.0,
            RepeatsChoice::Light => 1.05,
            RepeatsChoice::Strong => 1.15,
        };
        ModelTuning {
            repeat_penalty: Some(penalty),
            ..ModelTuning::default()
        }
    }
}

/// The Style the settings match; None: Custom. Balanced (the maker's) while the user set neither temp nor top-p.
pub fn find_style(saved: ModelTuning, resolved: ModelTuning) -> Option<StyleChoice> {
    StyleChoice::ALL.into_iter().find(|choice| match choice {
        StyleChoice::Balanced => saved.temp.is_none() && saved.top_p.is_none(),
        _ => {
            let set = choice.tuning();
            resolved.temp == set.temp && resolved.top_p == set.top_p
        }
    })
}

/// The Avoid Repeating the settings match; None: Custom.
pub fn find_repeats(resolved: ModelTuning) -> Option<RepeatsChoice> {
    RepeatsChoice::ALL
        .into_iter()
        .find(|choice| resolved.repeat_penalty.unwrap_or(1.0) == choice.tuning().repeat_penalty.unwrap_or(1.0))
}

/// `saved` with Style set to `choice`: its keys cleared, then the choice's values.
pub fn with_style(saved: ModelTuning, choice: StyleChoice) -> ModelTuning {
    let cleared = ModelTuning {
        temp: None,
        top_p: None,
        ..saved
    };
    cleared.overlay(choice.tuning())
}

pub fn with_repeats(saved: ModelTuning, choice: RepeatsChoice) -> ModelTuning {
    let cleared = ModelTuning {
        repeat_penalty: None,
        ..saved
    };
    cleared.overlay(choice.tuning())
}

/// Longest Reply's choices, tokens (-1: no limit).
pub const REPLY_TOKENS_OPTIONS: [i64; 4] = [512, 2_048, 8_192, -1];
/// Thinking Budget's choices, tokens (0: off, -1: no limit).
pub const THINKING_TOKENS_OPTIONS: [i64; 5] = [0, 512, 1_024, 4_096, -1];
/// The smallest context offered: the app's chat with its tools takes about 5,000 tokens before any history.
pub const MIN_CONTEXT_TOKENS: i64 = 8_192;

/// Context sizes offered for a model whose own maximum is `max`: powers of two from the smallest up to it.
pub fn list_context_sizes(max: i64) -> Vec<i64> {
    let mut sizes = Vec::new();
    let mut size = MIN_CONTEXT_TOKENS;
    while size <= max.max(MIN_CONTEXT_TOKENS) {
        sizes.push(size);
        size *= 2;
    }
    sizes
}

/// A sampling option the Advanced sheet sets, with its range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SamplingRange {
    pub key: SamplingKey,
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

/// The Advanced sheet's options, by group: sampling, then repeats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SamplingKey {
    Temp,
    TopP,
    TopK,
    MinP,
    RepeatPenalty,
    PresencePenalty,
    FrequencyPenalty,
    DryMultiplier,
    RepeatLastN,
}

pub const SAMPLING_RANGES: [SamplingRange; 9] = [
    range(SamplingKey::Temp, 0.0, 2.0, 0.05),
    range(SamplingKey::TopP, 0.05, 1.0, 0.05),
    range(SamplingKey::TopK, 0.0, 200.0, 1.0),
    range(SamplingKey::MinP, 0.0, 0.5, 0.01),
    range(SamplingKey::RepeatPenalty, 1.0, 1.5, 0.01),
    range(SamplingKey::PresencePenalty, 0.0, 2.0, 0.05),
    range(SamplingKey::FrequencyPenalty, 0.0, 2.0, 0.05),
    range(SamplingKey::DryMultiplier, 0.0, 2.0, 0.05),
    range(SamplingKey::RepeatLastN, 0.0, 512.0, 16.0),
];

const fn range(key: SamplingKey, min: f64, max: f64, step: f64) -> SamplingRange {
    SamplingRange { key, min, max, step }
}

impl SamplingKey {
    /// Its value in `tuning`, else llama.cpp's own.
    pub fn read(self, tuning: ModelTuning) -> f64 {
        let get = |t: ModelTuning| match self {
            SamplingKey::Temp => t.temp,
            SamplingKey::TopP => t.top_p,
            SamplingKey::TopK => t.top_k,
            SamplingKey::MinP => t.min_p,
            SamplingKey::RepeatPenalty => t.repeat_penalty,
            SamplingKey::PresencePenalty => t.presence_penalty,
            SamplingKey::FrequencyPenalty => t.frequency_penalty,
            SamplingKey::DryMultiplier => t.dry_multiplier,
            SamplingKey::RepeatLastN => t.repeat_last_n,
        };
        get(tuning).or(get(ENGINE_SAMPLING)).unwrap_or(0.0)
    }

    /// `tuning` with this option set (None: back to its default).
    pub fn write(self, tuning: ModelTuning, value: Option<f64>) -> ModelTuning {
        let mut t = tuning;
        match self {
            SamplingKey::Temp => t.temp = value,
            SamplingKey::TopP => t.top_p = value,
            SamplingKey::TopK => t.top_k = value,
            SamplingKey::MinP => t.min_p = value,
            SamplingKey::RepeatPenalty => t.repeat_penalty = value,
            SamplingKey::PresencePenalty => t.presence_penalty = value,
            SamplingKey::FrequencyPenalty => t.frequency_penalty = value,
            SamplingKey::DryMultiplier => t.dry_multiplier = value,
            SamplingKey::RepeatLastN => t.repeat_last_n = value,
        }
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // T1: the user's settings win over the maker's, the maker's over Roci's; presets read back as chosen.
    #[test]
    fn tuning_resolves_in_order_and_presets_read_back() {
        let saved = with_style(ModelTuning::default(), StyleChoice::Precise);
        let resolved = resolve_tuning("gemma-4-e2b", saved);
        assert_eq!(resolved.temp, Some(0.2));
        assert_eq!(resolved.top_k, Some(64.0));
        assert_eq!(resolved.ctx_size, Some(16_384));
        assert_eq!(find_style(saved, resolved), Some(StyleChoice::Precise));
        let balanced = resolve_tuning("gemma-4-e2b", ModelTuning::default());
        assert_eq!(
            find_style(ModelTuning::default(), balanced),
            Some(StyleChoice::Balanced)
        );
        assert_eq!(
            find_repeats(resolve_tuning("lfm3-omni-2b", ModelTuning::default())),
            Some(RepeatsChoice::Light)
        );
        assert_eq!(list_context_sizes(40_000), vec![8_192, 16_384, 32_768]);
        let options = resolved.to_options();
        assert_eq!(options["top-p"], 0.9);
    }
}
