//! The words of a passage to point at: the shortest stretch of it that says what was asked.

use super::hybrid::{read_query_terms, split_query_words};
use super::pieces::split_after;
use super::strength::is_same_word;

/// Longest quote, in characters: a few sentences, so it points at a place rather than covering the page.
const MAX_QUOTE_CHARS: usize = 400;

/// The stretch of `passage` holding the most of `about`'s terms, the shortest of equals; the whole passage when it
/// holds none (it was found by meaning alone).
pub fn pick_quote(passage: &str, about: &str) -> String {
    let terms = read_query_terms(about);
    let parts = split_parts(passage);
    let held: Vec<(usize, Vec<bool>)> = parts
        .iter()
        .map(|part| (part.chars().count(), mark_terms(part, &terms)))
        .collect();
    let mut best = (0, 0, 0..parts.len());
    for start in 0..parts.len() {
        let mut found = vec![false; terms.len()];
        let mut chars = 0;
        for (end, (length, marks)) in held.iter().enumerate().skip(start) {
            chars += length;
            if end > start && chars > MAX_QUOTE_CHARS {
                break;
            }
            found.iter_mut().zip(marks).for_each(|(found, held)| *found |= held);
            let count = found.iter().filter(|found| **found).count();
            if count > best.0 || (count == best.0 && count > 0 && chars < best.1) {
                best = (count, chars, start..end + 1);
            }
        }
    }
    parts[best.2].concat().trim().to_owned()
}

/// The passage's sentences, one too long to quote (a list, a table) as its lines.
fn split_parts(passage: &str) -> Vec<String> {
    split_after(passage, &['.', '!', '?'])
        .into_iter()
        .flat_map(|sentence| {
            if sentence.chars().count() <= MAX_QUOTE_CHARS {
                return vec![sentence];
            }
            sentence.split_inclusive('\n').map(str::to_owned).collect()
        })
        .collect()
}

/// Which of `terms` are in `part`.
fn mark_terms(part: &str, terms: &[String]) -> Vec<bool> {
    let words = split_query_words(part);
    terms
        .iter()
        .map(|term| words.iter().any(|word| is_same_word(word, term)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // T1: the highlight covers the whole page, or lands on a sentence that only shares a word with the question.
    #[test]
    fn a_quote_is_the_shortest_stretch_that_answers() {
        let passage =
            "Batteries ship charged. Store them dry.\nA battery swap takes\n12 minutes. It needs two people. Call us.";
        let cases = [
            ("how long does a battery swap take", "A battery swap takes\n12 minutes."),
            (
                "swap minutes and people",
                "A battery swap takes\n12 minutes. It needs two people.",
            ),
            ("warranty", passage),
        ];
        for (about, quote) in cases {
            let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
            assert_eq!(words(&pick_quote(passage, about)), words(quote), "{about}");
        }
    }
}
