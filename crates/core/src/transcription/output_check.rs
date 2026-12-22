//! The one check on what any engine heard: the vocabulary read back, a loop, far too few words, or a script nobody speaks.

use super::echo::tokens_match;
use super::language::get_base_language;
use super::types::{TranscriptResult, TranscriptSegment};

/// Speech shorter than this may truly hold a word or two.
pub(super) const MIN_JUDGED_SECONDS: f64 = 10.0;
/// Slow speech is about 8 letters a second; under this, most of it went missing.
const MIN_LETTERS_PER_SECOND: f64 = 2.0;
/// The longest phrase looked for in a loop, in words.
const MAX_LOOP_PHRASE: usize = 12;
/// People say a phrase twice; an engine stuck in a loop says it at least this often, over at least this many words.
const MIN_LOOP_TURNS: usize = 3;
const MIN_LOOP_WORDS: usize = 12;
/// How some models wrap the vocabulary they read back: `context: ### Roci ###`.
const PROMPT_LABEL: &str = "context";

/// Why a part's words can't be all that was said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fault {
    /// A phrase over and over.
    Loop,
    /// Far too few words for this much speech.
    Sparse,
    /// Words in a script none of the spoken languages is written in.
    Script,
}

/// Fewer letters than this in another script may be a name or a stray sign.
const MIN_FOREIGN_LETTERS: usize = 3;
/// The scripts that tell languages apart, by their first and last letter, and the languages written in each.
const SCRIPTS: &[(char, char, &[&str])] = &[
    ('\u{0370}', '\u{03FF}', &["el"]),
    (
        '\u{0400}',
        '\u{052F}',
        &[
            "ru", "uk", "be", "bg", "sr", "mk", "bs", "kk", "ky", "mn", "tg", "tt", "ba", "uz", "az", "tk",
        ],
    ),
    ('\u{0530}', '\u{058F}', &["hy"]),
    ('\u{0590}', '\u{05FF}', &["he", "yi"]),
    (
        '\u{0600}',
        '\u{077F}',
        &[
            "ar", "fa", "ur", "ps", "sd", "ks", "ug", "ku", "ckb", "pa", "az", "ha", "ms",
        ],
    ),
    (
        '\u{0900}',
        '\u{097F}',
        &["hi", "mr", "ne", "sa", "kok", "mai", "brx", "doi", "sd", "ks", "sat"],
    ),
    ('\u{0980}', '\u{09FF}', &["bn", "as", "mni"]),
    ('\u{0A00}', '\u{0A7F}', &["pa"]),
    ('\u{0A80}', '\u{0AFF}', &["gu"]),
    ('\u{0B00}', '\u{0B7F}', &["or"]),
    ('\u{0B80}', '\u{0BFF}', &["ta"]),
    ('\u{0C00}', '\u{0C7F}', &["te"]),
    ('\u{0C80}', '\u{0CFF}', &["kn"]),
    ('\u{0D00}', '\u{0D7F}', &["ml"]),
    ('\u{0D80}', '\u{0DFF}', &["si"]),
    ('\u{0E00}', '\u{0E7F}', &["th"]),
    ('\u{0E80}', '\u{0EFF}', &["lo"]),
    ('\u{0F00}', '\u{0FFF}', &["bo"]),
    ('\u{1000}', '\u{109F}', &["my"]),
    ('\u{10A0}', '\u{10FF}', &["ka"]),
    ('\u{1200}', '\u{139F}', &["am", "ti"]),
    ('\u{1780}', '\u{17FF}', &["km"]),
    ('\u{3040}', '\u{30FF}', &["ja"]),
    ('\u{4E00}', '\u{9FFF}', &["zh", "yue", "cmn", "ja", "ko"]),
    ('\u{AC00}', '\u{D7AF}', &["ko"]),
];

/// What is wrong with a part's words, given how long its speech lasts (0: not known) and the languages spoken.
pub(super) fn find_fault(result: &TranscriptResult, speech_seconds: f64, spoken: &[String]) -> Option<Fault> {
    let words = split_words(&result.text);
    if (0..words.len()).any(|start| find_loop_at(&words[start..]).is_some()) {
        return Some(Fault::Loop);
    }
    let letters = result.text.chars().filter(|c| !c.is_whitespace()).count();
    let sparse = speech_seconds >= MIN_JUDGED_SECONDS && (letters as f64) < speech_seconds * MIN_LETTERS_PER_SECOND;
    if sparse {
        return Some(Fault::Sparse);
    }
    (count_foreign_letters(&result.text, spoken) >= MIN_FOREIGN_LETTERS).then_some(Fault::Script)
}

/// Letters in a script none of `spoken` is written in; none when the languages aren't known.
pub(super) fn count_foreign_letters(text: &str, spoken: &[String]) -> usize {
    if spoken.is_empty() {
        return 0;
    }
    let is_foreign = |letter: char| {
        SCRIPTS
            .iter()
            .find(|(first, last, _)| (*first..=*last).contains(&letter))
            .is_some_and(|(_, _, languages)| !spoken.iter().any(|code| languages.contains(&get_base_language(code))))
    };
    text.chars().filter(|c| c.is_alphabetic() && is_foreign(*c)).count()
}

