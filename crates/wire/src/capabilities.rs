//! A model's modalities, profile and capabilities (takes → gives · can), and the corrections its ⋯ menu offers.

use serde::{Deserialize, Serialize};

/// What goes in or comes out of a model; `vector` is an embedding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum Modality {
    Text,
    Audio,
    Image,
    Video,
    Pdf,
    Vector,
}

/// What a model takes, gives and can do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ModelProfile {
    pub input: Vec<Modality>,
    pub output: Vec<Modality>,
    pub tools: bool,
    pub reasoning: bool,
    /// Context window in tokens; None when no source states it.
    pub context_tokens: Option<u64>,
    /// Something other than its provider's default states its modalities.
    pub known: bool,
    pub source_of: FactSources,
    /// Inputs the user turned on or off.
    pub corrected_inputs: Vec<Modality>,
    /// Outputs the user declared on or off.
    pub corrected_outputs: Vec<Modality>,
}

/// Where each fact of a profile came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct FactSources {
    pub input: FactSource,
    pub output: FactSource,
    pub tools: FactSource,
    pub reasoning: FactSource,
    pub context_tokens: FactSource,
}

/// Where a fact came from; `similar_name`, `name_rule` and `default` are guesses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum FactSource {
    User,
    Provider,
    Catalog,
    SimilarName,
    NameRule,
    Default,
}

/// What a model can do beyond its modalities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum Ability {
    Tools,
    Thinking,
}

/// One capability: a modality the model takes or gives, or an ability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum Capability {
    Takes { modality: Modality },
    Gives { modality: Modality },
    Can { ability: Ability },
}

/// A modality a model has, marked when it rests on a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ShownModality {
    pub modality: Modality,
    pub guessed: bool,
}

/// An ability a model has, marked when it rests on a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ShownAbility {
    pub ability: Ability,
    pub guessed: bool,
}

/// A model's capabilities in display order: takes → gives · can.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Record)]
pub struct ShownCapabilities {
    pub takes: Vec<ShownModality>,
    pub gives: Vec<ShownModality>,
    pub can: Vec<ShownAbility>,
}

/// One correction a model's ⋯ menu offers, and whether the model has it now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct CapabilityToggle {
    pub capability: Capability,
    pub on: bool,
}
