//! Model spine: the jobs a model can do (as input→output modalities), and the name rules used when nothing else describes
//! a model.

use serde::{Deserialize, Serialize};

/// What goes in or comes out of a model; `vector` is an embedding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Modality {
    Text,
    Audio,
    Image,
    Video,
    Pdf,
    Vector,
}

impl Modality {
    /// Modalities the app reads from any fact source; others are dropped.
    pub const ALL: [Modality; 6] = [
        Modality::Text,
        Modality::Audio,
        Modality::Image,
        Modality::Video,
        Modality::Pdf,
        Modality::Vector,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Modality::Text => "text",
            Modality::Audio => "audio",
            Modality::Image => "image",
            Modality::Video => "video",
            Modality::Pdf => "pdf",
            Modality::Vector => "vector",
        }
    }

    /// The modality a source's word names, reading the source's own words as the app's (OpenRouter-style lists call PDF
    /// input `file`); None for a word the app doesn't know.
    pub fn from_word(word: &str) -> Option<Modality> {
        let word = MODALITY_ALIASES
            .iter()
            .find(|(alias, _)| *alias == word)
            .map_or(word, |(_, m)| m.as_str());
        Self::ALL.into_iter().find(|m| m.as_str() == word)
    }
}

/// A source's own word for a modality: OpenRouter-style lists call PDF input `file`.
const MODALITY_ALIASES: &[(&str, Modality)] = &[("file", Modality::Pdf)];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelJob {
    Chat,
    Transcribe,
    Speak,
    Image,
    Embed,
}

impl ModelJob {
    /// A model fits a job when it takes the job's input and gives the job's output.
    pub const fn shape(self) -> (Modality, Modality) {
        match self {
            ModelJob::Chat => (Modality::Text, Modality::Text),
            ModelJob::Transcribe => (Modality::Audio, Modality::Text),
            ModelJob::Speak => (Modality::Text, Modality::Audio),
            ModelJob::Image => (Modality::Text, Modality::Image),
            ModelJob::Embed => (Modality::Text, Modality::Vector),
        }
    }
}

/// One name rule: a model id that matches takes these modalities.
pub struct NameRule {
    matches: fn(&str) -> bool,
    pub input: &'static [Modality],
    pub output: &'static [Modality],
}

use Modality::{Audio, Image, Text, Vector};

/// `^nova-\d`: Deepgram's Nova speech models (Amazon's Nova chat models carry an org first).
fn is_nova(id: &str) -> bool {
    id.strip_prefix("nova-")
        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
}

fn contains_any(id: &str, words: &[&str]) -> bool {
    words.iter().any(|w| id.contains(w))
}

/// Last-resort description by model id (matched without case), first match wins; a model matching none is unknown.
pub const NAME_RULES: &[NameRule] = &[
    // /tts|text-to-speech/i
    NameRule {
        matches: |id| contains_any(id, &["tts", "text-to-speech"]),
        input: &[Text],
        output: &[Audio],
    },
    // /transcribe|whisper|parakeet|canary|moonshine|scribe|^nova-\d/i
    NameRule {
        matches: |id| {
            contains_any(
                id,
                &["transcribe", "whisper", "parakeet", "canary", "moonshine", "scribe"],
            ) || is_nova(id)
        },
        input: &[Audio],
        output: &[Text],
    },
    // /voxtral/i
    NameRule {
        matches: |id| id.contains("voxtral"),
        input: &[Text, Audio],
        output: &[Text],
    },
    // /embed/i
    NameRule {
        matches: |id| id.contains("embed"),
        input: &[Text],
        output: &[Vector],
    },
    // /image|imagen|dall-e/i
    NameRule {
        matches: |id| contains_any(id, &["image", "imagen", "dall-e"]),
        input: &[Text, Image],
        output: &[Image],
    },
];

/// The first name rule that matches the model id.
pub fn find_name_rule(model_id: &str) -> Option<&'static NameRule> {
    let id = model_id.to_lowercase();
    NAME_RULES.iter().find(|rule| (rule.matches)(&id))
}

/// What a model no source describes is taken to be.
pub const ASSUMED_INPUT: &[Modality] = &[Text];
pub const ASSUMED_OUTPUT: &[Modality] = &[Text];

/// A model a server you run passes on to its maker's cloud (Ollama's `gemma4:31b-cloud`) ends `-cloud` or `:cloud`:
/// paid, and listed in the catalog under its name without this ending.
pub fn strip_cloud_suffix(model_id: &str) -> &str {
    ["-cloud", ":cloud"]
        .iter()
        .find_map(|suffix| model_id.strip_suffix(suffix))
        .unwrap_or(model_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_rules_match_without_case_and_nova_only_at_the_start() {
        assert_eq!(find_name_rule("Gemini-TTS").unwrap().output, &[Audio]);
        assert_eq!(find_name_rule("nova-3").unwrap().input, &[Audio]);
        assert!(find_name_rule("amazon/nova-2-lite").is_none());
        assert!(find_name_rule("nova-lite").is_none());
    }

    #[test]
    fn a_source_word_is_read_as_the_apps() {
        assert_eq!(Modality::from_word("file"), Some(Modality::Pdf));
        assert_eq!(Modality::from_word("text"), Some(Modality::Text));
        assert_eq!(Modality::from_word("embedding"), None);
    }

    #[test]
    fn the_cloud_ending_comes_off() {
        assert_eq!(strip_cloud_suffix("gemma4:31b-cloud"), "gemma4:31b");
        assert_eq!(strip_cloud_suffix("x:cloud"), "x");
        assert_eq!(strip_cloud_suffix("cloudy"), "cloudy");
    }
}
