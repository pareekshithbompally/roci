//! What a model takes, gives and can do, as every list shows it (takes → gives · can), and what the user can correct.

use serde::{Deserialize, Serialize};

use super::ModelOverrides;
use super::profile::{FactSource, ModelProfile};
use super::spine::Modality;
use crate::models::catalog::Kind;
use crate::models::status::ModelStatus;

/// What a model can do beyond its modalities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ability {
    Tools,
    Thinking,
}

/// One capability: a modality the model takes or gives, or an ability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Capability {
    Takes(Modality),
    Gives(Modality),
    Can(Ability),
}

/// A modality's direction: what a model takes in, or what it gives back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    Takes,
    Gives,
}

/// One item a model has, marked when it rests on a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Shown<T> {
    pub item: T,
    pub guessed: bool,
}

/// A model's capabilities in display order: takes → gives · can.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ShownCapabilities {
    pub takes: Vec<Shown<Modality>>,
    pub gives: Vec<Shown<Modality>>,
    pub can: Vec<Shown<Ability>>,
}

/// One correction a model's ⋯ menu offers, and whether the model has it now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CapabilityToggle {
    pub capability: Capability,
    pub on: bool,
}

/// The order a model's inputs are shown in.
const TAKES_ORDER: [Modality; 5] = [
    Modality::Text,
    Modality::Image,
    Modality::Audio,
    Modality::Video,
    Modality::Pdf,
];
/// The order a model's outputs are shown in.
const GIVES_ORDER: [Modality; 4] = [Modality::Text, Modality::Image, Modality::Audio, Modality::Vector];

/// A capability the user can correct: its key in a model's stored `overrides`, and how to read it.
struct Correction {
    capability: Capability,
    key: &'static str,
    read: fn(&ModelOverrides) -> Option<bool>,
}

/// Every correction, in the ⋯ menu's order: one table for the profile, the menu and saving.
const CORRECTIONS: [Correction; 8] = [
    Correction {
        capability: Capability::Takes(Modality::Image),
        key: "vision",
        read: |o| o.vision,
    },
    Correction {
        capability: Capability::Takes(Modality::Audio),
        key: "audio",
        read: |o| o.audio,
    },
    Correction {
        capability: Capability::Takes(Modality::Pdf),
        key: "pdf",
        read: |o| o.pdf,
    },
    Correction {
        capability: Capability::Gives(Modality::Text),
        key: "textOutput",
        read: |o| o.text_output,
    },
    Correction {
        capability: Capability::Gives(Modality::Image),
        key: "imageOutput",
        read: |o| o.image_output,
    },
    Correction {
        capability: Capability::Gives(Modality::Audio),
        key: "audioOutput",
        read: |o| o.audio_output,
    },
    Correction {
        capability: Capability::Can(Ability::Tools),
        key: "tools",
        read: |o| o.tools,
    },
    Correction {
        capability: Capability::Can(Ability::Thinking),
        key: "reasoning",
        read: |o| o.reasoning,
    },
];

/// The modality a capability names in `direction`, if it is one.
fn modality_in(capability: Capability, direction: Direction) -> Option<Modality> {
    match (capability, direction) {
        (Capability::Takes(modality), Direction::Takes) | (Capability::Gives(modality), Direction::Gives) => {
            Some(modality)
        }
        _ => None,
    }
}

/// The user's modality corrections in `direction`: each modality they set, and whether they turned it on.
pub(crate) fn list_modality_corrections(overrides: &ModelOverrides, direction: Direction) -> Vec<(Modality, bool)> {
    CORRECTIONS
        .iter()
        .filter_map(|c| Some((modality_in(c.capability, direction)?, (c.read)(overrides)?)))
        .collect()
}

/// The capability's key in a model's stored `overrides`; None for one the user can't correct (video input).
pub fn find_override_key(capability: Capability) -> Option<&'static str> {
    CORRECTIONS.iter().find(|c| c.capability == capability).map(|c| c.key)
}

/// Whether the profile has the capability.
fn has(profile: &ModelProfile, capability: Capability) -> bool {
    match capability {
        Capability::Takes(modality) => profile.input.contains(&modality),
        Capability::Gives(modality) => profile.output.contains(&modality),
        Capability::Can(Ability::Tools) => profile.tools,
        Capability::Can(Ability::Thinking) => profile.reasoning,
    }
}

/// The modalities of `order` the model has, each a guess when its source is one and the user didn't set it.
fn show_modalities(
    order: &[Modality],
    have: &[Modality],
    source: FactSource,
    corrected: &[Modality],
) -> Vec<Shown<Modality>> {
    order
        .iter()
        .filter(|m| have.contains(m))
        .map(|m| Shown {
            item: *m,
            guessed: source.is_guess() && !corrected.contains(m),
        })
        .collect()
}

