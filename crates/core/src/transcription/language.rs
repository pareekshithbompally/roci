//! What each speech engine is told about the language: the one rule from the languages the user speaks to a run's options.

use std::collections::BTreeSet;
use std::sync::Arc;

use super::apple::{AppleSpeech, get_apple_speech_status};
use crate::models::LANGUAGE;
use crate::models::catalog::LocalModel;
use crate::settings::personalization::SpeechScript;
use crate::{Error, Recovery, Result};

/// A run's language, or the ones to tell apart, and how the words are written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SpeechLanguage {
    /// The language the engine is told; None: it tells by itself.
    pub language: Option<String>,
    /// With none told, the only ones the audio may be in; empty: any the model knows.
    pub candidates: Vec<String>,
    pub script: SpeechScript,
}

impl SpeechLanguage {
    pub fn told(language: impl Into<String>) -> Self {
        Self {
            language: Some(language.into()),
            ..Self::default()
        }
    }

    /// Whether the audio may change language, so it goes in short parts, each told apart on its own.
    pub fn is_mixed(&self) -> bool {
        self.candidates.len() > 1
    }

    /// Every language the audio may be in; empty: not known.
    pub(super) fn list_expected(&self) -> Vec<String> {
        match &self.language {
            Some(language) => vec![language.clone()],
            None => self.candidates.clone(),
        }
    }
}

/// `language` as a model advertises it: itself, else its base language or that language's first locale (`en-IN` → `en` or `en-US`).
pub fn find_language_hint<T: AsRef<str>>(advertised: &[T], language: &str) -> Option<String> {
    let codes = || advertised.iter().map(|code| code.as_ref());
    let base = get_base_language(language);
    codes()
        .find(|code| *code == language)
        .or_else(|| codes().find(|code| get_base_language(code) == base))
        .map(str::to_string)
}

/// A language in Languages You Speak, as a speech model spells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageView {
    pub code: String,
    /// The user speaks it.
    pub spoken: bool,
    /// The speech model listed for takes it.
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

impl LanguagesUse {
    /// Whether a model that uses them so can start with `languages`.
    pub fn is_told(self, languages: &[LanguageView]) -> bool {
        matches!(self, Self::Fixed | Self::Detects) || languages.iter().any(|l| l.spoken && l.supported)
    }
}

/// How on-device `model` uses the languages spoken.
pub fn find_languages_use(model: &LocalModel) -> LanguagesUse {
    match model.languages {
        [_] => LanguagesUse::Fixed,
        _ if model.detects_language => LanguagesUse::Detects,
        _ => LanguagesUse::Needs,
    }
}

