//! A model's modalities, profile and capabilities (takes → gives · can), and the corrections its ⋯ menu offers.

use roci_core::models::registry::{capabilities, profile, spine};

use super::convert_all;

/// What goes in or comes out of a model; `vector` is an embedding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Modality {
    Text,
    Audio,
    Image,
    Video,
    Pdf,
    Vector,
}

impl From<spine::Modality> for Modality {
    fn from(modality: spine::Modality) -> Self {
        match modality {
            spine::Modality::Text => Self::Text,
            spine::Modality::Audio => Self::Audio,
            spine::Modality::Image => Self::Image,
            spine::Modality::Video => Self::Video,
            spine::Modality::Pdf => Self::Pdf,
            spine::Modality::Vector => Self::Vector,
        }
    }
}

impl From<Modality> for spine::Modality {
    fn from(modality: Modality) -> Self {
        match modality {
            Modality::Text => Self::Text,
            Modality::Audio => Self::Audio,
            Modality::Image => Self::Image,
            Modality::Video => Self::Video,
            Modality::Pdf => Self::Pdf,
            Modality::Vector => Self::Vector,
        }
    }
}

/// What a model takes, gives and can do.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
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

impl From<profile::ModelProfile> for ModelProfile {
    fn from(profile: profile::ModelProfile) -> Self {
        Self {
            input: convert_all(profile.input),
            output: convert_all(profile.output),
            tools: profile.tools,
            reasoning: profile.reasoning,
            context_tokens: profile.context_tokens,
            known: profile.known,
            source_of: profile.source_of.into(),
            corrected_inputs: convert_all(profile.corrected_inputs),
            corrected_outputs: convert_all(profile.corrected_outputs),
        }
    }
}

/// Where each fact of a profile came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct FactSources {
    pub input: FactSource,
    pub output: FactSource,
    pub tools: FactSource,
    pub reasoning: FactSource,
    pub context_tokens: FactSource,
}

impl From<profile::FactSources> for FactSources {
    fn from(sources: profile::FactSources) -> Self {
        Self {
            input: sources.input.into(),
            output: sources.output.into(),
            tools: sources.tools.into(),
            reasoning: sources.reasoning.into(),
            context_tokens: sources.context_tokens.into(),
        }
    }
}

/// Where a fact came from; `similar_name`, `name_rule` and `default` are guesses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FactSource {
    User,
    Provider,
    Catalog,
    SimilarName,
    NameRule,
    Default,
}

impl From<profile::FactSource> for FactSource {
    fn from(source: profile::FactSource) -> Self {
        match source {
            profile::FactSource::User => Self::User,
            profile::FactSource::Provider => Self::Provider,
            profile::FactSource::Catalog => Self::Catalog,
            profile::FactSource::SimilarName => Self::SimilarName,
            profile::FactSource::NameRule => Self::NameRule,
            profile::FactSource::Default => Self::Default,
        }
    }
}

/// What a model can do beyond its modalities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Ability {
    Tools,
    Thinking,
}

impl From<capabilities::Ability> for Ability {
    fn from(ability: capabilities::Ability) -> Self {
        match ability {
            capabilities::Ability::Tools => Self::Tools,
            capabilities::Ability::Thinking => Self::Thinking,
        }
    }
}

impl From<Ability> for capabilities::Ability {
    fn from(ability: Ability) -> Self {
        match ability {
            Ability::Tools => Self::Tools,
            Ability::Thinking => Self::Thinking,
        }
    }
}

/// One capability: a modality the model takes or gives, or an ability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Capability {
    Takes { modality: Modality },
    Gives { modality: Modality },
    Can { ability: Ability },
}

impl From<capabilities::Capability> for Capability {
    fn from(capability: capabilities::Capability) -> Self {
        match capability {
            capabilities::Capability::Takes(modality) => Self::Takes {
                modality: modality.into(),
            },
            capabilities::Capability::Gives(modality) => Self::Gives {
                modality: modality.into(),
            },
            capabilities::Capability::Can(ability) => Self::Can {
                ability: ability.into(),
            },
        }
    }
}

impl From<Capability> for capabilities::Capability {
    fn from(capability: Capability) -> Self {
        match capability {
            Capability::Takes { modality } => Self::Takes(modality.into()),
            Capability::Gives { modality } => Self::Gives(modality.into()),
            Capability::Can { ability } => Self::Can(ability.into()),
        }
    }
}

/// A modality a model has, marked when it rests on a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ShownModality {
    pub modality: Modality,
    pub guessed: bool,
}

impl From<capabilities::Shown<spine::Modality>> for ShownModality {
    fn from(shown: capabilities::Shown<spine::Modality>) -> Self {
        Self {
            modality: shown.item.into(),
            guessed: shown.guessed,
        }
    }
}

/// An ability a model has, marked when it rests on a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ShownAbility {
    pub ability: Ability,
    pub guessed: bool,
}

impl From<capabilities::Shown<capabilities::Ability>> for ShownAbility {
    fn from(shown: capabilities::Shown<capabilities::Ability>) -> Self {
        Self {
            ability: shown.item.into(),
            guessed: shown.guessed,
        }
    }
}

/// A model's capabilities in display order: takes → gives · can.
#[derive(Debug, Clone, PartialEq, Eq, Default, uniffi::Record)]
pub struct ShownCapabilities {
    pub takes: Vec<ShownModality>,
    pub gives: Vec<ShownModality>,
    pub can: Vec<ShownAbility>,
}

impl From<capabilities::ShownCapabilities> for ShownCapabilities {
    fn from(shown: capabilities::ShownCapabilities) -> Self {
        Self {
            takes: convert_all(shown.takes),
            gives: convert_all(shown.gives),
            can: convert_all(shown.can),
        }
    }
}

/// One correction a model's ⋯ menu offers, and whether the model has it now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct CapabilityToggle {
    pub capability: Capability,
    pub on: bool,
}

impl From<capabilities::CapabilityToggle> for CapabilityToggle {
    fn from(toggle: capabilities::CapabilityToggle) -> Self {
        Self {
            capability: toggle.capability.into(),
            on: toggle.on,
        }
    }
}
