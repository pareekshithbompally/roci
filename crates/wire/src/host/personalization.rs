//! From the backend's personalization types to the wire's, and back.

use roci_ai::prompts::personalization as prompts;
use roci_core::models::catalog as core_catalog;
use roci_core::models::tuning as core_tuning;
use roci_core::settings::personalization as core_p;

use crate::*;

impl From<roci_api::PersonalizationView> for Personalization {
    fn from(view: roci_api::PersonalizationView) -> Self {
        Self {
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

/// The conversions both ways between a core enum and its twin here.
macro_rules! convert_enum {
    ($name:ident, $core:path, [$($case:ident),+]) => {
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

convert_enum!(ResponseLength, prompts::ResponseLength, [Brief, Balanced, Detailed]);

convert_enum!(ResponseTone, prompts::ResponseTone, [Default, Direct, Friendly, Formal]);

convert_enum!(ResponseFormat, prompts::ResponseFormat, [Prose, Auto, Structured]);

convert_enum!(
    PromptTemplateId,
    prompts::PromptTemplateId,
    [ChatStyle, ChatTitles, SummaryRules]
);

convert_enum!(RecognitionBoost, core_p::RecognitionBoost, [Off, Light, Normal, Strong]);

convert_enum!(SpeechScript, core_p::SpeechScript, [Native, Mixed]);

convert_enum!(TermsUse, core_catalog::TermsUse, [Boosted, Prompted, Corrected]);

convert_enum!(LanguagesUse, roci_api::LanguagesUse, [Fixed, Detects, Needs, First]);

convert_enum!(KvType, core_tuning::KvType, [F16, Q8_0, Q4_0]);

convert_enum!(StyleChoice, core_tuning::StyleChoice, [Precise, Balanced, Creative]);

convert_enum!(RepeatsChoice, core_tuning::RepeatsChoice, [Off, Light, Strong]);

convert_enum!(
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

impl From<PersonalizationChange> for roci_api::PersonalizationChange {
    fn from(change: PersonalizationChange) -> Self {
        use PersonalizationChange as P;
        match change {
            P::SetLength { length } => Self::SetLength(length.into()),
            P::SetTone { tone } => Self::SetTone(tone.into()),
            P::SetFormat { format } => Self::SetFormat(format.into()),
            P::SetCustomInstructions { text } => Self::SetCustomInstructions(text),
            P::SetTemplate { id, text } => Self::SetTemplate { id: id.into(), text },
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
        }
    }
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

impl ModelTuningSettings {
    pub fn from_models(models: Vec<roci_api::TuningModelView>) -> Self {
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
