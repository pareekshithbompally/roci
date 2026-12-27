//! The custom vocabulary: how each engine is given the terms, and the "sounds like" spellings written as their terms in every engine's text.

use std::sync::atomic::{AtomicU8, Ordering};

use parking_lot::Mutex;
use tokio::sync::broadcast::error::RecvError;
use transcribe_cpp::{Feature, Model, RunOptions};

use super::types::TranscriptResult;
use crate::collapse_spaces;
use crate::events::Event;
use crate::settings::keys::SettingKey;
use crate::settings::personalization::read_personalization;
use crate::settings::read_settings;
use crate::store::Store;

/// Most terms one run is biased toward, first in list order.
const MAX_BIASED_TERMS: usize = 64;

// The vocabulary and its boost are Settings' own types (one definition, `settings::personalization`).
pub use crate::settings::personalization::{RecognitionBoost, VocabularyEntry};

/// The log-probability bonus per term piece a run gives the terms (Normal is transcribe.cpp's own default).
fn to_nats(boost: RecognitionBoost) -> f32 {
    match boost {
        RecognitionBoost::Off => 0.0,
        RecognitionBoost::Light => 2.0,
        RecognitionBoost::Normal => 3.0,
        RecognitionBoost::Strong => 4.0,
    }
}

const BOOSTS: [RecognitionBoost; 4] = [
    RecognitionBoost::Off,
    RecognitionBoost::Light,
    RecognitionBoost::Normal,
    RecognitionBoost::Strong,
];

fn from_index(index: u8) -> RecognitionBoost {
    BOOSTS
        .get(usize::from(index))
        .copied()
        .unwrap_or(RecognitionBoost::Normal)
}

fn to_index(boost: RecognitionBoost) -> u8 {
    u8::try_from(BOOSTS.iter().position(|b| *b == boost).unwrap_or(2)).unwrap_or(2)
}

static SAVED: Mutex<Vec<VocabularyEntry>> = Mutex::new(Vec::new());
static BOOST: AtomicU8 = AtomicU8::new(2);

/// The vocabulary and boost runs read from now on.
pub fn apply_vocabulary(entries: Vec<VocabularyEntry>, boost: RecognitionBoost) {
    *SAVED.lock() = entries;
    BOOST.store(to_index(boost), Ordering::Relaxed);
}

