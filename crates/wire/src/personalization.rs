//! Settings › Personalization: the profile, responses, templates, memory's switch, speech, and Model Tuning.

use serde::{Deserialize, Serialize};

/// Settings › Personalization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct Personalization {
    pub length: ResponseLength,
    pub tone: ResponseTone,
    pub format: ResponseFormat,
    pub custom_instructions: String,
    pub templates: Vec<PromptTemplate>,
    pub memory_enabled: bool,
    pub vocabulary: Vec<VocabularyTerm>,
    pub recognition_boost: RecognitionBoost,
    /// The languages the user speaks, in the order chosen, then the others the chosen speech model takes.
    pub languages: Vec<SpokenLanguage>,
    /// What the chosen speech model does with these settings; nil while none is chosen.
    pub speech: Option<SpeechModelUse>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct PromptTemplate {
    pub id: PromptTemplateId,
    pub edited: bool,
    /// The text in use: the user's, or the default for the current responses.
    pub text: String,
    pub default_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct VocabularyTerm {
    pub term: String,
    pub sounds_like: Vec<String>,
}

/// A language in Languages You Speak (BCP 47, as the speech model spells it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct SpokenLanguage {
    pub code: String,
    pub spoken: bool,
    /// The speech model listed for takes it.
    pub supported: bool,
}

/// What a speech model does with the languages, the script and the vocabulary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct SpeechModelUse {
    pub languages: LanguagesUse,
    pub terms: TermsUse,
    /// The script in use, for a model that writes both.
    pub script: Option<SpeechScript>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ResponseLength {
    Brief,
    Balanced,
    Detailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ResponseTone {
    Default,
    Direct,
    Friendly,
    Formal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ResponseFormat {
    Prose,
    Auto,
    Structured,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum PromptTemplateId {
    ChatStyle,
    ChatTitles,
    SummaryRules,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum RecognitionBoost {
    Off,
    Light,
    Normal,
    Strong,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum SpeechScript {
    Native,
    Mixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum TermsUse {
    Boosted,
    Prompted,
    Corrected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum LanguagesUse {
    Fixed,
    Detects,
    Needs,
    First,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum KvType {
    F16,
    Q8_0,
    Q4_0,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum StyleChoice {
    Precise,
    Balanced,
    Creative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum RepeatsChoice {
    Off,
    Light,
    Strong,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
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

/// One change to Personalization.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
pub enum PersonalizationChange {
    SetLength {
        length: ResponseLength,
    },
    SetTone {
        tone: ResponseTone,
    },
    SetFormat {
        format: ResponseFormat,
    },
    SetCustomInstructions {
        text: String,
    },
    /// nil or Roci's text: back to the default.
    SetTemplate {
        id: PromptTemplateId,
        text: Option<String>,
    },
    SetMemoryEnabled {
        on: bool,
    },
    /// `previous`: the term being edited; `sounds_like` as typed (commas between).
    SaveTerm {
        previous: Option<String>,
        term: String,
        sounds_like: String,
    },
    DeleteTerm {
        term: String,
    },
    SetRecognitionBoost {
        boost: RecognitionBoost,
    },
    /// Adds a language after the others spoken, or removes it.
    SetLanguageSpoken {
        code: String,
        spoken: bool,
    },
    SetSpeechScript {
        script: SpeechScript,
    },
    Tune {
        model: String,
        change: TuningChange,
    },
}

/// One change to a model's tuning.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, uniffi::Enum)]
pub enum TuningChange {
    Style {
        choice: StyleChoice,
    },
    Repeats {
        choice: RepeatsChoice,
    },
    ReplyTokens {
        tokens: i64,
    },
    ThinkingTokens {
        tokens: i64,
    },
    ContextTokens {
        tokens: i64,
    },
    MemorySaver {
        kind: KvType,
    },
    SpeedUp {
        on: bool,
    },
    /// nil: back to its default.
    Sampling {
        key: SamplingKey,
        value: Option<f64>,
    },
    Restore,
}

/// Why a change wasn't saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum PersonalizationProblem {
    TooLong { max: u32 },
    EmptyTerm,
    TermTooLong { text: String, max: u32 },
    TooManySpellings { max: u32 },
    SpellingHasComma,
    TooManyTerms { max: u32 },
    DuplicateTerm { term: String },
}

/// One chat model's options (unset: llama.cpp's own).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ModelTuning {
    pub temp: Option<f64>,
    pub top_p: Option<f64>,
    pub top_k: Option<f64>,
    pub min_p: Option<f64>,
    pub repeat_penalty: Option<f64>,
    pub presence_penalty: Option<f64>,
    pub frequency_penalty: Option<f64>,
    pub dry_multiplier: Option<f64>,
    pub repeat_last_n: Option<f64>,
    pub reply_tokens: Option<i64>,
    pub thinking_tokens: Option<i64>,
    pub context_tokens: Option<i64>,
    pub memory_saver: Option<KvType>,
    /// Speculative drafting on (unless the user turned it off).
    pub speed_up: bool,
}

/// Model Tuning: the downloaded on-device chat models and the choices offered.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ModelTuningSettings {
    pub models: Vec<TuningModel>,
    pub reply_tokens_options: Vec<i64>,
    pub thinking_tokens_options: Vec<i64>,
    pub sampling: Vec<SamplingRange>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct TuningModel {
    pub id: String,
    pub name: String,
    pub maker: String,
    pub bytes: u64,
    pub quant: Option<String>,
    pub max_context: Option<u64>,
    pub drafts: bool,
    pub reasoning: bool,
    pub saved: ModelTuning,
    pub resolved: ModelTuning,
    /// The values the Advanced sheet shows (resolved, else llama.cpp's own), in `sampling`'s order.
    pub sampling_values: Vec<f64>,
    /// nil: Custom.
    pub style: Option<StyleChoice>,
    pub repeats: Option<RepeatsChoice>,
    pub context_options: Vec<i64>,
    /// The user changed something (Restore Defaults is offered).
    pub tuned: bool,
}

/// An Advanced slider: its option and range.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct SamplingRange {
    pub key: SamplingKey,
    pub min: f64,
    pub max: f64,
    pub step: f64,
}
