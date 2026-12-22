//! Settings › Personalization: who the user is, prompts, memory, vocabulary, spoken languages and Model Tuning.

use std::collections::HashMap;

use serde_json::{Value, json};
use tokio::sync::broadcast::error::RecvError;

use roci_ai::prompts::get_prompt_template_default;
use roci_ai::prompts::personalization::{
    MemoryLine, PromptPersonalization, PromptTemplateId, PromptTemplates, ResponseFormat, ResponseLength,
    ResponsePreferences, ResponseTone, UserProfile,
};
use roci_ai::providers::audio::get_speech_profile;
use roci_core::events::Event;
use roci_core::models::catalog::{Kind, LocalModel, MODELS, TermsUse, find_model};
use roci_core::models::registry::SavedModel;
use roci_core::models::registry::defaults::is_apple_speech;
use roci_core::models::registry::keys::ModelRef;
use roci_core::models::registry::profile::read_profile;
use roci_core::models::registry::sources::ON_DEVICE_PROVIDER;
use roci_core::models::tuning::{
    KvType, ModelTuning, RepeatsChoice, SamplingKey, SpecType, StyleChoice, find_repeats, find_style,
    list_context_sizes, resolve_tuning, with_repeats, with_style,
};
use roci_core::settings::default_models::read_default_models;
use roci_core::settings::patch::Patch;
use roci_core::settings::personalization::{
    Personalization, RecognitionBoost, SavedPrompt, SpeechScript, VocabularyEntry, read_personalization,
};
use roci_core::settings::{SettingKey, read_settings, update_settings};
use roci_core::store::Store;
use roci_core::transcription::catalog::HEX_PROVIDER;
use roci_core::transcription::language::find_language_hint;

use crate::{ApiResult, Backend};

/// Field limits, in characters.
const NAME_MAX: usize = 60;
const ABOUT_MAX: usize = 1_000;
const INSTRUCTIONS_MAX: usize = 1_500;
const TEMPLATE_MAX: usize = 3_000;
const PROMPT_NAME_MAX: usize = 60;
const PROMPT_TEXT_MAX: usize = 4_000;
const PROMPTS_MAX: usize = 200;
const TERM_MAX: usize = 64;
const SPELLINGS_MAX: usize = 16;
const TERMS_MAX: usize = 500;

/// Settings › Personalization, as it shows.
#[derive(Debug, Clone, PartialEq)]
pub struct PersonalizationView {
    pub name: String,
    pub about: String,
    pub length: ResponseLength,
    pub tone: ResponseTone,
    pub format: ResponseFormat,
    pub custom_instructions: String,
    pub templates: Vec<TemplateView>,
    pub saved_prompts: Vec<SavedPrompt>,
    pub memory_enabled: bool,
    pub vocabulary: Vec<VocabularyEntry>,
    pub recognition_boost: RecognitionBoost,
    /// The languages the user speaks, in the order chosen, then the others the chosen speech model takes.
    pub languages: Vec<LanguageView>,
    /// What the chosen speech model does with these settings; None while none is chosen.
    pub speech: Option<SpeechModelView>,
}

/// A language in Languages You Speak (BCP 47, as the speech model spells it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageView {
    pub code: String,
    /// The user speaks it.
    pub spoken: bool,
    /// The chosen speech model takes it.
    pub supported: bool,
}

/// How a speech model uses the languages the user speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanguagesUse {
    /// It has one language, whatever is spoken.
    Fixed,
    /// It tells languages apart itself, even with none chosen.
    Detects,
    /// It tells the chosen ones apart, and needs at least one.
    Needs,
    /// It runs in one: the first chosen (Apple Speech skips those it can't do).
    First,
}

/// What a speech model does with the languages, the script and the vocabulary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeechModelView {
    pub languages: LanguagesUse,
    pub terms: TermsUse,
    /// The script in use, for a model that writes both.
    pub script: Option<SpeechScript>,
}

/// A prompt template: the text in use (the user's, or the default for the current responses), and whether it's edited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateView {
    pub id: PromptTemplateId,
    pub edited: bool,
    pub text: String,
    pub default_text: String,
}