/// Gives recognition the vocabulary saved in Personalization, now and on each change.
pub fn follow_vocabulary(store: &Store) {
    let mut events = store.events().subscribe_events();
    let store = store.clone();
    tokio::spawn(async move {
        loop {
            if let Ok(settings) = read_settings(&store).await {
                let saved = read_personalization(&settings);
                let boost = saved.recognition_boost.unwrap_or(RecognitionBoost::Normal);
                apply_vocabulary(saved.vocabulary, boost);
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

/// Most characters of terms a provider's transcription prompt carries (Whisper's holds 223 tokens).
const CLOUD_PROMPT_CHARS: usize = 500;

/// Whether a run is given the vocabulary: a part that only read it back is heard again without.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hints {
    Given,
    Withheld,
}

/// What a run may hear: the `names` of its own meeting, then the vocabulary, in list order; each once.
/// The first ones matter most: every engine takes as many as it holds.
pub fn list_terms(names: &[String]) -> Vec<String> {
    let mut terms: Vec<String> = Vec::new();
    for term in names.iter().chain(SAVED.lock().iter().map(|entry| &entry.term)) {
        let term = collapse_spaces(term);
        if !term.is_empty() && !terms.iter().any(|t| t.to_lowercase() == term.to_lowercase()) {
            terms.push(term);
        }
    }
    terms
}

/// The first of `terms` that a provider's model is given.
pub(super) fn cut_cloud_terms(mut terms: Vec<String>) -> Vec<String> {
    terms.truncate(count_prompt_terms(&terms, CLOUD_PROMPT_CHARS));
    terms
}

/// How a loaded model takes the vocabulary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VocabularySlot {
    /// Parakeet's phrase boosting over the terms.
    Bias,
    /// The context prompt (Whisper, Qwen3-ASR), bounded to this many characters.
    Prompt(usize),
    None,
}

impl VocabularySlot {
    pub fn of_model(model: &Model) -> Self {
        let architecture = model.arch();
        if architecture == "parakeet" && model.supports(Feature::Vocabulary) {
            return Self::Bias;
        }
        if !model.supports(Feature::ContextPrompt) {
            return Self::None;
        }
        find_prompt_chars(&architecture).map_or(Self::None, Self::Prompt)
    }

    /// `options` with `terms` added the way the model takes them (a bias only while the boost is on).
    pub fn add_vocabulary(self, options: RunOptions, terms: &[String]) -> RunOptions {
        match self {
            Self::Bias if read_boost() != RecognitionBoost::Off => match build_bias(terms, read_boost()) {
                Some((terms, strength)) => RunOptions {
                    vocabulary: terms,
                    vocabulary_boost: Some(strength),
                    ..options
                },
                None => options,
            },
            Self::Prompt(max_chars) => RunOptions {
                prompt: build_prompt(terms, max_chars),
                ..options
            },
            _ => options,
        }
    }
}

/// The recognition boost as set now.
fn read_boost() -> RecognitionBoost {
    from_index(BOOST.load(Ordering::Relaxed))
}

/// The terms a Parakeet run biases toward and how strongly; None while the list is empty.
fn build_bias(terms: &[String], boost: RecognitionBoost) -> Option<(Vec<String>, f32)> {
    let terms = &terms[..terms.len().min(MAX_BIASED_TERMS)];
    (!terms.is_empty()).then(|| (terms.to_vec(), to_nats(boost)))
}

/// `result` with its "sounds like" spellings written as their terms: its text, segments and words.
pub(super) fn respell_result(mut result: TranscriptResult) -> TranscriptResult {
    let entries = SAVED.lock().clone();
    if entries.iter().all(|entry| entry.sounds_like.is_empty()) {
        return result;
    }
    result.text = respell_with_entries(&result.text, &entries);
    for span in result.segments.iter_mut().chain(&mut result.words) {
        span.text = respell_with_entries(&span.text, &entries);
    }
    result
}

/// `text` with its "sounds like" spellings written as their terms.
pub(super) fn respell_text(text: &str) -> String {
    respell_with_entries(text, &SAVED.lock())
}

/// `heard` in `text` written as `name`, by the same rules, and how many times it wasn't already.
pub fn respell_name(text: &str, heard: &str, name: &str) -> (String, usize) {
    let heard = heard.trim();
    if heard.is_empty() {
        return (text.to_string(), 0);
    }
    let spellings = [(name, name), (heard, name)];
    // "Ada" corrected to "Ada Stone" leaves an "Ada Stone" as it is.
    let has_heard = respell_spellings(name, &spellings[1..]).1 > 0;
    respell_spellings(text, &spellings[usize::from(!has_heard)..])
}

/// Each spelling in `text` written as its term, longer spellings first.
fn respell_with_entries(text: &str, entries: &[VocabularyEntry]) -> String {
    let mut spellings: Vec<(&str, &str)> = entries
        .iter()
        .flat_map(|entry| {
            entry
                .sounds_like
                .iter()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(|s| (s, entry.term.as_str()))
        })
        .collect();
    spellings.sort_by_key(|(spelling, _)| std::cmp::Reverse(spelling.len()));
    respell_spellings(text, &spellings).0
}

/// Each `(spelling, term)` written as its term, whole words only and ASCII case ignored; how many changed.
fn respell_spellings(text: &str, spellings: &[(&str, &str)]) -> (String, usize) {
    let mut changed = 0;
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut word_before = false;
    while let Some(next) = rest.chars().next() {
        if let Some((length, term)) = (!word_before).then(|| find_spelling_at(rest, spellings)).flatten() {
            changed += usize::from(&rest[..length] != term);
            out.push_str(term);
            rest = &rest[length..];
            word_before = true;
            continue;
        }
        out.push(next);
        rest = &rest[next.len_utf8()..];
        word_before = is_word_character(next);
    }
    (out, changed)
}

/// Whether `character` is inside a word: Indic vowel signs and viramas are, though not all count as letters.
fn is_word_character(character: char) -> bool {
    let is_indic_sign = matches!(character, '\u{0900}'..='\u{0DFF}') && !matches!(character, '।' | '॥' | '॰');
    character.is_alphanumeric() || is_indic_sign
}

/// The first spelling `rest` starts with as a whole word: its length in bytes and its term.
fn find_spelling_at<'a>(rest: &str, spellings: &[(&str, &'a str)]) -> Option<(usize, &'a str)> {
    spellings.iter().find_map(|&(spelling, term)| {
        let head = rest.get(..spelling.len())?;
        let ends_word = rest[spelling.len()..]
            .chars()
            .next()
            .is_none_or(|after| !is_word_character(after));
        (head.eq_ignore_ascii_case(spelling) && ends_word).then_some((spelling.len(), term))
    })
}

/// How much of the vocabulary a context prompt carries, in characters; None for an architecture without one.
fn find_prompt_chars(architecture: &str) -> Option<usize> {
    match architecture {
        "whisper" => Some(500),
        "qwen3_asr" => Some(1_000),
        _ => None,
    }
}

