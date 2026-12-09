//! How well a document search matched its query, for the agent to read beside the passages (docs/plans/
//! retrieval-quality.md): passages are never hidden; a weak match is said to be weak, so the agent says "not found"
//! instead of answering from passages that don't hold the answer. Thresholds are set on the retrieval eval.

use serde::Serialize;

use super::hybrid::read_query_terms;
use super::index::FileHit;

/// The passages a match is judged on: what the agent reads first.
const JUDGED: usize = 3;
/// The shortest term a longer word may stand for ("hotel" in "hotels").
const STEM_CHARS: usize = 4;
/// A strong match covers this share of the query's terms and is this close in meaning: on the retrieval eval, no
/// question without an answer is strong, and about a third of answered ones are (a near miss shares most words, so a
/// match short of strong is partial, for the agent to check).
const STRONG_COVERAGE: f64 = 0.85;
const STRONG_SIMILARITY: f64 = 0.6;
/// A weak match covers less than this share and is less close than this: never a search that found its answer.
const WEAK_COVERAGE: f64 = 0.5;
const WEAK_SIMILARITY: f64 = 0.5;

/// What the passages say about how well they match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchStrength {
    Strong,
    Partial,
    Weak,
}

/// A search's match: its strength, and the query's terms the judged passages hold and lack.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MatchReport {
    pub strength: MatchStrength,
    pub matched: Vec<String>,
    pub missing: Vec<String>,
    /// The share of the query's terms the judged passages hold (0–1).
    pub coverage: f64,
    /// The best judged passage's closeness in meaning (cosine, 0–1); none for a search by words only.
    pub similarity: Option<f64>,
}

/// Whether `word` stands for `term`: the same, or one a longer form of the other ("hotel", "hotels").
fn is_same_word(word: &str, term: &str) -> bool {
    word == term || (word.len().min(term.len()) >= STEM_CHARS && (word.starts_with(term) || term.starts_with(word)))
}

/// A term that names one thing exactly (an ID, a code, a number): missing, the match can't be strong.
fn is_exact_term(term: &str) -> bool {
    term.chars().any(|c| c.is_ascii_digit())
}

/// Judges the first passages of `hits` against `query`.
pub fn assess_match(query: &str, hits: &[FileHit]) -> MatchReport {
    let judged = &hits[..hits.len().min(JUDGED)];
    let words: Vec<String> = judged
        .iter()
        .flat_map(|hit| read_query_terms(&hit.chunk_text))
        .collect();
    let (matched, missing): (Vec<String>, Vec<String>) = read_query_terms(query)
        .into_iter()
        .partition(|term| words.iter().any(|word| is_same_word(word, term)));
    let total = matched.len() + missing.len();
    let coverage = if total == 0 {
        0.0
    } else {
        matched.len() as f64 / total as f64
    };
    let similarity = judged.iter().filter_map(|hit| hit.similarity).reduce(f64::max);
    let close = |at: f64| similarity.is_some_and(|s| s >= at);
    let strength = if judged.is_empty() || (coverage < WEAK_COVERAGE && !close(WEAK_SIMILARITY)) {
        MatchStrength::Weak
    } else if coverage >= STRONG_COVERAGE && close(STRONG_SIMILARITY) && !missing.iter().any(|t| is_exact_term(t)) {
        MatchStrength::Strong
    } else {
        MatchStrength::Partial
    };
    MatchReport {
        strength,
        matched,
        missing,
        coverage,
        similarity,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(text: &str, similarity: f64) -> FileHit {
        FileHit {
            path: "assets/a.md".into(),
            name: "a.md".into(),
            chunk_text: text.into(),
            page: None,
            score: 0.0,
            similarity: Some(similarity),
        }
    }

    #[test]
    fn a_match_is_strong_partial_or_weak_by_its_terms_and_meaning() {
        let hotels = [hit("Hotels: up to 180 a night in London.", 0.8)];
        let strong = assess_match("hotel night London", &hotels);
        assert_eq!(strong.strength, MatchStrength::Strong);
        assert!(strong.missing.is_empty());
        let unsure = assess_match("hotel limit per night in London", &hotels);
        assert_eq!(unsure.strength, MatchStrength::Partial, "most terms, not all");

        let invoice = [hit("Invoice INV-2291 is due on 14 March.", 0.8)];
        let partial = assess_match("invoice INV-9999 due", &invoice);
        assert_eq!(partial.strength, MatchStrength::Partial, "a missing ID is never strong");
        assert_eq!(partial.missing, vec!["inv-9999"]);

        let weak = assess_match("parental leave weeks", &[hit("The office closes on holidays.", 0.3)]);
        assert_eq!(weak.strength, MatchStrength::Weak);
        assert_eq!(
            assess_match("anything", &[]).strength,
            MatchStrength::Weak,
            "nothing found"
        );
    }
}
