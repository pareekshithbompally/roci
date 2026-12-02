//! The in-call transcript without the microphone's echo of what the speakers played, and the transcript as text.
//!
//! Microphone entries closer than `UTTERANCE_GAP_MS` are judged together. The recording's sound decides first (bleed is
//! dropped, local speech kept); when it can't tell, an utterance is echo if `SIMILARITY` of its words (fuzzily) appear in
//! the other side's speech within `WINDOW_MS`. A line of at least `SENTENCE_WORDS` words the sound shows is local
//! survives its echoing neighbours.

use std::collections::HashMap;

use super::format::format_clock;
use super::track::LiveEntry;
use super::types::{TranscriptResult, TranscriptSegment};
use crate::recording::{MeetingSource, Signal, get_echo_signals};

const WINDOW_MS: f64 = 1_500.0;
const UTTERANCE_GAP_MS: f64 = 700.0;
const SENTENCE_WORDS: usize = 3;
const SIMILARITY: f64 = 0.6;

/// The speaker label of each source in the transcript.
pub fn label_source(source: MeetingSource) -> &'static str {
    match source {
        MeetingSource::Microphone => "You",
        MeetingSource::System => "Others",
    }
}

fn tokenize(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect()
}

fn measure_edit_distance<T: PartialEq>(left: &[T], right: &[T]) -> usize {
    let mut previous: Vec<usize> = (0..=right.len()).collect();
    for (row, l) in left.iter().enumerate() {
        let mut current = vec![row + 1];
        for (column, r) in right.iter().enumerate() {
            let substitute = previous[column] + usize::from(l != r);
            current.push(substitute.min(previous[column + 1] + 1).min(current[column] + 1));
        }
        previous = current;
    }
    previous[right.len()]
}

/// Two words are one when equal, or (three letters or more) nearly so.
fn tokens_match(left: &str, right: &str) -> bool {
    if left == right {
        return true;
    }
    let (left, right): (Vec<char>, Vec<char>) = (left.chars().collect(), right.chars().collect());
    if left.len() < 3 || right.len() < 3 {
        return false;
    }
    1.0 - measure_edit_distance(&left, &right) as f64 / left.len().max(right.len()) as f64 >= SIMILARITY
}

/// The share of `spoken` that the other side's speech around it contains.
fn score_echo(spoken: &[String], start_ms: f64, end_ms: f64, system: &[&LiveEntry]) -> f64 {
    let (from, to) = (start_ms - WINDOW_MS, end_ms + WINDOW_MS);
    let remote: Vec<String> = system
        .iter()
        .filter(|e| e.start_ms < to && from < e.end_ms)
        .flat_map(|e| tokenize(&e.text))
        .collect();
    if remote.is_empty() || spoken.is_empty() {
        return 0.0;
    }
    let heard = spoken
        .iter()
        .filter(|t| remote.iter().any(|r| tokens_match(t, r)))
        .count();
    heard as f64 / spoken.len() as f64
}

/// Microphone entries (as indices into `entries`) split into utterances: entries closer than the gap belong together.
fn group_utterances(entries: &[LiveEntry]) -> Vec<Vec<usize>> {
    let mut microphone: Vec<usize> = (0..entries.len())
        .filter(|&i| entries[i].source == MeetingSource::Microphone)
        .collect();
    microphone.sort_by(|&a, &b| entries[a].start_ms.total_cmp(&entries[b].start_ms));
    let mut all: Vec<Vec<usize>> = Vec::new();
    for index in microphone {
        match all.last_mut() {
            Some(last)
                if entries[index].start_ms - last.last().map_or(0.0, |&i| entries[i].end_ms) <= UTTERANCE_GAP_MS =>
            {
                last.push(index)
            }
            _ => all.push(vec![index]),
        }
    }
    all
}

fn utterance_end(entries: &[LiveEntry], utterance: &[usize]) -> f64 {
    utterance.iter().map(|&i| entries[i].end_ms).fold(f64::MIN, f64::max)
}