/// One change to Personalization.
#[derive(Debug, Clone, PartialEq)]
pub enum PersonalizationChange {
    SetName(String),
    SetAbout(String),
    SetLength(ResponseLength),
    SetTone(ResponseTone),
    SetFormat(ResponseFormat),
    SetCustomInstructions(String),
    /// None or Roci's text: back to the default.
    SetTemplate {
        id: PromptTemplateId,
        text: Option<String>,
    },
    /// None id: a new prompt.
    SavePrompt {
        id: Option<String>,
        name: String,
        prompt: String,
    },
    DeletePrompt(String),
    SetMemoryEnabled(bool),
    /// `previous`: the term being edited; `sounds_like` as typed (commas between).
    SaveTerm {
        previous: Option<String>,
        term: String,
        sounds_like: String,
    },
    DeleteTerm(String),
    SetRecognitionBoost(RecognitionBoost),
    /// Adds a language after the others spoken, or removes it.
    SetLanguageSpoken {
        code: String,
        spoken: bool,
    },
    SetSpeechScript(SpeechScript),
    Tune {
        model: String,
        change: TuningChange,
    },
}

/// One change to a model's tuning.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TuningChange {
    Style(StyleChoice),
    Repeats(RepeatsChoice),
    ReplyTokens(i64),
    ThinkingTokens(i64),
    ContextTokens(i64),
    MemorySaver(KvType),
    SpeedUp(bool),
    /// None: back to its default.
    Sampling {
        key: SamplingKey,
        value: Option<f64>,
    },
    Restore,
}

/// Why a change wasn't saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PersonalizationProblem {
    TooLong {
        max: u32,
    },
    EmptyTerm,
    TermTooLong {
        text: String,
        max: u32,
    },
    TooManySpellings {
        max: u32,
    },
    /// Commas come between spellings, so one can't hold any.
    SpellingHasComma,
    TooManyTerms {
        max: u32,
    },
    DuplicateTerm {
        term: String,
    },
    PromptNeedsNameAndText,
    TooManyPrompts {
        max: u32,
    },
}

/// Model Tuning: each downloaded on-device chat model, with its settings and the choices offered.
#[derive(Debug, Clone, PartialEq)]
pub struct TuningModelView {
    pub id: String,
    pub name: String,
    pub maker: String,
    pub bytes: u64,
    pub quant: Option<String>,
    /// Its own longest context, tokens.
    pub max_context: Option<u64>,
    pub drafts: bool,
    pub reasoning: bool,
    /// What the user changed, and what it runs with.
    pub saved: ModelTuning,
    pub resolved: ModelTuning,
    /// None: Custom.
    pub style: Option<StyleChoice>,
    pub repeats: Option<RepeatsChoice>,
    pub context_options: Vec<i64>,
}

impl Backend {
    /// Settings › Personalization.
    pub async fn get_personalization(&self) -> ApiResult<PersonalizationView> {
        let settings = read_settings(self.store()).await?;
        let saved = read_personalization(&settings);
        let mut view = make_view(&saved);
        if let Some(model) = read_default_models(&settings).transcription {
            let (offered, speech) = self.describe_speech_model(&model, saved.read_speech_script()).await;
            view.languages = list_languages(&offered, &saved.spoken_languages);
            view.speech = Some(speech);
        }
        Ok(view)
    }

    /// The languages `model` offers, and what it does with the languages, the script and the vocabulary.
    async fn describe_speech_model(&self, model: &ModelRef, script: SpeechScript) -> (Vec<String>, SpeechModelView) {
        let plain = |languages, terms| SpeechModelView {
            languages,
            terms,
            script: None,
        };
        if is_apple_speech(Some(model)) {
            let status = self.get_apple_speech_status().await.ok();
            let offered = status.map(|s| s.languages).unwrap_or_default();
            return (offered, plain(LanguagesUse::First, TermsUse::Corrected));
        }
        if model.provider == HEX_PROVIDER {
            let hex = plain(LanguagesUse::First, TermsUse::Corrected);
            return (list_common_languages(), hex);
        }
        if let Ok(local) = find_model(&model.model)
            && model.provider == ON_DEVICE_PROVIDER
        {
            return (list_codes(local), describe_on_device_speech(local, script));
        }
        let terms = get_speech_profile(model).terms;
        (list_common_languages(), plain(LanguagesUse::Detects, terms))
    }

