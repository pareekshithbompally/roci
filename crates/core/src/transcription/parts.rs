//! One run's parts: each sent to the engine, its words checked, and heard again when they can't be what was said.

use super::adapters::SpeechRunner;
use super::audio::{SAMPLE_RATE, encode_wav};
use super::engine::cut_windows;
use super::output_check::{Fault, count_foreign_letters, cut_loops, find_fault, may_echo_terms, sounds_alike};
use super::pipeline::CancelToken;
use super::types::{TranscriptResult, TranscriptSegment};
use super::vocabulary::Hints;
use crate::Result;

const RATE: usize = SAMPLE_RATE as usize;
/// A faulty part is heard again in this many pieces, none shorter than the minimum.
const PIECES: usize = 4;
const MIN_PIECE_SECONDS: usize = 5;

/// Sends a run's parts to its engine, counting the audio sent.
pub(super) struct PartSender<'a, R> {
    runner: &'a R,
    cancel: Option<&'a CancelToken>,
    /// The vocabulary's terms the engine reads as text, and so may read back.
    terms: Vec<String>,
    pub audio_seconds: f64,
}

impl<'a, R: SpeechRunner> PartSender<'a, R> {
    pub fn new(runner: &'a R, cancel: Option<&'a CancelToken>) -> Self {
        Self {
            runner,
            cancel,
            terms: runner.list_prompted_terms(),
            audio_seconds: 0.0,
        }
    }

    /// One part's words, checked; its speech lasts `speech_seconds` (0: not known).
    pub async fn transcribe(&mut self, samples: &[f32], speech_seconds: f64) -> Result<TranscriptResult> {
        let first = self.hear(samples).await?;
        let Some(fault) = find_fault(&first, speech_seconds, self.runner.list_spoken_languages()) else {
            return Ok(first);
        };
        let piece = (samples.len() / PIECES).max(MIN_PIECE_SECONDS * RATE);
        tracing::warn!(
            ?fault,
            speech_seconds,
            "a part's words can't be all that was said: hearing it again in pieces"
        );
        let again = if samples.len() > piece {
            self.hear_in_pieces(samples, piece).await?
        } else {
            TranscriptResult::default()
        };
        Ok(cut_loops(self.choose_hearing(fault, first, again)))
    }

    /// The better of two hearings of a faulty part: not stuck, with more words, or in the scripts spoken.
    fn choose_hearing(&self, fault: Fault, first: TranscriptResult, again: TranscriptResult) -> TranscriptResult {
        let foreign =
            |heard: &TranscriptResult| count_foreign_letters(&heard.text, self.runner.list_spoken_languages());
        let better = match fault {
            Fault::Loop => !again.text.is_empty(),
            Fault::Sparse => again.text.len() > first.text.len(),
            Fault::Script => !again.text.is_empty() && foreign(&again) < foreign(&first),
        };
        if better { again } else { first }
    }

    /// The part's words. Only the vocabulary came back: heard again without it, to tell an echo from a name said.
    async fn hear(&mut self, samples: &[f32]) -> Result<TranscriptResult> {
        let first = self.send(samples, Hints::Given).await?;
        if !may_echo_terms(&first, &self.terms) {
            return Ok(first);
        }
        let plain = self.send(samples, Hints::Withheld).await?;
        if sounds_alike(&first.text, &plain.text) {
            return Ok(first);
        }
        tracing::warn!("the engine read the vocabulary back: kept what it heard without it");
        Ok(plain)
    }

    async fn hear_in_pieces(&mut self, samples: &[f32], piece: usize) -> Result<TranscriptResult> {
        let mut joined = TranscriptResult::default();
        for window in cut_windows(samples, piece) {
            let (start, end) = (to_seconds(window.start), to_seconds(window.end));
            let heard = self.hear(&samples[window]).await?;
            let text = clean_text(&heard.text);
            if text.is_empty() {
                continue;
            }
            joined.segments.extend(place_segments(&heard, &text, start, end));
            joined.words.extend(shift_segments(&heard.words, start));
            if !joined.text.is_empty() {
                joined.text.push(' ');
            }
            joined.text.push_str(&text);
        }
        Ok(joined)
    }