/// The languages `spoken`, in the order chosen and as the model spells them, then the rest of `offered` (none: unknown).
pub fn list_languages<T: AsRef<str>>(offered: &[T], spoken: &[String]) -> Vec<LanguageView> {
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
        code: code.as_ref().to_string(),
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
pub fn change_spoken(spoken: &[String], code: String, on: bool) -> Vec<String> {
    let saved = find_language_hint(spoken, &code);
    let mut languages = spoken.to_vec();
    match saved {
        None if on => languages.push(code),
        Some(saved) if !on => languages.retain(|language| *language != saved),
        _ => {}
    }
    languages
}

/// A language without its region (`en-IN` → `en`), as Hex and the providers take it.
pub(super) fn get_base_language(language: &str) -> &str {
    language.split('-').next().unwrap_or(language)
}

/// `codes` without their regions, each language once, in alphabetical order.
pub fn list_base_languages(codes: &[String]) -> Vec<&str> {
    let languages: BTreeSet<&str> = codes.iter().map(|code| get_base_language(code)).collect();
    languages.into_iter().collect()
}

/// The first of `codes` when they are all one language (`en-US` and `en-GB`).
fn find_only_language<T: AsRef<str>>(codes: &[T]) -> Option<&str> {
    let first = codes.first()?.as_ref();
    let same = |code: &T| get_base_language(code.as_ref()) == get_base_language(first);
    codes.iter().all(same).then_some(first)
}

/// What on-device `model` is told for the languages `spoken`; `SetupRequired` when it can't run without one of its own.
pub fn choose_on_device_language(
    model: &LocalModel,
    spoken: &[String],
    script: SpeechScript,
) -> Result<SpeechLanguage> {
    let mut taken: Vec<String> = Vec::new();
    for code in spoken
        .iter()
        .filter_map(|code| find_language_hint(model.languages, code))
    {
        if !taken.contains(&code) {
            taken.push(code);
        }
    }
    let chosen = match (taken.as_slice(), model.languages) {
        (codes, _) if let Some(language) = find_only_language(codes) => SpeechLanguage::told(language),
        ([_, _, ..], _) if model.detects_language || model.speech.detects_among => SpeechLanguage {
            candidates: taken.clone(),
            ..SpeechLanguage::default()
        },
        ([first, ..], _) => SpeechLanguage::told(first),
        ([], _) if model.detects_language => SpeechLanguage::default(),
        ([], [only]) => SpeechLanguage::told(*only),
        ([], _) => {
            return Err(Error::setup_required(
                Recovery::ChooseLanguages,
                format!(
                    "{} needs to know the languages you speak. Choose them in Settings › Personalization › Speech & Vocabulary.",
                    model.name
                ),
            ));
        }
    };
    Ok(SpeechLanguage {
        script: if model.speech.mixes_scripts {
            script
        } else {
            SpeechScript::Native
        },
        ..chosen
    })
}

/// What a provider's model is told: the one language spoken, else each of them to tell apart.
pub(super) fn choose_cloud_language(spoken: &[String]) -> SpeechLanguage {
    if let Some(language) = find_only_language(spoken) {
        return SpeechLanguage::told(get_base_language(language));
    }
    let mut candidates: Vec<String> = Vec::new();
    for code in spoken.iter().map(|code| get_base_language(code)) {
        if !candidates.iter().any(|known| known == code) {
            candidates.push(code.to_string());
        }
    }
    SpeechLanguage {
        candidates,
        ..SpeechLanguage::default()
    }
}

/// What Hex is told: the first language spoken (its API takes one), else its own default.
pub(super) fn choose_hex_language(spoken: &[String]) -> SpeechLanguage {
    spoken
        .first()
        .map(|language| SpeechLanguage::told(get_base_language(language)))
        .unwrap_or_default()
}

/// The one language Apple speech runs in, as the user saved it: the first spoken one it takes, or the device's, else English.
pub async fn choose_apple_language(speech: Option<&Arc<dyn AppleSpeech>>, spoken: &[String]) -> String {
    if let [only] = spoken {
        return only.clone();
    }
    let device = [read_device_language()];
    let (wanted, otherwise) = match spoken.first() {
        Some(first) => (spoken, first.as_str()),
        None => (&device[..], LANGUAGE),
    };
    let taken = get_apple_speech_status(speech, &wanted[0])
        .await
        .map(|status| status.languages)
        .unwrap_or_default();
    wanted
        .iter()
        .find(|language| find_language_hint(&taken, language).is_some())
        .map_or_else(|| otherwise.to_string(), Clone::clone)
}

/// This device's first language (BCP 47).
fn read_device_language() -> String {
    objc2_foundation::NSLocale::preferredLanguages()
        .firstObject()
        .map_or_else(|| LANGUAGE.to_string(), |language| language.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::catalog::find_model;

    fn choose(model: &str, spoken: &[&str]) -> Result<SpeechLanguage> {
        let spoken: Vec<String> = spoken.iter().map(|s| (*s).to_string()).collect();
        choose_on_device_language(find_model(model).unwrap(), &spoken, SpeechScript::Mixed)
    }

    #[test]
    fn a_language_is_spelled_as_the_model_lists_it() {
        assert_eq!(find_language_hint(&["de-DE", "en-US"], "en-IN"), Some("en-US".into()));
        assert_eq!(find_language_hint(&["en-US", "en-GB"], "en-GB"), Some("en-GB".into()));
        assert_eq!(find_language_hint(&["en", "hi"], "hi-IN"), Some("hi".into()));
        assert_eq!(find_language_hint(&["de-DE", "en-US"], "ja"), None);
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
    fn a_model_that_needs_a_language_is_told_only_by_one_it_takes() {
        let list = |spoken: &str| list_languages(&["en", "hi"], &[spoken.to_string()]);
        assert!(LanguagesUse::Needs.is_told(&list("hi-IN")));
        assert!(!LanguagesUse::Needs.is_told(&list("ja")));
        assert!(LanguagesUse::Detects.is_told(&list("ja")));
        assert_eq!(
            ["parakeet-unified-en", "whisper-small", "indic-transcribe-flex"]
                .map(|id| find_languages_use(find_model(id).unwrap())),
            [LanguagesUse::Fixed, LanguagesUse::Detects, LanguagesUse::Needs]
        );
    }

    #[test]
    fn indic_is_told_one_language_tells_several_apart_and_never_assumes_english() {
        assert_eq!(
            choose("indic-transcribe-flex", &["te-IN"]).unwrap().language.as_deref(),
            Some("te")
        );
        let mixed = choose("indic-transcribe-flex", &["hi", "te", "en"]).unwrap();
        assert_eq!((mixed.language.as_deref(), mixed.script), (None, SpeechScript::Mixed));
        assert_eq!(mixed.candidates, ["hi", "te", "en"]);
        for none_it_takes in [&[][..], &["ja"][..]] {
            let error = choose("indic-transcribe-flex", none_it_takes).unwrap_err();
            assert!(matches!(
                error,
                Error::SetupRequired {
                    recovery: Recovery::ChooseLanguages,
                    ..
                }
            ));
        }
    }

    #[test]
    fn a_one_language_model_runs_its_own_and_a_detecting_one_runs_untold() {
        assert_eq!(
            choose("parakeet-unified-en", &["te"]).unwrap(),
            SpeechLanguage::told("en")
        );
        assert_eq!(choose("parakeet-unified-en", &[]).unwrap(), SpeechLanguage::told("en"));
        assert_eq!(choose("whisper-small", &[]).unwrap(), SpeechLanguage::default());
        assert_eq!(
            choose("nemotron-3.5-asr", &["hi", "en"]).unwrap().candidates,
            ["hi-IN", "en-US"]
        );
    }

    #[test]
    fn a_provider_is_told_every_language_spoken_once() {
        let spoken = ["en-IN".to_string(), "te".to_string()];
        assert_eq!(choose_cloud_language(&spoken[..1]), SpeechLanguage::told("en"));
        let mixed = choose_cloud_language(&["en-IN", "te", "en-US"].map(String::from));
        assert_eq!(mixed.list_expected(), ["en", "te"]);
        assert_eq!(choose_cloud_language(&[]), SpeechLanguage::default());
        let two_regions = ["en-US".to_string(), "en-GB".to_string()];
        assert_eq!(choose_cloud_language(&two_regions), SpeechLanguage::told("en"));
        assert_eq!(choose_hex_language(&spoken), SpeechLanguage::told("en"));
    }
}
