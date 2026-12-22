//! Settings › Personalization: the profile, responses, templates, saved prompts, memory's switch, speech, and Model Tuning.

use roci_ai::prompts::personalization as prompts;
use roci_core::models::catalog as core_catalog;
use roci_core::models::tuning as core_tuning;
use roci_core::settings::personalization as core_p;

/// Settings › Personalization.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Personalization {
    pub name: String,
    pub about: String,
    pub length: ResponseLength,
    pub tone: ResponseTone,
    pub format: ResponseFormat,
    pub custom_instructions: String,
    pub templates: Vec<PromptTemplate>,
    pub saved_prompts: Vec<SavedPrompt>,
    pub memory_enabled: bool,
    pub vocabulary: Vec<VocabularyTerm>,
    pub recognition_boost: RecognitionBoost,
    /// The languages the user speaks, in the order chosen, then the others the chosen speech model takes.
    pub languages: Vec<SpokenLanguage>,
    /// What the chosen speech model does with these settings; nil while none is chosen.
    pub speech: Option<SpeechModelUse>,
}

impl From<roci_api::PersonalizationView> for Personalization {
    fn from(view: roci_api::PersonalizationView) -> Self {
        Self {
            name: view.name,
            about: view.about,
            length: view.length.into(),
            tone: view.tone.into(),
            format: view.format.into(),
            custom_instructions: view.custom_instructions,
            templates: view
                .templates
                .into_iter()
                .map(|t| PromptTemplate {
                    id: t.id.into(),
                    edited: t.edited,
                    text: t.text,
                    default_text: t.default_text,
                })
                .collect(),
            saved_prompts: view
                .saved_prompts
                .into_iter()
                .map(|p| SavedPrompt {
                    id: p.id,
                    name: p.name,
                    prompt: p.prompt,
                })
                .collect(),
            memory_enabled: view.memory_enabled,
            vocabulary: view
                .vocabulary
                .into_iter()
                .map(|v| VocabularyTerm {
                    term: v.term,
                    sounds_like: v.sounds_like,
                })
                .collect(),
            recognition_boost: view.recognition_boost.into(),
            languages: view
                .languages
                .into_iter()
                .map(|l| SpokenLanguage {
                    code: l.code,
                    spoken: l.spoken,
                    supported: l.supported,
                })
                .collect(),
            speech: view.speech.map(|s| SpeechModelUse {
                languages: s.languages.into(),
                terms: s.terms.into(),
                script: s.script.map(Into::into),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PromptTemplate {
    pub id: PromptTemplateId,
    pub edited: bool,
    /// The text in use: the user's, or the default for the current responses.
    pub text: String,
    pub default_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SavedPrompt {
    pub id: String,
    pub name: String,
    pub prompt: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct VocabularyTerm {
    pub term: String,
    pub sounds_like: Vec<String>,
}

/// A language in Languages You Speak (BCP 47, as the speech model spells it).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SpokenLanguage {
    pub code: String,
    pub spoken: bool,
    /// The chosen speech model takes it.
    pub supported: bool,
}

/// What a speech model does with the languages, the script and the vocabulary.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SpeechModelUse {
    pub languages: LanguagesUse,
    pub terms: TermsUse,
    /// The script in use, for a model that writes both.
    pub script: Option<SpeechScript>,
}

macro_rules! mirror_enum {
    ($name:ident, $core:path, [$($case:ident),+]) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
        pub enum $name { $($case),+ }

        impl From<$core> for $name {
            fn from(value: $core) -> Self {
                use $core as C;
                match value { $(C::$case => Self::$case),+ }
            }
        }

        impl From<$name> for $core {
            fn from(value: $name) -> Self {
                match value { $($name::$case => Self::$case),+ }
            }
        }
    };
}

mirror_enum!(ResponseLength, prompts::ResponseLength, [Brief, Balanced, Detailed]);
mirror_enum!(ResponseTone, prompts::ResponseTone, [Default, Direct, Friendly, Formal]);
mirror_enum!(ResponseFormat, prompts::ResponseFormat, [Prose, Auto, Structured]);
mirror_enum!(
    PromptTemplateId,
    prompts::PromptTemplateId,
    [ChatStyle, ChatTitles, SummaryRules]
);
mirror_enum!(RecognitionBoost, core_p::RecognitionBoost, [Off, Light, Normal, Strong]);
mirror_enum!(SpeechScript, core_p::SpeechScript, [Native, Mixed]);
mirror_enum!(TermsUse, core_catalog::TermsUse, [Boosted, Prompted, Corrected]);
mirror_enum!(LanguagesUse, roci_api::LanguagesUse, [Fixed, Detects, Needs, First]);
mirror_enum!(KvType, core_tuning::KvType, [F16, Q8_0, Q4_0]);
mirror_enum!(StyleChoice, core_tuning::StyleChoice, [Precise, Balanced, Creative]);
mirror_enum!(RepeatsChoice, core_tuning::RepeatsChoice, [Off, Light, Strong]);
mirror_enum!(
    SamplingKey,
    core_tuning::SamplingKey,
    [
        Temp,
        TopP,
        TopK,
        MinP,
        RepeatPenalty,
        PresencePenalty,
        FrequencyPenalty,
        DryMultiplier,
        RepeatLastN
    ]
);

/// One change to Personalization.
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum PersonalizationChange {
    SetName {
        name: String,
    },
    SetAbout {
        about: String,
    },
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
    /// nil id: a new prompt.
    SavePrompt {
        id: Option<String>,
        name: String,
        prompt: String,
    },
    DeletePrompt {
        id: String,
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
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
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

impl From<PersonalizationChange> for roci_api::PersonalizationChange {
    fn from(change: PersonalizationChange) -> Self {
        use PersonalizationChange as P;
        match change {
            P::SetName { name } => Self::SetName(name),
            P::SetAbout { about } => Self::SetAbout(about),
            P::SetLength { length } => Self::SetLength(length.into()),
            P::SetTone { tone } => Self::SetTone(tone.into()),
            P::SetFormat { format } => Self::SetFormat(format.into()),
            P::SetCustomInstructions { text } => Self::SetCustomInstructions(text),
            P::SetTemplate { id, text } => Self::SetTemplate { id: id.into(), text },
            P::SavePrompt { id, name, prompt } => Self::SavePrompt { id, name, prompt },
            P::DeletePrompt { id } => Self::DeletePrompt(id),
            P::SetMemoryEnabled { on } => Self::SetMemoryEnabled(on),
            P::SaveTerm {
                previous,
                term,
                sounds_like,
            } => Self::SaveTerm {
                previous,
                term,
                sounds_like,
            },
            P::DeleteTerm { term } => Self::DeleteTerm(term),
            P::SetRecognitionBoost { boost } => Self::SetRecognitionBoost(boost.into()),
            P::SetLanguageSpoken { code, spoken } => Self::SetLanguageSpoken { code, spoken },
            P::SetSpeechScript { script } => Self::SetSpeechScript(script.into()),
            P::Tune { model, change } => Self::Tune {
                model,
                change: change.into(),
            },
        }
    }
}

impl From<TuningChange> for roci_api::TuningChange {
    fn from(change: TuningChange) -> Self {
        use TuningChange as T;
        match change {
            T::Style { choice } => Self::Style(choice.into()),
            T::Repeats { choice } => Self::Repeats(choice.into()),
            T::ReplyTokens { tokens } => Self::ReplyTokens(tokens),
            T::ThinkingTokens { tokens } => Self::ThinkingTokens(tokens),
            T::ContextTokens { tokens } => Self::ContextTokens(tokens),
            T::MemorySaver { kind } => Self::MemorySaver(kind.into()),
            T::SpeedUp { on } => Self::SpeedUp(on),
            T::Sampling { key, value } => Self::Sampling { key: key.into(), value },
            T::Restore => Self::Restore,
        }
    }
}

/// Why a change wasn't saved.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum PersonalizationProblem {
    TooLong { max: u32 },
    EmptyTerm,
    TermTooLong { text: String, max: u32 },
    TooManySpellings { max: u32 },
    SpellingHasComma,
    TooManyTerms { max: u32 },
    DuplicateTerm { term: String },
    PromptNeedsNameAndText,
    TooManyPrompts { max: u32 },
}

impl From<roci_api::PersonalizationProblem> for PersonalizationProblem {
    fn from(problem: roci_api::PersonalizationProblem) -> Self {
        use roci_api::PersonalizationProblem as P;
        match problem {
            P::TooLong { max } => Self::TooLong { max },
            P::EmptyTerm => Self::EmptyTerm,
            P::TermTooLong { text, max } => Self::TermTooLong { text, max },
            P::TooManySpellings { max } => Self::TooManySpellings { max },
            P::SpellingHasComma => Self::SpellingHasComma,
            P::TooManyTerms { max } => Self::TooManyTerms { max },
            P::DuplicateTerm { term } => Self::DuplicateTerm { term },
            P::PromptNeedsNameAndText => Self::PromptNeedsNameAndText,
            P::TooManyPrompts { max } => Self::TooManyPrompts { max },
        }
    }
}

/// One chat model's options (unset: llama.cpp's own).
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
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

impl From<core_tuning::ModelTuning> for ModelTuning {
    fn from(t: core_tuning::ModelTuning) -> Self {
        Self {
            temp: t.temp,
            top_p: t.top_p,
            top_k: t.top_k,
            min_p: t.min_p,
            repeat_penalty: t.repeat_penalty,
            presence_penalty: t.presence_penalty,
            frequency_penalty: t.frequency_penalty,
            dry_multiplier: t.dry_multiplier,
            repeat_last_n: t.repeat_last_n,
            reply_tokens: t.n_predict,
            thinking_tokens: t.reasoning_budget,
            context_tokens: t.ctx_size,
            memory_saver: t.cache_type_k.map(Into::into),
            speed_up: t.spec_type.is_none(),
        }
    }
}

/// Model Tuning: the downloaded on-device chat models and the choices offered.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ModelTuningSettings {
    pub models: Vec<TuningModel>,
    pub reply_tokens_options: Vec<i64>,
    pub thinking_tokens_options: Vec<i64>,
    pub sampling: Vec<SamplingRange>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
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
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct SamplingRange {
    pub key: SamplingKey,
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

impl ModelTuningSettings {
    pub(crate) fn from_models(models: Vec<roci_api::TuningModelView>) -> Self {
        Self {
            models: models
                .into_iter()
                .map(|m| TuningModel {
                    sampling_values: core_tuning::SAMPLING_RANGES
                        .iter()
                        .map(|r| r.key.read(m.resolved))
                        .collect(),
                    tuned: m.saved != core_tuning::ModelTuning::default(),
                    id: m.id,
                    name: m.name,
                    maker: m.maker,
                    bytes: m.bytes,
                    quant: m.quant,
                    max_context: m.max_context,
                    drafts: m.drafts,
                    reasoning: m.reasoning,
                    saved: m.saved.into(),
                    resolved: m.resolved.into(),
                    style: m.style.map(Into::into),
                    repeats: m.repeats.map(Into::into),
                    context_options: m.context_options,
                })
                .collect(),
            reply_tokens_options: core_tuning::REPLY_TOKENS_OPTIONS.to_vec(),
            thinking_tokens_options: core_tuning::THINKING_TOKENS_OPTIONS.to_vec(),
            sampling: core_tuning::SAMPLING_RANGES
                .iter()
                .map(|r| SamplingRange {
                    key: r.key.into(),
                    min: r.min,
                    max: r.max,
                    step: r.step,
                })
                .collect(),
        }
    }
}