/// The profile's capabilities as every list shows them; a model no source describes shows no modalities.
pub fn list_capabilities(profile: &ModelProfile) -> ShownCapabilities {
    let sources = profile.source_of;
    let (takes, gives) = if profile.known {
        (
            show_modalities(&TAKES_ORDER, &profile.input, sources.input, &profile.corrected_inputs),
            show_modalities(
                &GIVES_ORDER,
                &profile.output,
                sources.output,
                &profile.corrected_outputs,
            ),
        )
    } else {
        (Vec::new(), Vec::new())
    };
    let can = [
        (Ability::Tools, profile.tools, sources.tools),
        (Ability::Thinking, profile.reasoning, sources.reasoning),
    ]
    .into_iter()
    .filter(|(_, on, _)| *on)
    .map(|(item, _, source)| Shown {
        item,
        guessed: source.is_guess(),
    })
    .collect();
    ShownCapabilities { takes, gives, can }
}

/// The ⋯ menu's corrections for the profile, in order, each on when the model has it now.
pub fn list_corrections(profile: &ModelProfile) -> Vec<CapabilityToggle> {
    CORRECTIONS
        .iter()
        .map(|c| CapabilityToggle {
            capability: c.capability,
            on: has(profile, c.capability),
        })
        .collect()
}

/// Capabilities stated outright (an engine's kind), none a guess.
fn state(takes: &[Modality], gives: &[Modality], can: &[Ability]) -> ShownCapabilities {
    fn known<T>(item: T) -> Shown<T> {
        Shown { item, guessed: false }
    }
    ShownCapabilities {
        takes: takes.iter().copied().map(known).collect(),
        gives: gives.iter().copied().map(known).collect(),
        can: can.iter().copied().map(known).collect(),
    }
}

/// What a speech-to-text engine (Apple speech, Hex, an on-device speech model) takes and gives.
pub fn list_transcriber_capabilities() -> ShownCapabilities {
    state(&[Modality::Audio], &[Modality::Text], &[])
}

/// What an on-device catalog model takes, gives and can do, from its kind and the catalog's facts.
pub fn list_local_capabilities(model: &ModelStatus) -> ShownCapabilities {
    let sees = model.vision == Some(true);
    let calls_tools = model.tools == Some(true);
    match model.kind {
        Kind::Speech => list_transcriber_capabilities(),
        Kind::Voice => state(&[Modality::Text], &[Modality::Audio], &[]),
        Kind::Embedding => state(&[Modality::Text, Modality::Image], &[Modality::Vector], &[]),
        Kind::Reranker => state(&[Modality::Text], &[Modality::Text], &[]),
        Kind::Chat => state(
            if sees {
                &[Modality::Text, Modality::Image]
            } else {
                &[Modality::Text]
            },
            &[Modality::Text],
            if calls_tools { &[Ability::Tools] } else { &[] },
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::facts::Catalog;
    use crate::models::registry::SavedModel;
    use crate::models::registry::profile::read_profile;
    use Modality::*;

    fn shown<T>(item: T, guessed: bool) -> Shown<T> {
        Shown { item, guessed }
    }

    // T1: a voice model shows nothing of what it gives, or a guessed one isn't marked.
    #[test]
    fn a_voice_model_takes_text_and_gives_audio_as_a_guess_from_its_name() {
        let profile = read_profile(&Catalog::empty(), "openai", &SavedModel::new("gpt-4o-mini-tts"));
        let shown_capabilities = list_capabilities(&profile);
        assert_eq!(shown_capabilities.takes, vec![shown(Text, true)]);
        assert_eq!(shown_capabilities.gives, vec![shown(Audio, true)]);
        assert!(shown_capabilities.can.is_empty());
    }

    // T2: a declared output doesn't reach the profile, or shows as a guess.
    #[test]
    fn a_declared_output_is_the_users_and_a_declared_input_off_leaves() {
        let mut model = SavedModel::new("voxtral-mini-tts-latest");
        model.overrides = Some(ModelOverrides {
            audio: Some(false),
            audio_output: Some(true),
            ..Default::default()
        });
        let profile = read_profile(&Catalog::empty(), "mistral", &model);
        assert!(profile.output.contains(&Audio) && !profile.input.contains(&Audio));
        let shown_capabilities = list_capabilities(&profile);
        assert!(shown_capabilities.gives.contains(&shown(Audio, false)));
        let toggles = list_corrections(&profile);
        assert!(toggles.contains(&CapabilityToggle {
            capability: Capability::Gives(Audio),
            on: true
        }));
        assert_eq!(find_override_key(Capability::Gives(Audio)), Some("audioOutput"));
        assert_eq!(find_override_key(Capability::Takes(Video)), None);
    }
}