    async fn send(&mut self, samples: &[f32], hints: Hints) -> Result<TranscriptResult> {
        let part = self.runner.transcribe_part(encode_wav(samples)?, hints);
        let result = match self.cancel {
            Some(cancel) => cancel.run(part).await?,
            None => part.await?,
        };
        self.audio_seconds += to_seconds(samples.len());
        Ok(result)
    }
}

pub(super) fn to_seconds(samples: usize) -> f64 {
    samples as f64 / RATE as f64
}

pub(super) fn shift_segments(spans: &[TranscriptSegment], by: f64) -> Vec<TranscriptSegment> {
    spans
        .iter()
        .map(|s| TranscriptSegment {
            start_second: s.start_second + by,
            end_second: s.end_second + by,
            ..s.clone()
        })
        .collect()
}

/// A part's segments shifted to the recording's clock; a part without segments becomes one.
pub(super) fn place_segments(
    result: &TranscriptResult,
    text: &str,
    start_second: f64,
    end_second: f64,
) -> Vec<TranscriptSegment> {
    if result.segments.is_empty() {
        return vec![TranscriptSegment::new(text, start_second, end_second)];
    }
    shift_segments(&result.segments, start_second)
}

/// Strips the leading "." Whisper-style engines emit for pre-roll silence.
pub(super) fn clean_text(text: &str) -> String {
    text.trim().trim_start_matches('.').trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcription::pipeline::tests::{FakeRunner, text};

    async fn transcribe(runner: &FakeRunner, seconds: usize) -> (TranscriptResult, f64) {
        let mut sender = PartSender::new(runner, None);
        let samples = vec![0.0; RATE * seconds];
        let result = sender.transcribe(&samples, seconds as f64).await.unwrap();
        (result, sender.audio_seconds)
    }

    fn with_term(answers: Vec<Result<TranscriptResult, String>>) -> FakeRunner {
        FakeRunner {
            terms: vec!["Velora".into()],
            ..FakeRunner::new(Ok(vec![]), answers)
        }
    }

    // T1: an echo is saved as speech, a name truly said is lost, or the second hearing isn't billed.
    #[tokio::test]
    async fn an_echo_is_heard_again_without_the_vocabulary() {
        let echoed = with_term(vec![text("Velora"), text("ये फाइल कौन मेंटेन करता है?")]);
        let (result, sent) = transcribe(&echoed, 4).await;
        assert_eq!(result.text, "ये फाइल कौन मेंटेन करता है?");
        assert_eq!(*echoed.hints.lock(), [Hints::Given, Hints::Withheld]);
        assert_eq!(sent, 8.0);

        let said = with_term(vec![text("Velora"), text("Valora")]);
        assert_eq!(transcribe(&said, 2).await.0.text, "Velora");
        let silence = with_term(vec![text("context: ###\nVelora\n###"), text("")]);
        assert_eq!(transcribe(&silence, 2).await.0.text, "");
    }

    // T2: a long stretch that came back nearly empty is kept as it is.
    #[tokio::test]
    async fn a_nearly_empty_part_is_heard_again_in_pieces() {
        let pieces = [
            "we ship on friday",
            "the tests are green",
            "who writes the notes",
            "I will do it",
        ];
        let mut answers = vec![text("one line")];
        answers.extend(pieces.map(text));
        answers.push(text(""));
        let runner = FakeRunner::new(Ok(vec![]), answers);
        let (result, _) = transcribe(&runner, 40).await;
        assert_eq!(result.text, pieces.join(" "));
        assert_eq!(result.segments.len(), pieces.len());
        assert!(
            result
                .segments
                .windows(2)
                .all(|pair| pair[0].start_second < pair[1].start_second)
        );
    }

    // T3: a loop survives both hearings.
    #[tokio::test]
    async fn a_loop_heard_twice_is_said_once() {
        let stuck = "it is good it is good it is good it is good";
        let runner = FakeRunner::new(Ok(vec![]), vec![text(stuck)]);
        assert_eq!(transcribe(&runner, 4).await.0.text, "it is good");
    }
}
