//! From the backend's capabilities types to the wire's, and back.

use roci_core::models::registry::capabilities;
use roci_core::models::registry::profile;
use roci_core::models::registry::spine;

use super::*;
use crate::*;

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

impl From<capabilities::Shown<spine::Modality>> for ShownModality {
    fn from(shown: capabilities::Shown<spine::Modality>) -> Self {
        Self {
            modality: shown.item.into(),
            guessed: shown.guessed,
        }
    }
}

impl From<capabilities::Shown<capabilities::Ability>> for ShownAbility {
    fn from(shown: capabilities::Shown<capabilities::Ability>) -> Self {
        Self {
            ability: shown.item.into(),
            guessed: shown.guessed,
        }
    }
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

impl From<capabilities::CapabilityToggle> for CapabilityToggle {
    fn from(toggle: capabilities::CapabilityToggle) -> Self {
        Self {
            capability: toggle.capability.into(),
            on: toggle.on,
        }
    }
}