/// The microphone entries that echo the other side: the sound decides (bleed drops, local keeps); undecided, the words
/// do.
fn find_echoed(entries: &[LiveEntry], signal: &dyn Fn(f64, f64) -> Option<Signal>) -> Vec<bool> {
    let system: Vec<&LiveEntry> = entries.iter().filter(|e| e.source == MeetingSource::System).collect();
    let is_echo = |spoken: &[String], start: f64, end: f64, judge_words: bool| match signal(start, end) {
        Some(verdict) => verdict == Signal::Bleed,
        None => judge_words && score_echo(spoken, start, end, &system) >= SIMILARITY,
    };
    let mut echoed = vec![false; entries.len()];
    for utterance in group_utterances(entries) {
        let spoken: Vec<String> = utterance.iter().flat_map(|&i| tokenize(&entries[i].text)).collect();
        let start = entries[utterance[0]].start_ms;
        if is_echo(&spoken, start, utterance_end(entries, &utterance), true) {
            // Bleed can run into the user's own sentence; a sentence the sound shows is local survives its echoing
            // neighbours.
            for &i in &utterance {
                let e = &entries[i];
                if tokenize(&e.text).len() < SENTENCE_WORDS || signal(e.start_ms, e.end_ms) != Some(Signal::Local) {
                    echoed[i] = true;
                }
            }
        } else if utterance.len() > 1 {
            for &i in &utterance {
                let e = &entries[i];
                let spoken = tokenize(&e.text);
                if is_echo(&spoken, e.start_ms, e.end_ms, spoken.len() >= SENTENCE_WORDS) {
                    echoed[i] = true;
                }
            }
        }
    }
    echoed
}

/// Entries in time order without the microphone's echo of what the speakers played.
pub fn suppress_echo(entries: &[LiveEntry], signal: &dyn Fn(f64, f64) -> Option<Signal>) -> Vec<LiveEntry> {
    let echoed = find_echoed(entries, signal);
    let mut kept: Vec<LiveEntry> = entries
        .iter()
        .zip(echoed)
        .filter(|(_, echoed)| !echoed)
        .map(|(e, _)| e.clone())
        .collect();
    kept.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
    kept
}

fn round_span(start: f64, end: f64) -> (u64, u64) {
    (start.max(0.0).round() as u64, end.max(0.0).round() as u64)
}

/// The same, with the recording's sound asked once for every span it needs.
pub fn remove_echo(entries: &[LiveEntry]) -> Vec<LiveEntry> {
    let spans: Vec<(u64, u64)> = group_utterances(entries)
        .iter()
        .map(|u| round_span(entries[u[0]].start_ms, utterance_end(entries, u)))
        .chain(
            entries
                .iter()
                .filter(|e| e.source == MeetingSource::Microphone)
                .map(|e| round_span(e.start_ms, e.end_ms)),
        )
        .collect();
    let verdicts = get_echo_signals(&spans);
    let by_span: HashMap<(u64, u64), Option<Signal>> = spans
        .into_iter()
        .zip(verdicts.into_iter().chain(std::iter::repeat(None)))
        .collect();
    suppress_echo(entries, &|start, end| {
        by_span.get(&round_span(start, end)).copied().flatten()
    })
}

/// The entries as a transcript: one segment per entry, labelled by who said it.
pub fn make_live_transcript_result(entries: &[LiveEntry]) -> TranscriptResult {
    let segments: Vec<TranscriptSegment> = entries
        .iter()
        .map(|e| TranscriptSegment {
            speaker: Some(label_source(e.source).to_string()),
            ..TranscriptSegment::new(e.text.clone(), e.start_ms / 1_000.0, e.end_ms / 1_000.0)
        })
        .collect();
    TranscriptResult {
        text: segments.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" "),
        segments,
        words: Vec::new(),
    }
}