    /// Makes one change; a value the rules refuse comes back as its problem, and nothing is saved.
    pub async fn update_personalization(
        &self,
        change: PersonalizationChange,
    ) -> ApiResult<Option<PersonalizationProblem>> {
        // Built from the value read inside the write's transaction, so two quick edits never overwrite each other.
        let refused = std::sync::Arc::new(parking_lot::Mutex::new(None));
        let problem = refused.clone();
        let written = update_settings(self.store(), move |settings| {
            make_patches(&read_personalization(settings), change).map_err(|p| {
                *problem.lock() = Some(p);
                roci_core::Error::InvalidInput("refused".into())
            })
        })
        .await;
        if let Some(problem) = refused.lock().take() {
            return Ok(Some(problem));
        }
        written?;
        Ok(None)
    }

    /// Adds `heard` to what `name` sounds like in the vocabulary, or says why it can't.
    pub(crate) async fn remember_spelling(&self, heard: &str, name: &str) -> ApiResult<Option<PersonalizationProblem>> {
        if heard.contains(',') {
            return Ok(Some(PersonalizationProblem::SpellingHasComma));
        }
        self.update_personalization(PersonalizationChange::SaveTerm {
            previous: None,
            term: name.to_string(),
            sounds_like: heard.to_string(),
        })
        .await
    }

    /// Model Tuning: the downloaded on-device chat models.
    pub async fn get_model_tuning(&self) -> ApiResult<Vec<TuningModelView>> {
        let saved = read_personalization(&read_settings(self.store()).await?);
        let catalog = self.inner.models_dev.get_catalog();
        let models = self.inner.models.list_models().await?;
        Ok(models
            .into_iter()
            .filter(|m| m.kind == Kind::Chat && m.installed)
            .map(|m| {
                let own = ModelTuning::read(saved.model_tuning.get(m.id));
                let resolved = resolve_tuning(m.id, own);
                let profile = read_profile(&catalog, ON_DEVICE_PROVIDER, &SavedModel::new(m.id));
                TuningModelView {
                    id: m.id.to_string(),
                    name: m.name.to_string(),
                    maker: m.maker.to_string(),
                    bytes: m.bytes,
                    quant: m.quant.map(str::to_string),
                    max_context: m.context_tokens,
                    drafts: m.drafts,
                    reasoning: profile.reasoning,
                    style: find_style(own, resolved),
                    repeats: find_repeats(resolved),
                    context_options: list_context_sizes(
                        m.context_tokens.and_then(|t| i64::try_from(t).ok()).unwrap_or(32_768),
                    ),
                    saved: own,
                    resolved,
                }
            })
            .collect())
    }
}

/// The languages `spoken`, in the order chosen and as the model spells them, then the rest of `offered` (none: unknown).
fn list_languages(offered: &[String], spoken: &[String]) -> Vec<LanguageView> {
    let mut languages: Vec<LanguageView> = Vec::new();
    let chosen = spoken.iter().map(|code| {
        let known = find_language_hint(offered, code);
        LanguageView {
            supported: known.is_some() || offered.is_empty(),
            code: known.unwrap_or_else(|| code.clone()),
            spoken: true,
        }
    });
    let rest = offered.iter().map(|code| LanguageView {
        code: code.clone(),
        spoken: false,
        supported: true,
    });
    for language in chosen.chain(rest) {
        if !languages.iter().any(|listed| listed.code == language.code) {
            languages.push(language);
        }
    }
    languages
}

/// `spoken` with `code` added last or removed; the others keep the region they were saved with, however a model spells them.
fn change_spoken(spoken: &[String], code: String, on: bool) -> Vec<String> {
    let saved = find_language_hint(spoken, &code);
    let mut languages = spoken.to_vec();
    match saved {
        None if on => languages.push(code),
        Some(saved) if !on => languages.retain(|language| *language != saved),
        _ => {}
    }
    languages
}

/// An on-device speech model's use of the settings, from the catalog.
fn describe_on_device_speech(model: &LocalModel, script: SpeechScript) -> SpeechModelView {
    SpeechModelView {
        languages: if model.languages.len() == 1 {
            LanguagesUse::Fixed
        } else if model.detects_language {
            LanguagesUse::Detects
        } else {
            LanguagesUse::Needs
        },
        terms: model.speech.terms,
        script: model.speech.mixes_scripts.then_some(script),
    }
}