/// Whether any line only reads the vocabulary back: it may be an echo, or a name truly said.
pub(super) fn may_echo_terms(result: &TranscriptResult, terms: &[String]) -> bool {
    if result.segments.is_empty() {
        return is_term_list(&result.text, terms);
    }
    result.segments.iter().any(|segment| is_term_list(&segment.text, terms))
}

/// Whether two hearings of the same audio are the same words, spelled their own way.
pub(super) fn sounds_alike(one: &str, other: &str) -> bool {
    let squash = |text: &str| split_words(text).concat();
    tokens_match(&squash(one), &squash(other))
}

/// `result` with each loop said once.
pub(super) fn cut_loops(result: TranscriptResult) -> TranscriptResult {
    let spoken: Vec<String> = result.words.iter().map(|word| normalize_word(&word.text)).collect();
    TranscriptResult {
        text: cut_text_loops(&result.text),
        segments: cut_segment_loops(&result.segments),
        words: list_kept(&spoken)
            .into_iter()
            .map(|index| result.words[index].clone())
            .collect(),
    }
}

/// A loop may run over several segments: they are read as one text, and one left with no words goes.
fn cut_segment_loops(segments: &[TranscriptSegment]) -> Vec<TranscriptSegment> {
    let raw: Vec<(usize, &str)> = segments
        .iter()
        .enumerate()
        .flat_map(|(index, segment)| segment.text.split_whitespace().map(move |word| (index, word)))
        .collect();
    let words: Vec<String> = raw.iter().map(|(_, word)| normalize_word(word)).collect();
    let mut kept: Vec<Vec<&str>> = vec![Vec::new(); segments.len()];
    for at in list_kept(&words) {
        let (index, word) = raw[at];
        kept[index].push(word);
    }
    segments
        .iter()
        .zip(kept)
        .filter(|(_, words)| !words.is_empty())
        .map(|(segment, words)| TranscriptSegment {
            text: words.join(" "),
            ..segment.clone()
        })
        .collect()
}

fn cut_text_loops(text: &str) -> String {
    let raw: Vec<&str> = text.split_whitespace().collect();
    let words: Vec<String> = raw.iter().map(|word| normalize_word(word)).collect();
    list_kept(&words)
        .into_iter()
        .map(|index| raw[index])
        .collect::<Vec<_>>()
        .join(" ")
}

/// Which words stay once each loop is said once.
fn list_kept(words: &[String]) -> Vec<usize> {
    let mut kept = Vec::new();
    let mut at = 0;
    while at < words.len() {
        match find_loop_at(&words[at..]) {
            Some((phrase, turns)) => {
                kept.extend(at..at + phrase);
                at += phrase * turns;
            }
            None => {
                kept.push(at);
                at += 1;
            }
        }
    }
    kept
}

/// The loop `words` start with: its phrase's length in words, and how many times it is said.
fn find_loop_at(words: &[String]) -> Option<(usize, usize)> {
    (1..=MAX_LOOP_PHRASE.min(words.len() / MIN_LOOP_TURNS)).find_map(|phrase| {
        let turns = words
            .chunks_exact(phrase)
            .take_while(|turn| *turn == &words[..phrase])
            .count();
        (turns >= MIN_LOOP_TURNS && turns * phrase >= MIN_LOOP_WORDS).then_some((phrase, turns))
    })
}

/// Whether `text` is nothing but `terms`, in any order and number, wrapped as a prompt or not.
fn is_term_list(text: &str, terms: &[String]) -> bool {
    let words = split_words(text);
    let labelled = text
        .trim_start()
        .to_lowercase()
        .starts_with(&format!("{PROMPT_LABEL}:"));
    let mut rest = &words[usize::from(labelled && !words.is_empty())..];
    if terms.is_empty() || (rest.is_empty() && !labelled) {
        return false;
    }
    let terms: Vec<Vec<String>> = terms.iter().map(|term| split_words(term)).collect();
    while !rest.is_empty() {
        let said = terms
            .iter()
            .filter(|term| !term.is_empty() && rest.starts_with(term))
            .map(Vec::len)
            .max();
        let Some(length) = said else { return false };
        rest = &rest[length..];
    }
    true
}

/// The words of `text` as they compare: lowercase, no edge punctuation, digits as numerals.
fn split_words(text: &str) -> Vec<String> {
    text.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';'))
        .map(normalize_word)
        .filter(|word| !word.is_empty())
        .collect()
}

