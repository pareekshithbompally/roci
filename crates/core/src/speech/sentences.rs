//! A reply spoken as it is written: its text cut into sentences as they end, and where each spoken word stands in it.

use super::text::{find_sentence_end, to_speakable_text};

/// What opens and closes a block of code.
const FENCE: &str = "```";

/// A stretch of the reply to say, or only to show: code, a table, a line with nothing to read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sentence {
    /// What the voice says; empty when it is only shown.
    pub spoken: String,
    /// The reply as written, this sentence's part of it, and how many of its characters come before.
    pub written: String,
    pub start: usize,
}

impl Sentence {
    /// Whether a voice has something to say for it.
    pub fn is_spoken(&self) -> bool {
        !self.spoken.is_empty()
    }

    /// The sentence that follows, said in the same breath.
    pub fn join(&mut self, next: &Sentence) {
        self.spoken.push(' ');
        self.spoken.push_str(&next.spoken);
        self.written.push_str(&next.written);
    }
}

/// Cuts a reply into sentences as its text comes.
#[derive(Debug, Default)]
pub struct SentenceCutter {
    pending: String,
    /// Characters of the reply already given out.
    taken: usize,
    in_code: bool,
}

impl SentenceCutter {
    /// Adds `text`; every sentence it completes.
    pub fn push_text(&mut self, text: &str) -> Vec<Sentence> {
        self.pending.push_str(text);
        std::iter::from_fn(|| self.cut_next()).collect()
    }

    /// The reply has ended: what is left of it.
    pub fn finish(&mut self) -> Option<Sentence> {
        let rest = std::mem::take(&mut self.pending);
        (!rest.trim().is_empty()).then(|| self.take(rest))
    }

    fn cut_next(&mut self) -> Option<Sentence> {
        let line_end = self.pending.find('\n').map(|at| at + 1);
        let end = if self.in_code || is_shown_only(&self.pending) {
            line_end?
        } else {
            let sentence_end = find_sentence_end(&self.pending).map(|at| at + count_space(&self.pending[at..]));
            sentence_end.into_iter().chain(line_end).min()?
        };
        let rest = self.pending.split_off(end);
        let written = std::mem::replace(&mut self.pending, rest);
        Some(self.take(written))
    }

    fn take(&mut self, written: String) -> Sentence {
        let is_fence = written.trim_start().starts_with(FENCE);
        let spoken = if is_fence || self.in_code || is_shown_only(&written) {
            String::new()
        } else {
            to_speakable_text(&written)
        };
        self.in_code ^= is_fence;
        let start = self.taken;
        self.taken += written.chars().count();
        Sentence { spoken, written, start }
    }
}

/// The space after a sentence goes with it.
fn count_space(rest: &str) -> usize {
    usize::from(rest.starts_with(' '))
}

/// A line that is only looked at: the start of code, or a table's row.
fn is_shown_only(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with(FENCE) || line.starts_with('|')
}

/// A word of a sentence: how much of the written reply it brings up to, and when it is said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WordCue {
    pub written_end: usize,
    pub at_ms: u64,
}

/// When each word of `sentence` is said in a sound of `duration_ms`, sharing the time by the words' lengths.
/// Every sentence starts exact, so an error never adds up; the last word brings the whole sentence up.
pub fn estimate_word_cues(sentence: &Sentence, duration_ms: u64) -> Vec<WordCue> {
    let total = sentence.spoken.chars().count().max(1) as u64;
    let mut cues = Vec::new();
    let (mut said, mut from) = (0_u64, 0_usize);
    for word in sentence.spoken.split_whitespace() {
        // Marks and links stand between the spoken words as written: each word is looked for after the last.
        if let Some(at) = sentence.written[from..].find(word) {
            from += at + word.len();
        }
        cues.push(WordCue {
            written_end: sentence.start + sentence.written[..from].chars().count(),
            at_ms: duration_ms * said / total,
        });
        said += word.chars().count() as u64 + 1;
    }
    if let Some(last) = cues.last_mut() {
        last.written_end = sentence.start + sentence.written.chars().count();
    }
    cues
}

#[cfg(test)]
mod tests {
    use super::*;

    // T1: a voice reads code or markup out, waits for the whole reply, or its words come up out of place.
    #[test]
    fn a_reply_is_cut_as_it_comes_and_every_character_is_accounted_for() {
        let reply = "It **moved** to Friday. Two things:\n1. Tell Maya.\n```\nlet a = 1. + 2.\n```\nDone";
        let mut cutter = SentenceCutter::default();
        let mut sentences: Vec<Sentence> = reply.chars().flat_map(|c| cutter.push_text(&c.to_string())).collect();
        assert_eq!(sentences[0].spoken, "It moved to Friday.");
        sentences.extend(cutter.finish());
        let spoken: Vec<&str> = sentences
            .iter()
            .map(|s| s.spoken.trim())
            .filter(|s| !s.is_empty())
            .collect();
        assert_eq!(spoken, ["It moved to Friday.", "Two things:", "Tell Maya.", "Done"]);
        assert_eq!(sentences.iter().map(|s| s.written.as_str()).collect::<String>(), reply);

        let cues = estimate_word_cues(&sentences[0], 1_000);
        let shown = |cue: &WordCue| reply.chars().take(cue.written_end).collect::<String>();
        assert_eq!(shown(&cues[1]), "It **moved");
        assert_eq!(shown(&cues[3]), "It **moved** to Friday. ");
        assert!(cues.is_sorted_by_key(|cue| cue.at_ms) && cues[0].at_ms == 0);
    }
}