/// The first terms in list order that fit `max_chars`, comma-separated.
fn build_prompt(terms: &[String], max_chars: usize) -> Option<String> {
    let terms = &terms[..count_prompt_terms(terms, max_chars)];
    (!terms.is_empty()).then(|| terms.join(", "))
}

/// How many of the first terms fit `max_chars` joined by ", ".
fn count_prompt_terms(terms: &[String], max_chars: usize) -> usize {
    let mut chars = 0;
    for (index, term) in terms.iter().enumerate() {
        let separator = if index == 0 { 0 } else { 2 };
        chars += separator + term.chars().count();
        if chars > max_chars {
            return index;
        }
    }
    terms.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(term: &str, sounds_like: &[&str]) -> VocabularyEntry {
        VocabularyEntry {
            term: term.into(),
            sounds_like: sounds_like.iter().map(|s| (*s).into()).collect(),
        }
    }

    fn strings(terms: &[&str]) -> Vec<String> {
        terms.iter().map(|term| (*term).into()).collect()
    }

    // A meeting's names fall behind a long vocabulary and are cut, or a name in both is sent twice.
    #[test]
    fn a_meetings_names_come_first_and_once() {
        let names = strings(&["Priya  Shah", "priya shah", " ", "Neeva"]);
        assert_eq!(list_terms(&names)[..2], ["Priya Shah", "Neeva"]);
        let long = (0..200).map(|n| format!("name {n}")).collect();
        let sent = cut_cloud_terms(long);
        assert_eq!(sent[0], "name 0");
        assert!(sent.join(", ").len() <= CLOUD_PROMPT_CHARS);
    }

    #[test]
    fn the_apps_entries_and_boost_deserialize() {
        let entries: Vec<VocabularyEntry> =
            serde_json::from_str(r#"[{"term":"Context7","soundsLike":["contact7"]},{"term":"Rune"}]"#).unwrap();
        assert_eq!(entries, [entry("Context7", &["contact7"]), entry("Rune", &[])]);
        assert_eq!(
            serde_json::from_str::<RecognitionBoost>(r#""strong""#).unwrap(),
            RecognitionBoost::Strong
        );
    }

    #[test]
    fn bias_keeps_the_first_terms_at_the_boosts_strength() {
        assert!(build_bias(&[], RecognitionBoost::Normal).is_none());
        let mut list = strings(&["Cappuccino", "Rune"]);
        list.extend((0..70).map(|index| format!("term {index}")));
        let (terms, strength) = build_bias(&list, RecognitionBoost::Strong).unwrap();
        assert_eq!(terms.len(), MAX_BIASED_TERMS);
        assert_eq!(terms[..2], ["Cappuccino", "Rune"]);
        assert_eq!(strength, 4.0);
    }

    #[test]
    fn spellings_are_written_as_their_terms() {
        let list = vec![
            entry("Cappuccino", &["capuchin", "cap a chino"]),
            entry("Kubernetes", &["cube"]),
        ];
        assert_eq!(
            respell_with_entries("A capuchin and a Cap A Chino, said Cube.", &list),
            "A Cappuccino and a Cappuccino, said Kubernetes."
        );
        assert_eq!(
            respell_with_entries("capuchins and cuber stay", &list),
            "capuchins and cuber stay"
        );
        assert_eq!(respell_with_entries("", &list), "");
        assert_eq!(respell_with_entries("café cube", &list), "café Kubernetes");
        let hindi = [entry("Kam", &["कम"])];
        assert_eq!(
            respell_with_entries("कम। कम्प", &hindi),
            "Kam। कम्प",
            "a virama continues the word"
        );
    }

    #[test]
    fn the_longer_spelling_wins() {
        let list = vec![
            entry("Context7", &["contact"]),
            entry("Context Seven", &["contact seven"]),
        ];
        assert_eq!(
            respell_with_entries("contact seven, contact", &list),
            "Context Seven, Context7"
        );
    }

    #[test]
    fn the_prompt_keeps_the_first_terms_that_fit() {
        let list = strings(&["Kaffar", "Rodolfo", "Bragelonne"]);
        assert_eq!(build_prompt(&list, 100).as_deref(), Some("Kaffar, Rodolfo, Bragelonne"));
        assert_eq!(build_prompt(&list, 20).as_deref(), Some("Kaffar, Rodolfo"));
        assert_eq!(build_prompt(&list, 3), None);
        assert_eq!(build_prompt(&[], 100), None);
        let many: Vec<_> = (0..100).map(|n| format!("T{n}")).collect();
        assert_eq!(build_prompt(&many, 10_000).unwrap().split(", ").count(), 100);
        assert!(build_prompt(&many, 1_000).unwrap().chars().count() <= 1_000);
    }
}