/// The languages offered for models that publish no list (providers' and Hex's): Whisper's, which they build on or match.
fn list_common_languages() -> Vec<String> {
    find_model("whisper-large-v3-turbo").map(list_codes).unwrap_or_default()
}

fn list_codes(model: &LocalModel) -> Vec<String> {
    model.languages.iter().map(|code| (*code).to_string()).collect()
}

fn make_view(saved: &Personalization) -> PersonalizationView {
    let responses = read_responses(saved);
    let templates = saved.templates.clone().unwrap_or_default();
    let template = |id: PromptTemplateId, text: &Option<String>| {
        let default_text = get_prompt_template_default(id, Some(&responses));
        TemplateView {
            id,
            edited: text.is_some(),
            text: text.clone().unwrap_or_else(|| default_text.clone()),
            default_text,
        }
    };
    let profile = saved.profile.clone().unwrap_or_default();
    PersonalizationView {
        name: profile.name.unwrap_or_default(),
        about: profile.about.unwrap_or_default(),
        length: responses.length.unwrap_or_default(),
        tone: responses.tone.unwrap_or_default(),
        format: responses.format.unwrap_or_default(),
        custom_instructions: saved.custom_instructions.clone().unwrap_or_default(),
        templates: vec![
            template(PromptTemplateId::ChatStyle, &templates.chat_style),
            template(PromptTemplateId::ChatTitles, &templates.chat_titles),
            template(PromptTemplateId::SummaryRules, &templates.summary_rules),
        ],
        saved_prompts: saved.saved_prompts.clone(),
        memory_enabled: saved.memory.enabled,
        vocabulary: saved.vocabulary.clone(),
        recognition_boost: saved.recognition_boost.unwrap_or(RecognitionBoost::Normal),
        languages: list_languages(&list_common_languages(), &saved.spoken_languages),
        speech: None,
    }
}

/// The saved setting as prompts state it (`memories`: the saved memories, for a chat while Memory is on).
pub(crate) fn make_prompt_personalization(
    saved: &Personalization,
    memories: Option<Vec<MemoryLine>>,
) -> PromptPersonalization {
    PromptPersonalization {
        terms: saved.vocabulary.iter().map(|entry| entry.term.clone()).collect(),
        profile: saved.profile.clone().map(|p| UserProfile {
            name: p.name,
            about: p.about,
        }),
        responses: Some(read_responses(saved)),
        custom_instructions: saved.custom_instructions.clone(),
        templates: saved.templates.clone().map(|t| PromptTemplates {
            chat_style: t.chat_style,
            chat_titles: t.chat_titles,
            summary_rules: t.summary_rules,
        }),
        memories,
    }
}

/// The saved responses as prompts read them (an unknown value is the default).
fn read_responses(saved: &Personalization) -> ResponsePreferences {
    let stored = saved.responses.clone().unwrap_or_default();
    fn read<T: serde::de::DeserializeOwned>(text: Option<String>) -> Option<T> {
        text.and_then(|t| serde_json::from_value(json!(t)).ok())
    }
    ResponsePreferences {
        length: read(stored.length),
        tone: read(stored.tone),
        format: read(stored.format),
    }
}

fn template_key(id: PromptTemplateId) -> &'static str {
    match id {
        PromptTemplateId::ChatStyle => "chatStyle",
        PromptTemplateId::ChatTitles => "chatTitles",
        PromptTemplateId::SummaryRules => "summaryRules",
    }
}

/// Text trimmed and within `max` characters.
fn check_text(text: &str, max: usize) -> Result<String, PersonalizationProblem> {
    let text = text.trim();
    if text.chars().count() > max {
        return Err(PersonalizationProblem::TooLong {
            max: u32::try_from(max).unwrap_or(u32::MAX),
        });
    }
    Ok(text.to_string())
}

/// `text` set at `path`, or removed when empty.
fn set_or_remove(path: &[&str], text: String) -> Patch {
    if text.is_empty() {
        Patch::remove_at(SettingKey::Personalization, path)
    } else {
        Patch::set_at(SettingKey::Personalization, path, text)
    }
}