/// The in-call transcript as text a model reads: one line per entry, in time order, labelled by who spoke.
pub fn format_live_transcript(entries: &[LiveEntry]) -> String {
    let mut sorted: Vec<&LiveEntry> = entries.iter().collect();
    sorted.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
    sorted
        .iter()
        .map(|e| {
            let clock = if e.timed {
                format!("[{}] ", format_clock((e.start_ms / 1_000.0).floor()))
            } else {
                String::new()
            };
            format!("{clock}{}: {}", label_source(e.source), e.text)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The newest `chars` of `text`, from the start of a line.
pub fn take_latest(text: &str, chars: usize) -> String {
    let count = text.chars().count();
    if count <= chars {
        return text.to_string();
    }
    let tail: String = text.chars().skip(count - chars).collect();
    match tail.find('\n') {
        Some(line_start) => tail[line_start + 1..].to_string(),
        None => tail,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(source: MeetingSource, start_ms: f64, end_ms: f64, text: &str) -> LiveEntry {
        LiveEntry {
            source,
            start_ms,
            end_ms,
            text: text.into(),
            timed: false,
        }
    }

    use MeetingSource::{Microphone, System};

    #[test]
    fn the_sound_decides_first_bleed_is_dropped_local_speech_kept() {
        let entries = [
            entry(System, 1_000.0, 4_000.0, "Can everyone hear me now"),
            entry(Microphone, 1_200.0, 4_200.0, "can everyone hear me"),
        ];
        let sources: Vec<_> = suppress_echo(&entries, &|_, _| Some(Signal::Bleed))
            .iter()
            .map(|e| e.source)
            .collect();
        assert_eq!(sources, vec![System]);
        assert_eq!(suppress_echo(&entries, &|_, _| Some(Signal::Local)).len(), 2);
    }

    #[test]
    fn when_the_sound_cannot_tell_the_words_decide() {
        let entries = [
            entry(System, 1_000.0, 4_000.0, "Can everyone hear me now"),
            entry(Microphone, 1_200.0, 4_200.0, "can everyone here me"),
            entry(Microphone, 9_000.0, 10_000.0, "Yes, loud and clear"),
        ];
        let texts: Vec<_> = suppress_echo(&entries, &|_, _| None)
            .into_iter()
            .map(|e| e.text)
            .collect();
        assert_eq!(texts, vec!["Can everyone hear me now", "Yes, loud and clear"]);
    }

    #[test]
    fn a_sentence_the_sound_shows_is_local_survives_the_echo_next_to_it() {
        let entries = [
            entry(Microphone, 1_000.0, 2_000.0, "hear me now"),
            entry(Microphone, 2_300.0, 5_000.0, "I can hear you fine thanks"),
        ];
        let signal = |start: f64, _| Some(if start == 2_300.0 { Signal::Local } else { Signal::Bleed });
        let texts: Vec<_> = suppress_echo(&entries, &signal).into_iter().map(|e| e.text).collect();
        assert_eq!(texts, vec!["I can hear you fine thanks"]);
    }

    #[test]
    fn becomes_a_transcript_labelled_by_who_said_each_line() {
        let result = make_live_transcript_result(&[
            entry(Microphone, 0.0, 2_000.0, "Hi"),
            entry(System, 2_000.0, 3_500.0, "Hello"),
        ]);
        let mut hi = TranscriptSegment::new("Hi", 0.0, 2.0);
        hi.speaker = Some("You".into());
        let mut hello = TranscriptSegment::new("Hello", 2.0, 3.5);
        hello.speaker = Some("Others".into());
        assert_eq!(result.segments, vec![hi, hello]);
    }

    #[test]
    fn reads_as_labelled_lines_and_keeps_its_newest_part_from_a_line_start() {
        let mut timed = entry(System, 63_000.0, 64_000.0, "Later");
        timed.timed = true;
        let text = format_live_transcript(&[timed, entry(Microphone, 0.0, 1_000.0, "First")]);
        assert_eq!(text, "You: First\n[01:03] Others: Later");
        assert_eq!(take_latest(&text, 22), "[01:03] Others: Later");
    }
}
