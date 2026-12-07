//! A model's profile: each fact taken from the first source that states it (the user, its provider's list, models.dev, a
//! name rule, then its provider's default), with where it came from. Every screen and request reads this one answer.

use serde::{Deserialize, Serialize};

use super::report::ModelReport;
use super::spine::{ASSUMED_INPUT, ASSUMED_OUTPUT, Modality, find_name_rule};
use super::{ModelOverrides, SavedModel};
use crate::models::facts::Catalog;

/// One fact a profile settles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fact {
    Input,
    Output,
    Tools,
    Reasoning,
    ContextTokens,
}

/// Where a fact came from; `similar_name`, `name_rule` and `default` are guesses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactSource {
    User,
    Provider,
    Catalog,
    SimilarName,
    NameRule,
    Default,
}

impl FactSource {
    /// The fact came from a guess, not from the user, the provider or the catalog.
    pub fn is_guess(self) -> bool {
        matches!(
            self,
            FactSource::SimilarName | FactSource::NameRule | FactSource::Default
        )
    }
}

/// Where each fact of a profile came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct FactSources {
    pub input: FactSource,
    pub output: FactSource,
    pub tools: FactSource,
    pub reasoning: FactSource,
    pub context_tokens: FactSource,
}

impl FactSources {
    pub fn get(&self, fact: Fact) -> FactSource {
        match fact {
            Fact::Input => self.input,
            Fact::Output => self.output,
            Fact::Tools => self.tools,
            Fact::Reasoning => self.reasoning,
            Fact::ContextTokens => self.context_tokens,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ModelProfile {
    pub input: Vec<Modality>,
    pub output: Vec<Modality>,
    pub tools: bool,
    pub reasoning: bool,
    /// Context window in tokens; None when no source states it (the gauge hides).
    pub context_tokens: Option<u64>,
    /// Something other than its provider's default states its modalities.
    pub known: bool,
    /// Where each fact came from; for `input`, the sources' own answer (the inputs the user set are `corrected_inputs`).
    pub source_of: FactSources,
    /// Inputs the user turned on or off in the model's ⋯ menu; each is theirs, whatever the sources said.
    pub corrected_inputs: Vec<Modality>,
}

impl ModelProfile {
    /// The profile when a source describes the model; None when only its provider's default does (nothing worth
    /// showing).
    pub fn shown(self) -> Option<ModelProfile> {
        self.known.then_some(self)
    }
}

struct Layer {
    source: FactSource,
    report: ModelReport,
}

/// The model's own catalog entry; one matched only by a similar name gives its inputs and outputs (chips, job fit), never
/// the tools, thinking or context window a request is shaped by.
fn read_catalog_layer(catalog: &Catalog, provider: &str, model: &SavedModel) -> Option<Layer> {
    let found = catalog.get_catalog_report(provider, &model.id)?;
    if found.exact {
        return Some(Layer {
            source: FactSource::Catalog,
            report: found.report,
        });
    }
    Some(Layer {
        source: FactSource::SimilarName,
        report: ModelReport {
            input: found.report.input,
            output: found.report.output,
            ..Default::default()
        },
    })
}

fn read_name_rule_layer(model: &SavedModel) -> Option<Layer> {
    find_name_rule(&model.id).map(|rule| Layer {
        source: FactSource::NameRule,
        report: ModelReport {
            input: Some(rule.input.to_vec()),
            output: Some(rule.output.to_vec()),
            ..Default::default()
        },
    })
}

/// A model no source describes is taken to be a language model; tools and thinking only when a source says so.
fn default_layer() -> Layer {
    Layer {
        source: FactSource::Default,
        report: ModelReport {
            input: Some(ASSUMED_INPUT.to_vec()),
            output: Some(ASSUMED_OUTPUT.to_vec()),
            tools: Some(false),
            reasoning: Some(false),
            context_tokens: None,
        },
    }
}

/// Reads one correction off the overrides (on, off, or not set).
type ReadOverride = fn(&ModelOverrides) -> Option<bool>;

/// The inputs a correction turns on or off.
const INPUT_OVERRIDES: [(ReadOverride, Modality); 3] = [
    (|o| o.vision, Modality::Image),
    (|o| o.audio, Modality::Audio),
    (|o| o.pdf, Modality::Pdf),
];

/// The sources' inputs with the user's input corrections applied; unchanged when there are none.
fn correct_input(input: Vec<Modality>, overrides: &ModelOverrides) -> Vec<Modality> {
    INPUT_OVERRIDES
        .iter()
        .fold(input, |list, (setting, modality)| match setting(overrides) {
            None => list,
            Some(on) => {
                let mut rest: Vec<Modality> = list.into_iter().filter(|m| m != modality).collect();
                if on {
                    rest.push(*modality);
                }
                rest
            }
        })
}

/// The inputs the user set, on or off.
fn list_corrected_inputs(overrides: &ModelOverrides) -> Vec<Modality> {
    INPUT_OVERRIDES
        .iter()
        .filter(|(setting, _)| setting(overrides).is_some())
        .map(|(_, modality)| *modality)
        .collect()
}

/// Its own catalog entry outranks a name rule; a name rule (about this very model) outranks another host's entry for a
/// model with a similar name — `gpt-4o-mini-transcribe` is audio in, whatever a gateway's lookalike says.
fn list_layers(catalog: &Catalog, provider: &str, model: &SavedModel) -> Vec<Layer> {
    let overrides = model.overrides.unwrap_or_default();
    let found = read_catalog_layer(catalog, provider, model);
    let (exact, similar) = match found {
        Some(layer) if layer.source == FactSource::Catalog => (Some(layer), None),
        other => (None, other),
    };
    [
        Some(Layer {
            source: FactSource::User,
            report: ModelReport {
                tools: overrides.tools,
                reasoning: overrides.reasoning,
                ..Default::default()
            },
        }),
        model.reported.clone().map(|report| Layer {
            source: FactSource::Provider,
            report,
        }),
        exact,
        read_name_rule_layer(model),
        similar,
        Some(default_layer()),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The first layer that states the fact, and its source (`default` when none does).
fn settle<T: Clone>(layers: &[Layer], fact: impl Fn(&ModelReport) -> &Option<T>) -> (Option<T>, FactSource) {
    layers
        .iter()
        .find_map(|l| fact(&l.report).clone().map(|value| (Some(value), l.source)))
        .unwrap_or((None, FactSource::Default))
}

/// The model's profile on `provider`, with `catalog` as models.dev's answer.
pub fn read_profile(catalog: &Catalog, provider: &str, model: &SavedModel) -> ModelProfile {
    let layers = list_layers(catalog, provider, model);
    let overrides = model.overrides.unwrap_or_default();
    let (input, input_source) = settle(&layers, |r| &r.input);
    let corrected_inputs = list_corrected_inputs(&overrides);
    let (output, output_source) = settle(&layers, |r| &r.output);
    let (tools, tools_source) = settle(&layers, |r| &r.tools);
    let (reasoning, reasoning_source) = settle(&layers, |r| &r.reasoning);
    let (context_tokens, context_source) = settle(&layers, |r| &r.context_tokens);
    ModelProfile {
        input: correct_input(input.unwrap_or_default(), &overrides),
        output: output.unwrap_or_default(),
        tools: tools.unwrap_or(false),
        reasoning: reasoning.unwrap_or(false),
        context_tokens,
        known: input_source != FactSource::Default
            || output_source != FactSource::Default
            || !corrected_inputs.is_empty(),
        source_of: FactSources {
            input: input_source,
            output: output_source,
            tools: tools_source,
            reasoning: reasoning_source,
            context_tokens: context_source,
        },
        corrected_inputs,
    }
}

/// What a model can do beyond text in and out, as every model list shows it (chips, menu lines).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelFeature {
    Vision,
    Audio,
    Video,
    Pdf,
    Tools,
    Thinking,
}

/// One feature: the fact it rests on, the input it needs (for an input feature), and whether the profile has it.
struct FeatureRule {
    feature: ModelFeature,
    fact: Fact,
    modality: Option<Modality>,
    has: fn(&ModelProfile) -> bool,
}

/// Every feature in display order. Chips, menu lines and corrections all read this one list.
const FEATURES: [FeatureRule; 6] = [
    FeatureRule {
        feature: ModelFeature::Vision,
        fact: Fact::Input,
        modality: Some(Modality::Image),
        has: |p| p.input.contains(&Modality::Image),
    },
    FeatureRule {
        feature: ModelFeature::Audio,
        fact: Fact::Input,
        modality: Some(Modality::Audio),
        has: |p| p.input.contains(&Modality::Audio),
    },
    FeatureRule {
        feature: ModelFeature::Video,
        fact: Fact::Input,
        modality: Some(Modality::Video),
        has: |p| p.input.contains(&Modality::Video),
    },
    FeatureRule {
        feature: ModelFeature::Pdf,
        fact: Fact::Input,
        modality: Some(Modality::Pdf),
        has: |p| p.input.contains(&Modality::Pdf),
    },
    FeatureRule {
        feature: ModelFeature::Tools,
        fact: Fact::Tools,
        modality: None,
        has: |p| p.tools,
    },
    FeatureRule {
        feature: ModelFeature::Thinking,
        fact: Fact::Reasoning,
        modality: None,
        has: |p| p.reasoning,
    },
];

/// A feature the profile has, marked when it rests on a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ShownFeature {
    pub feature: ModelFeature,
    pub guessed: bool,
}

/// A feature rests on a guess unless the user set it, or a source (not a guess) states it.
fn is_guessed(profile: &ModelProfile, rule: &FeatureRule) -> bool {
    !rule.modality.is_some_and(|m| profile.corrected_inputs.contains(&m)) && profile.source_of.get(rule.fact).is_guess()
}

/// The profile's features in display order, each marked when it rests on a guess.
pub fn list_features(profile: &ModelProfile) -> Vec<ShownFeature> {
    FEATURES
        .iter()
        .filter(|rule| (rule.has)(profile))
        .map(|rule| ShownFeature {
            feature: rule.feature,
            guessed: is_guessed(profile, rule),
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use FactSource as S;
    use Modality::*;
    use serde_json::{Value, json};

    /// A catalog whose `provider` lists `model` with `entry` as its facts (models.dev's own words).
    pub(crate) fn catalog_listing(provider: &str, model: &str, entry: Value) -> Catalog {
        let mut entry = entry;
        entry["id"] = json!(model);
        Catalog::from_json(json!({ provider: { "models": { model: entry } } })).unwrap()
    }

    fn with(id: &str, f: impl FnOnce(&mut SavedModel)) -> SavedModel {
        let mut model = SavedModel::new(id);
        f(&mut model);
        model
    }

    fn feature(feature: ModelFeature, guessed: bool) -> ShownFeature {
        ShownFeature { feature, guessed }
    }

    // T1: with no other source, a model is mistaken for chat (or chat for speech), or a name rule grants tools.
    #[test]
    fn name_rules_describe_a_model_nothing_else_knows_without_granting_tools() {
        // (provider, id) → (input, output, known); tools are never granted by a name
        type Case<'a> = (&'a str, &'a str, &'a [Modality], &'a [Modality], bool);
        let cases: [Case; 6] = [
            ("gemini", "mystery-1", &[Text], &[Text], false),
            ("deepgram", "whatever", &[Text], &[Text], false),
            ("gemini", "gemini-3.5-transcribe", &[Audio], &[Text], true),
            ("gemini", "gemini-3.8-flash-tts", &[Text], &[Audio], true),
            ("openai", "text-embedding-3-small", &[Text], &[Vector], true),
            ("mistral", "voxtral-mini-transcribe", &[Audio], &[Text], true),
        ];
        for (provider, id, input, output, known) in cases {
            let profile = read_profile(&Catalog::empty(), provider, &SavedModel::new(id));
            assert_eq!(
                (
                    profile.input.as_slice(),
                    profile.output.as_slice(),
                    profile.known,
                    profile.tools
                ),
                (input, output, known, false),
                "{provider} {id}"
            );
        }
    }

    // T2: a model models.dev lists loses its facts, or a name rule overrides them.
    #[test]
    fn models_dev_describes_a_model_it_lists() {
        let catalog = catalog_listing(
            "anthropic",
            "claude",
            json!({ "modalities": { "input": ["text", "image"], "output": ["text"] }, "tool_call": true,
                "reasoning": true, "limit": { "context": 200_000 } }),
        );
        assert_eq!(
            read_profile(&catalog, "anthropic", &SavedModel::new("claude")),
            ModelProfile {
                input: vec![Text, Image],
                output: vec![Text],
                tools: true,
                reasoning: true,
                context_tokens: Some(200_000),
                known: true,
                source_of: FactSources {
                    input: S::Catalog,
                    output: S::Catalog,
                    tools: S::Catalog,
                    reasoning: S::Catalog,
                    context_tokens: S::Catalog,
                },
                corrected_inputs: vec![],
            }
        );
        // models.dev outranks a name rule: "tts" in this id would say text→audio.
        let catalog = catalog_listing(
            "openai",
            "gpt-4o-mini-tts-chat",
            json!({ "modalities": { "input": ["text", "audio"], "output": ["text", "audio"] } }),
        );
        let profile = read_profile(&catalog, "openai", &SavedModel::new("gpt-4o-mini-tts-chat"));
        assert_eq!((profile.input, profile.output), (vec![Text, Audio], vec![Text, Audio]));
    }

    // T3: a lookalike name grants tools or a context window, or isn't shown as a guess.
    #[test]
    fn a_similar_name_gives_only_inputs_and_outputs_marked_a_guess() {
        let catalog = catalog_listing(
            "google",
            "gemma-4-31b",
            json!({ "modalities": { "input": ["text", "image"], "output": ["text"] }, "tool_call": true,
                "limit": { "context": 128_000 } }),
        );
        let profile = read_profile(&catalog, "local:127.0.0.1:8000", &SavedModel::new("gemma4:31b"));
        assert_eq!(profile.input, vec![Text, Image]);
        assert!(!profile.tools);
        assert_eq!(profile.context_tokens, None);
        assert_eq!(list_features(&profile), vec![feature(ModelFeature::Vision, true)]);
    }

    // T4: another host's lookalike turns a speech model into chat.
    #[test]
    fn a_name_rule_about_the_model_beats_a_similar_name_from_another_host() {
        // another host's lookalike: the same name key, not the same id
        let catalog = catalog_listing(
            "host",
            "gpt-4o-mini-transcribe:latest",
            json!({ "modalities": { "input": ["text", "audio"], "output": ["text"] } }),
        );
        assert!(
            !catalog
                .get_catalog_report("openai", "gpt-4o-mini-transcribe")
                .unwrap()
                .exact
        );
        let profile = read_profile(&catalog, "openai", &SavedModel::new("gpt-4o-mini-transcribe"));
        assert_eq!(profile.input, vec![Audio]);
        assert_eq!(profile.output, vec![Text]);
        assert_eq!(profile.source_of.input, S::NameRule);
    }

    // T5: what the provider reports is ignored, or wipes the facts it doesn't state.
    #[test]
    fn what_the_providers_list_reports_beats_models_dev_fact_by_fact() {
        let catalog = catalog_listing(
            "local:127.0.0.1:9931",
            "lfm",
            json!({ "modalities": { "input": ["text"], "output": ["text"] }, "tool_call": false,
                "limit": { "context": 8_000 } }),
        );
        let model = with("lfm", |m| {
            m.reported = Some(ModelReport {
                input: Some(vec![Text, Audio]),
                tools: Some(true),
                reasoning: Some(true),
                ..Default::default()
            })
        });
        let profile = read_profile(&catalog, "local:127.0.0.1:9931", &model);
        assert_eq!(profile.input, vec![Text, Audio]);
        assert_eq!(profile.output, vec![Text]);
        assert!(profile.tools && profile.reasoning);
        assert_eq!(profile.context_tokens, Some(8_000));
        assert_eq!(
            (
                profile.source_of.input,
                profile.source_of.output,
                profile.source_of.tools,
                profile.source_of.context_tokens
            ),
            (S::Provider, S::Catalog, S::Provider, S::Catalog)
        );
    }

    // T6: a user's correction is overridden by a source.
    #[test]
    fn the_users_corrections_beat_every_source() {
        let catalog = catalog_listing(
            "openai",
            "gpt",
            json!({ "modalities": { "input": ["text", "audio"], "output": ["text"] }, "tool_call": true }),
        );
        let model = with("gpt", |m| {
            m.reported = Some(ModelReport {
                reasoning: Some(true),
                ..Default::default()
            });
            m.overrides = Some(ModelOverrides {
                tools: Some(false),
                audio: Some(false),
                ..Default::default()
            });
        });
        let profile = read_profile(&catalog, "openai", &model);
        assert_eq!(profile.input, vec![Text]);
        assert!(!profile.tools && profile.reasoning);
        assert_eq!(profile.corrected_inputs, vec![Audio]);
        assert_eq!(
            (
                profile.source_of.input,
                profile.source_of.tools,
                profile.source_of.reasoning
            ),
            (S::Catalog, S::User, S::Provider)
        );
        assert_eq!(list_features(&profile), vec![feature(ModelFeature::Thinking, false)]);
    }

    // T7: the user's PDF or vision switch doesn't add or remove the input, or shows as a guess.
    #[test]
    fn the_users_input_switches_add_or_remove_the_input_as_their_own() {
        let model = |overrides| with("my-custom-model", |m| m.overrides = Some(overrides));
        let on = read_profile(
            &Catalog::empty(),
            "my-server",
            &model(ModelOverrides {
                pdf: Some(true),
                vision: Some(true),
                ..Default::default()
            }),
        );
        assert!(on.input.contains(&Pdf) && on.input.contains(&Image));
        let features = list_features(&on);
        assert!(features.contains(&feature(ModelFeature::Pdf, false)));
        assert!(features.contains(&feature(ModelFeature::Vision, false)));
        let off = read_profile(
            &Catalog::empty(),
            "my-server",
            &model(ModelOverrides {
                pdf: Some(false),
                ..Default::default()
            }),
        );
        assert!(!off.input.contains(&Pdf));
    }
}