fn make_patches(saved: &Personalization, change: PersonalizationChange) -> Result<Vec<Patch>, PersonalizationProblem> {
    use PersonalizationChange as C;
    let key = SettingKey::Personalization;
    Ok(match change {
        C::SetName(name) => vec![set_or_remove(&["profile", "name"], check_text(&name, NAME_MAX)?)],
        C::SetAbout(about) => vec![set_or_remove(&["profile", "about"], check_text(&about, ABOUT_MAX)?)],
        C::SetLength(v) => vec![Patch::set_at(key, &["responses", "length"], v)],
        C::SetTone(v) => vec![Patch::set_at(key, &["responses", "tone"], v)],
        C::SetFormat(v) => vec![Patch::set_at(key, &["responses", "format"], v)],
        C::SetCustomInstructions(text) => {
            vec![set_or_remove(
                &["customInstructions"],
                check_text(&text, INSTRUCTIONS_MAX)?,
            )]
        }
        C::SetTemplate { id, text } => {
            let default_text = get_prompt_template_default(id, Some(&read_responses(saved)));
            let text = match text {
                Some(text) => check_text(&text, TEMPLATE_MAX)?,
                None => String::new(),
            };
            // Roci's own text isn't saved: the template follows the default (and the responses) again.
            let text = if text == default_text.trim() {
                String::new()
            } else {
                text
            };
            vec![set_or_remove(&["templates", template_key(id)], text)]
        }
        C::SavePrompt { id, name, prompt } => {
            let name = check_text(&name, PROMPT_NAME_MAX)?;
            let prompt = check_text(&prompt, PROMPT_TEXT_MAX)?;
            if name.is_empty() || prompt.is_empty() {
                return Err(PersonalizationProblem::PromptNeedsNameAndText);
            }
            let mut prompts = saved.saved_prompts.clone();
            match id.and_then(|id| prompts.iter().position(|p| p.id == id)) {
                Some(i) => {
                    prompts[i].name = name;
                    prompts[i].prompt = prompt;
                }
                None if prompts.len() >= PROMPTS_MAX => {
                    return Err(PersonalizationProblem::TooManyPrompts {
                        max: PROMPTS_MAX as u32,
                    });
                }
                None => prompts.push(SavedPrompt {
                    id: roci_core::new_id(),
                    name,
                    prompt,
                }),
            }
            vec![Patch::set_at(key, &["savedPrompts"], prompts)]
        }
        C::DeletePrompt(id) => {
            let prompts: Vec<SavedPrompt> = saved.saved_prompts.iter().filter(|p| p.id != id).cloned().collect();
            vec![Patch::set_at(key, &["savedPrompts"], prompts)]
        }
        C::SetMemoryEnabled(on) => vec![Patch::set_at(key, &["memory", "enabled"], on)],
        C::SaveTerm {
            previous,
            term,
            sounds_like,
        } => vec![Patch::set_at(
            key,
            &["vocabulary"],
            save_term(&saved.vocabulary, previous.as_deref(), &term, &sounds_like)?,
        )],
        C::DeleteTerm(term) => {
            let kept: Vec<VocabularyEntry> = saved.vocabulary.iter().filter(|e| e.term != term).cloned().collect();
            vec![Patch::set_at(key, &["vocabulary"], kept)]
        }
        C::SetRecognitionBoost(boost) => vec![Patch::set_at(key, &["recognitionBoost"], boost)],
        C::SetLanguageSpoken { code, spoken } => vec![Patch::set_at(
            key,
            &["spokenLanguage"],
            change_spoken(&saved.spoken_languages, code, spoken),
        )],
        C::SetSpeechScript(script) => vec![Patch::set_at(key, &["speechScript"], script)],
        C::Tune { model, change } => {
            let own = ModelTuning::read(saved.model_tuning.get(&model));
            let tuned = apply_tuning(own, change);
            let value = serde_json::to_value(tuned).unwrap_or(Value::Null);
            if value.as_object().is_none_or(serde_json::Map::is_empty) {
                vec![Patch::remove_at(key, &["modelTuning", &model])]
            } else {
                vec![Patch::set_at(key, &["modelTuning", &model], value)]
            }
        }
    })
}