fn normalize_word(word: &str) -> String {
    const DIGITS: [&str; 10] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
    ];
    let word = word
        .trim_matches(|c: char| c.is_ascii_punctuation() || matches!(c, '।' | '…'))
        .to_lowercase();
    match DIGITS.iter().position(|digit| *digit == word) {
        Some(number) => number.to_string(),
        None => word,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(text: &str) -> TranscriptResult {
        TranscriptResult::from_text(text)
    }

    // T1: the vocabulary read back over speech is saved as if it was said.
    #[test]
    fn the_vocabulary_read_back_is_noticed_in_every_shape() {
        let one = ["Velora".to_string()];
        for echo in [
            "Velora",
            "Velora.",
            "context: ###\nVelora\n###",
            "context:",
            "Velora Velora",
        ] {
            assert!(may_echo_terms(&heard(echo), &one), "{echo}");
        }
        for speech in ["", "Velora is live", "Is it Velora?", "context matters"] {
            assert!(!may_echo_terms(&heard(speech), &one), "{speech}");
        }
        let several = ["T3 Code".to_string(), "Ottobit".to_string()];
        assert!(may_echo_terms(&heard("t3 code, ottobit."), &several));
        assert!(!may_echo_terms(&heard("We shipped T3 Code today"), &several));
        assert!(!may_echo_terms(&heard("Velora"), &[]));
        let mut lines = heard("Let's ship it. Velora");
        lines.segments = vec![
            TranscriptSegment::new("Let's ship it.", 0.0, 2.0),
            TranscriptSegment::new("Velora", 2.0, 4.0),
        ];
        assert!(may_echo_terms(&lines, &one), "one line among others");
    }

    // T2: a stuck engine's loop is kept, or a person repeating themselves is cut.
    #[test]
    fn a_loop_is_said_once_and_speech_is_left_alone() {
        let stuck = "No, but it s a good thing. It s a good thing. It s a good thing. It s a good thing. So yes.";
        assert_eq!(find_fault(&heard(stuck), 9.0, &[]), Some(Fault::Loop));
        assert_eq!(cut_loops(heard(stuck)).text, "No, but it s a good thing. So yes.");
        assert_eq!(cut_loops(heard("2 2 2 2 2 2 2 2 2 2 2 2 2 2.")).text, "2");
        for speech in [
            "नहीं नहीं नहीं आपको lead यहाँ चलाना पड़ेगा",
            "fifty fifty fifty fifty percent",
        ] {
            assert_eq!(find_fault(&heard(speech), 5.0, &[]), None, "{speech}");
        }
    }

    // T5: a loop over several timed lines leaves the text but stays in the lines a meeting shows.
    #[test]
    fn a_loop_across_lines_is_said_once_in_the_lines() {
        let line = |text: &str, start: f64| TranscriptSegment::new(text, start, start + 2.0);
        let mut stuck = heard("It s good. It s good. It s good. It s good. So yes.");
        stuck.segments = vec![
            line("It s good.", 0.0),
            line("It s good. It s good.", 2.0),
            line("It s good. So yes.", 4.0),
        ];
        assert_eq!(
            cut_loops(stuck).segments,
            [line("It s good.", 0.0), line("So yes.", 4.0)]
        );
    }

    // T3: minutes of speech that came back as a sentence pass for a transcript.
    #[test]
    fn far_too_few_words_for_the_speech_is_a_fault() {
        let sentence = "अगर इसे पर पड़ेगा तो यह पर परवार्थ करना पड़ेगा.";
        assert_eq!(find_fault(&heard(sentence), 110.0, &[]), Some(Fault::Sparse));
        assert_eq!(find_fault(&heard(sentence), 6.0, &[]), None);
        assert_eq!(find_fault(&heard("yes"), 2.0, &[]), None, "a short answer");
        assert_eq!(find_fault(&heard("yes"), 0.0, &[]), None, "speech not measured");
    }

    // T6: a line in a language nobody speaks is kept, or a spoken language's own script is doubted.
    #[test]
    fn words_in_a_script_nobody_speaks_are_a_fault() {
        let spoken = ["te", "hi", "en-IN"].map(String::from);
        for stray in ["আমি এটা দেখছি", "እሺ አመሰግናለሁ", "ٹھیک ہے"] {
            assert_eq!(find_fault(&heard(stray), 0.0, &spoken), Some(Fault::Script), "{stray}");
            assert_eq!(find_fault(&heard(stray), 0.0, &[]), None, "languages not known");
        }
        for speech in ["ठीक है। lead यहाँ चलाना पड़ेगा", "సరే, ship it", "café"]
        {
            assert_eq!(find_fault(&heard(speech), 0.0, &spoken), None, "{speech}");
        }
    }

    // T4: a name truly said is dropped as an echo.
    #[test]
    fn a_second_hearing_tells_a_name_from_an_echo() {
        assert!(sounds_alike("Velora.", "Valora"));
        assert!(sounds_alike("Ottobit", "Auto bit"));
        assert!(!sounds_alike("Velora", "हाँ"));
        assert!(!sounds_alike("Velora", "ये फाइल कौन मेंटेन करता है?"));
        assert!(!sounds_alike("Velora", ""));
    }
}
