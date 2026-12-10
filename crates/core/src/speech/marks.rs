//! What a voice says when: each chunk's audio with its marks (its sentence, its words), and one clock for a reply.

use serde::{Deserialize, Serialize};

use crate::transcription::TimedText;

/// What a mark covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkUnit {
    Sentence,
    Word,
}

/// Where a mark's time came from: the voice itself (a chunk's start, Apple's word markers), or measured afterwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkSource {
    Native,
    Measured,
}

/// A stretch of spoken text and when it starts, in milliseconds from its chunk's start (or the file's, once placed).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SpeechMark {
    pub text: String,
    /// Where `text` starts in its chunk's text, in characters (a sentence: 0); what the highlight underlines.
    #[serde(default)]
    pub offset: u32,
    pub at_ms: u64,
    pub unit: MarkUnit,
    pub source: MarkSource,
}

/// One chunk spoken: its mono samples at their rate, and its marks in time order.
#[derive(Debug, Clone, PartialEq)]
pub struct SpokenChunk {
    pub samples: Vec<f32>,
    pub rate: u32,
    pub marks: Vec<SpeechMark>,
}

impl SpokenChunk {
    /// A chunk whose voice gives no word times: its one sentence mark at its start.
    pub(super) fn sentence(text: &str, samples: Vec<f32>, rate: u32) -> Self {
        Self {
            samples,
            rate,
            marks: vec![make_sentence_mark(text)],
        }
    }

    /// How long it plays, in milliseconds.
    pub(super) fn duration_ms(&self) -> u64 {
        if self.rate == 0 {
            return 0;
        }
        (self.samples.len() as u64 * 1000) / u64::from(self.rate)
    }

    /// Adds `words` after its sentence mark.
    pub(super) fn add_words(&mut self, words: Vec<SpeechMark>) {
        self.marks.extend(words);
        self.marks.sort_by_key(|mark| mark.at_ms);
    }
}

/// The chunk's own text as a sentence mark at its start.
fn make_sentence_mark(text: &str) -> SpeechMark {
    SpeechMark {
        text: text.to_string(),
        offset: 0,
        at_ms: 0,
        unit: MarkUnit::Sentence,
        source: MarkSource::Native,
    }
}

/// Every chunk's marks on one clock (each chunk starts where the one before ended): what a saved file keeps.
pub(super) fn place_on_timeline(chunks: &[SpokenChunk]) -> Vec<SpeechMark> {
    let mut start = 0;
    let mut marks = Vec::new();
    for chunk in chunks {
        marks.extend(chunk.marks.iter().map(|mark| SpeechMark {
            at_ms: start + mark.at_ms,
            ..mark.clone()
        }));
        start += chunk.duration_ms();
    }
    marks
}

/// A word as compared: its letters and digits, lower-cased.
fn compared(word: &str) -> String {
    word.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Each whitespace-separated word of `text` with where it starts, in characters.
fn list_words(text: &str) -> Vec<(usize, &str)> {
    let mut words = Vec::new();
    let mut start: Option<(usize, usize)> = None;
    for (chars, (byte, c)) in text.char_indices().enumerate() {
        match (c.is_whitespace(), start) {
            (false, None) => start = Some((chars, byte)),
            (true, Some((at, from))) => {
                words.push((at, &text[from..byte]));
                start = None;
            }
            _ => {}
        }
    }
    if let Some((at, from)) = start {
        words.push((at, &text[from..]));
    }
    words
}

/// How far ahead in what was heard a text word is looked for (a misheard word skips at most this many).
const MATCH_WINDOW: usize = 3;

/// The chunk's words, each timed by the heard word it matches (in order); one heard nowhere takes the time before it.
pub(super) fn align_words(text: &str, heard: &[TimedText]) -> Vec<SpeechMark> {
    let heard: Vec<(String, u64)> = heard
        .iter()
        .map(|word| (compared(&word.text), (word.start.max(0.0) * 1000.0) as u64))
        .collect();
    let mut next = 0;
    let mut last_ms = 0;
    list_words(text)
        .into_iter()
        .map(|(offset, word)| {
            let wanted = compared(word);
            let found = heard
                .iter()
                .enumerate()
                .skip(next)
                .take(MATCH_WINDOW)
                .find(|(_, (heard_word, _))| !wanted.is_empty() && *heard_word == wanted);
            if let Some((index, (_, at_ms))) = found {
                next = index + 1;
                last_ms = *at_ms;
            }
            SpeechMark {
                text: word.to_string(),
                offset: u32::try_from(offset).unwrap_or(u32::MAX),
                at_ms: last_ms,
                unit: MarkUnit::Word,
                source: MarkSource::Measured,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(text: &str, start: f64) -> TimedText {
        TimedText {
            text: text.into(),
            start,
            end: start + 0.2,
        }
    }

    // T1: a misheard word throws every later word's time off, or a word heard nowhere has no time.
    #[test]
    fn words_take_the_time_they_were_heard_at_and_a_missed_one_the_time_before() {
        let words = align_words(
            "Hello, world: the quarterly review.",
            &[
                heard("hello", 0.1),
                heard("word", 0.5),
                heard("the", 0.9),
                heard("quarterly", 1.1),
                heard("review", 1.6),
            ],
        );
        let times: Vec<u64> = words.iter().map(|w| w.at_ms).collect();
        assert_eq!(times, vec![100, 100, 900, 1100, 1600]);
        assert_eq!(
            words.iter().map(|w| w.offset).collect::<Vec<_>>(),
            vec![0, 7, 14, 18, 28]
        );
        assert!(
            words
                .iter()
                .all(|w| w.unit == MarkUnit::Word && w.source == MarkSource::Measured)
        );
    }

    // T2: a saved reply's marks restart at every chunk instead of following one clock.
    #[test]
    fn marks_follow_one_clock_across_chunks() {
        let one_second = |text: &str| SpokenChunk::sentence(text, vec![0.0; 16_000], 16_000);
        let marks = place_on_timeline(&[one_second("One."), one_second("Two.")]);
        assert_eq!(marks.iter().map(|m| m.at_ms).collect::<Vec<_>>(), vec![0, 1000]);
        assert_eq!(marks[1].text, "Two.");
    }
}