fn apply_tuning(own: ModelTuning, change: TuningChange) -> ModelTuning {
    match change {
        TuningChange::Style(choice) => with_style(own, choice),
        TuningChange::Repeats(choice) => with_repeats(own, choice),
        TuningChange::ReplyTokens(tokens) => ModelTuning {
            n_predict: Some(tokens),
            ..own
        },
        TuningChange::ThinkingTokens(tokens) => ModelTuning {
            reasoning_budget: Some(tokens),
            ..own
        },
        TuningChange::ContextTokens(tokens) => ModelTuning {
            ctx_size: Some(tokens),
            ..own
        },
        TuningChange::MemorySaver(kind) => ModelTuning {
            cache_type_k: Some(kind),
            cache_type_v: Some(kind),
            ..own
        },
        TuningChange::SpeedUp(on) => ModelTuning {
            spec_type: (!on).then_some(SpecType::None),
            ..own
        },
        TuningChange::Sampling { key, value } => key.write(own, value),
        TuningChange::Restore => ModelTuning::default(),
    }
}

/// The vocabulary with one term added or edited, by the old app's rules.
fn save_term(
    vocabulary: &[VocabularyEntry],
    previous: Option<&str>,
    term: &str,
    sounds_like: &str,
) -> Result<Vec<VocabularyEntry>, PersonalizationProblem> {
    let term = roci_core::collapse_spaces(term);
    if term.is_empty() {
        return Err(PersonalizationProblem::EmptyTerm);
    }
    if term.chars().count() > TERM_MAX {
        return Err(PersonalizationProblem::TermTooLong {
            text: term,
            max: TERM_MAX as u32,
        });
    }
    let mut spellings: Vec<String> = Vec::new();
    for spelling in sounds_like
        .split(',')
        .map(roci_core::collapse_spaces)
        .filter(|s| !s.is_empty())
    {
        if spelling.chars().count() > TERM_MAX {
            return Err(PersonalizationProblem::TermTooLong {
                text: spelling,
                max: TERM_MAX as u32,
            });
        }
        let same = |s: &String| s.to_lowercase() == spelling.to_lowercase();
        // Only the term itself is no spelling: one in another case is ("nemotron" is written Nemotron).
        if spelling != term && !spellings.iter().any(same) {
            spellings.push(spelling);
        }
    }
    if spellings.len() > SPELLINGS_MAX {
        return Err(PersonalizationProblem::TooManySpellings {
            max: SPELLINGS_MAX as u32,
        });
    }
    let mut list = vocabulary.to_vec();
    let lower = term.to_lowercase();
    let existing = list.iter().position(|e| e.term.to_lowercase() == lower);
    match previous.and_then(|p| list.iter().position(|e| e.term == p)) {
        Some(at) => {
            if existing.is_some_and(|i| i != at) {
                return Err(PersonalizationProblem::DuplicateTerm { term });
            }
            list[at] = VocabularyEntry {
                term,
                sounds_like: spellings,
            };
        }
        None => match existing {
            Some(at) => {
                let mut merged = list[at].sounds_like.clone();
                for spelling in spellings {
                    if !merged.iter().any(|s| s.to_lowercase() == spelling.to_lowercase()) {
                        merged.push(spelling);
                    }
                }
                if merged.len() > SPELLINGS_MAX {
                    return Err(PersonalizationProblem::TooManySpellings {
                        max: SPELLINGS_MAX as u32,
                    });
                }
                list[at].sounds_like = merged;
            }
            None if list.len() >= TERMS_MAX => {
                return Err(PersonalizationProblem::TooManyTerms { max: TERMS_MAX as u32 });
            }
            None => list.push(VocabularyEntry {
                term,
                sounds_like: spellings,
            }),
        },
    }
    Ok(list)
}

/// Every catalog chat model's resolved tuning, by id: what the Mac's server loads each with.
pub(crate) fn make_server_tuning(saved: &Personalization) -> HashMap<String, HashMap<String, Value>> {
    MODELS
        .iter()
        .filter(|m| m.kind == Kind::Chat)
        .map(|m| {
            let own = ModelTuning::read(saved.model_tuning.get(m.id));
            (m.id.to_string(), resolve_tuning(m.id, own).to_options())
        })
        .collect()
}

/// Sends the vocabulary and its boost to speech recognition now and whenever Personalization changes.
pub(crate) fn follow_vocabulary(store: &Store) {
    let mut events = store.events().subscribe_events();
    let store = store.clone();
    tokio::spawn(async move {
        loop {
            if let Ok(settings) = read_settings(&store).await {
                let saved = read_personalization(&settings);
                roci_core::transcription::set_vocabulary(
                    saved.vocabulary,
                    saved.recognition_boost.unwrap_or(RecognitionBoost::Normal),
                );
            }
            loop {
                match events.recv().await {
                    Ok(Event::SettingChanged {
                        key: SettingKey::Personalization,
                    })
                    | Err(RecvError::Lagged(_)) => break,
                    Ok(_) => {}
                    Err(RecvError::Closed) => return,
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use roci_core::transcription::vocabulary::{VocabularySlot, list_terms};

    use super::*;
    use crate::testing::{eventually, start_test_backend};

    // T1: vocabulary rules: spellings cleaned, a repeat merges, an edit can't take another term's name, limits hold.
    #[test]
    fn vocabulary_follows_the_old_rules() {
        let one = save_term(
            &[],
            None,
            "  Context7 ",
            "contact seven, Contact Seven,Context7,context7,  ",
        )
        .unwrap();
        assert_eq!(one[0].term, "Context7");
        assert_eq!(one[0].sounds_like, ["contact seven", "context7"]);
        let merged = save_term(&one, None, "context7", "contact7").unwrap();
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].sounds_like, ["contact seven", "context7", "contact7"]);
        let two = save_term(&merged, None, "Roci", "").unwrap();
        assert_eq!(
            save_term(&two, Some("Roci"), "Context7", ""),
            Err(PersonalizationProblem::DuplicateTerm {
                term: "Context7".into()
            })
        );
        assert_eq!(save_term(&[], None, " ", ""), Err(PersonalizationProblem::EmptyTerm));
    }

    // T2: a template saved as Roci's own text isn't kept (it follows the default again).
    #[test]
    fn a_template_equal_to_the_default_is_removed() {
        let saved = Personalization::default();
        let default_text = get_prompt_template_default(PromptTemplateId::ChatTitles, Some(&read_responses(&saved)));
        let patches = make_patches(
            &saved,
            PersonalizationChange::SetTemplate {
                id: PromptTemplateId::ChatTitles,
                text: Some(default_text),
            },
        )
        .unwrap();
        assert_eq!(
            patches,
            vec![Patch::remove_at(
                SettingKey::Personalization,
                &["templates", "chatTitles"]
            )]
        );
    }

    // A language is shown as the model spells it, and one it doesn't take stays listed so it can be unticked.
    #[test]
    fn spoken_languages_come_first_in_the_models_spelling() {
        let offered = ["en-US".to_string(), "hi-IN".to_string()];
        let spoken = ["te".to_string(), "hi".to_string(), "hi-IN".to_string()];
        let shown: Vec<(String, bool, bool)> = list_languages(&offered, &spoken)
            .into_iter()
            .map(|l| (l.code, l.spoken, l.supported))
            .collect();
        assert_eq!(
            shown,
            [
                ("te".into(), true, false),
                ("hi-IN".into(), true, true),
                ("en-US".into(), false, true),
            ]
        );
    }

    #[test]
    fn a_language_is_added_last_and_removed_by_any_models_spelling() {
        let spoken = ["en-IN".to_string()];
        let both = change_spoken(&spoken, "te".into(), true);
        assert_eq!(both, ["en-IN", "te"]);
        assert_eq!(change_spoken(&both, "en".into(), false), ["te"]);
    }

    // T3: each change patches only its own path of `personalization`, so the rest of it is kept.
    #[test]
    fn each_change_patches_only_its_path() {
        let saved = Personalization {
            saved_prompts: vec![SavedPrompt {
                id: "p1".into(),
                name: "Recap".into(),
                prompt: "Recap this.".into(),
            }],
            vocabulary: vec![VocabularyEntry {
                term: "Roci".into(),
                sounds_like: vec!["rocky".into()],
            }],
            ..Personalization::default()
        };
        use PersonalizationChange as C;
        let cases: Vec<(C, &str)> = vec![
            (C::SetName("Ana".into()), "profile.name"),
            (C::SetAbout(String::new()), "profile.about"),
            (C::SetLength(ResponseLength::Brief), "responses.length"),
            (C::SetCustomInstructions("Be short.".into()), "customInstructions"),
            (
                C::SetTemplate {
                    id: PromptTemplateId::ChatStyle,
                    text: Some("Plain.".into()),
                },
                "templates.chatStyle",
            ),
            (
                C::SavePrompt {
                    id: None,
                    name: "Todo".into(),
                    prompt: "List todos.".into(),
                },
                "savedPrompts",
            ),
            (C::DeletePrompt("p1".into()), "savedPrompts"),
            (C::SetMemoryEnabled(false), "memory.enabled"),
            (
                C::SaveTerm {
                    previous: None,
                    term: "Ottobit".into(),
                    sounds_like: String::new(),
                },
                "vocabulary",
            ),
            (C::DeleteTerm("Roci".into()), "vocabulary"),
            (C::SetRecognitionBoost(RecognitionBoost::Strong), "recognitionBoost"),
            (
                C::SetLanguageSpoken {
                    code: "hi".into(),
                    spoken: true,
                },
                "spokenLanguage",
            ),
            (C::SetSpeechScript(SpeechScript::Native), "speechScript"),
            (
                C::Tune {
                    model: "gemma-4-e2b".into(),
                    change: TuningChange::ReplyTokens(512),
                },
                "modelTuning.gemma-4-e2b",
            ),
        ];
        for (change, expected) in cases {
            let label = format!("{change:?}");
            let patches = make_patches(&saved, change).unwrap();
            let written: Vec<(SettingKey, String)> = patches.iter().map(|p| (p.key, p.path.join("."))).collect();
            assert_eq!(
                written,
                [(SettingKey::Personalization, expected.to_string())],
                "{label}"
            );
        }
    }

    // T4: a saved term, at the chosen boost, reaches what speech recognition runs with.
    #[tokio::test]
    async fn a_saved_term_reaches_speech_recognition() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_test_backend(dir.path()).await;
        let save = PersonalizationChange::SaveTerm {
            previous: None,
            term: "Ottobit".into(),
            sounds_like: "otto bit".into(),
        };
        assert_eq!(backend.update_personalization(save).await.unwrap(), None);
        // The vocabulary is process-wide and every test backend sends its own, so ours is sent again until it holds.
        let mut held = false;
        for (boost, strength) in [(RecognitionBoost::Strong, 4.0), (RecognitionBoost::Light, 2.0)]
            .into_iter()
            .cycle()
            .take(20)
        {
            let change = PersonalizationChange::SetRecognitionBoost(boost);
            assert_eq!(backend.update_personalization(change).await.unwrap(), None);
            held = eventually(|| {
                let run = VocabularySlot::Bias.add_vocabulary(Default::default(), &list_terms(&[]));
                run.vocabulary == ["Ottobit"] && run.vocabulary_boost == Some(strength)
            })
            .await;
            if held {
                break;
            }
        }
        assert!(held, "the saved term never reached speech recognition");
    }

    // T5: a tuning change resolves into the options the on-device engine loads the model with; Restore goes back.
    #[tokio::test]
    async fn a_tuning_change_reaches_the_engines_options() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_test_backend(dir.path()).await;
        let model = MODELS.iter().find(|m| m.kind == Kind::Chat).unwrap().id;
        let engine_options = || async {
            let saved = read_personalization(&read_settings(backend.store()).await.unwrap());
            make_server_tuning(&saved).remove(model).unwrap()
        };
        let before = engine_options().await;
        let tune = |change| PersonalizationChange::Tune {
            model: model.to_string(),
            change,
        };
        for change in [TuningChange::ReplyTokens(777), TuningChange::ContextTokens(16_384)] {
            assert_eq!(backend.update_personalization(tune(change)).await.unwrap(), None);
        }
        let tuned = engine_options().await;
        assert_eq!(tuned.get("n-predict"), Some(&json!(777)));
        assert_eq!(tuned.get("ctx-size"), Some(&json!(16_384)));
        assert_eq!(
            backend
                .update_personalization(tune(TuningChange::Restore))
                .await
                .unwrap(),
            None
        );
        assert_eq!(engine_options().await, before);
    }
}
