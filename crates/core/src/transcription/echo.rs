//! The in-call transcript without the microphone's echo of the speakers: the sound decides first, then the words.

use std::cell::RefCell;
use std::collections::HashMap;

use super::format::format_clock;
use super::track::LiveEntry;
use super::types::{TranscriptResult, TranscriptSegment};
use crate::recording::{MeetingSource, Signal, get_echo_signals};

const WINDOW_MS: f64 = 1_500.0;
const UTTERANCE_GAP_MS: f64 = 700.0;
const SENTENCE_WORDS: usize = 3;
const SIMILARITY: f64 = 0.6;
/// A line is searched for someone speaking here this much at a time.
const MOMENT_MS: usize = 1_000;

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
pub(super) fn tokens_match(left: &str, right: &str) -> bool {
    if left == right {
        return true;
    }
    let (left, right): (Vec<char>, Vec<char>) = (left.chars().collect(), right.chars().collect());
    if left.len() < 3 || right.len() < 3 {
        return false;
    }
    1.0 - measure_edit_distance(&left, &right) as f64 / left.len().max(right.len()) as f64 >= SIMILARITY
}

/// The other side's words around a span.
fn list_remote(start_ms: f64, end_ms: f64, system: &[&LiveEntry]) -> Vec<String> {
    let (from, to) = (start_ms - WINDOW_MS, end_ms + WINDOW_MS);
    system
        .iter()
        .filter(|e| e.start_ms < to && from < e.end_ms)
        .flat_map(|e| tokenize(&e.text))
        .collect()
}

/// The share of `spoken` that the other side's speech around it contains.
fn score_echo(spoken: &[String], start_ms: f64, end_ms: f64, system: &[&LiveEntry]) -> f64 {
    let remote = list_remote(start_ms, end_ms, system);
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

/// The microphone entries that echo the other side: the sound decides; undecided, the words do.
fn find_echoed(entries: &[LiveEntry], system: &[&LiveEntry], signal: &dyn Fn(f64, f64) -> Option<Signal>) -> Vec<bool> {
    let is_echo = |spoken: &[String], start: f64, end: f64, judge_words: bool| match signal(start, end) {
        Some(verdict) => verdict == Signal::Bleed,
        None => judge_words && score_echo(spoken, start, end, system) >= SIMILARITY,
    };
    let mut echoed = vec![false; entries.len()];
    for utterance in group_utterances(entries) {
        let spoken: Vec<String> = utterance.iter().flat_map(|&i| tokenize(&entries[i].text)).collect();
        let start = entries[utterance[0]].start_ms;
        if is_echo(&spoken, start, utterance_end(entries, &utterance), true) {
            // Bleed can run into the user's own sentence; one the sound shows is local survives its echoing neighbours.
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

/// The words of `text` that aren't `remote`'s, matched in the order both were said.
fn drop_remote_words(text: &str, remote: &[String]) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let heard: Vec<String> = words.iter().map(|word| tokenize(word).concat()).collect();
    // `shared[i][j]`: the most words `heard[i..]` and `remote[j..]` share in order.
    let mut shared = vec![vec![0usize; remote.len() + 1]; heard.len() + 1];
    for i in (0..heard.len()).rev() {
        for j in (0..remote.len()).rev() {
            shared[i][j] = if tokens_match(&heard[i], &remote[j]) {
                shared[i + 1][j + 1] + 1
            } else {
                shared[i + 1][j].max(shared[i][j + 1])
            };
        }
    }
    let (mut kept, mut j) = (Vec::new(), 0);
    for (i, word) in words.iter().enumerate() {
        // Remote words passed over without losing a match.
        while j < remote.len() && !tokens_match(&heard[i], &remote[j]) && shared[i][j] == shared[i][j + 1] {
            j += 1;
        }
        if j < remote.len() && tokens_match(&heard[i], &remote[j]) {
            j += 1;
        } else {
            kept.push((*word).to_string());
        }
    }
    kept
}

/// What someone here said over the speakers in an echoed `line`: its other words, where the sound shows them speaking.
fn find_own_words(
    line: &LiveEntry,
    system: &[&LiveEntry],
    signal: &dyn Fn(f64, f64) -> Option<Signal>,
) -> Option<LiveEntry> {
    let own_words = || drop_remote_words(&line.text, &list_remote(line.start_ms, line.end_ms, system));
    let is_local = |start: f64, end: f64| signal(start, end) == Some(Signal::Local);
    let words = match signal(line.start_ms, line.end_ms) {
        Some(Signal::Bleed) => return None,
        Some(Signal::Local) => own_words(),
        None => {
            let moment = MOMENT_MS as f64;
            let mut starts = (line.start_ms as usize..line.end_ms as usize).step_by(MOMENT_MS);
            let spoke = starts.any(|start| is_local(start as f64, start as f64 + moment));
            // A word or two may be the echo misheard.
            Some(own_words()).filter(|words| spoke && words.len() >= SENTENCE_WORDS)?
        }
    };
    (!words.is_empty()).then(|| LiveEntry {
        text: words.join(" "),
        ..line.clone()
    })
}

/// Entries in time order without the microphone's echo of what the speakers played; words said over it stay.
pub fn suppress_echo(entries: &[LiveEntry], signal: &dyn Fn(f64, f64) -> Option<Signal>) -> Vec<LiveEntry> {
    let system: Vec<&LiveEntry> = entries.iter().filter(|e| e.source == MeetingSource::System).collect();
    let echoed = find_echoed(entries, &system, signal);
    let mut kept: Vec<LiveEntry> = entries
        .iter()
        .zip(echoed)
        .filter_map(|(line, echoed)| match echoed {
            true => find_own_words(line, &system, signal),
            false => Some(line.clone()),
        })
        .collect();
    kept.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
    kept
}

fn round_span(start: f64, end: f64) -> (u64, u64) {
    (start.max(0.0).round() as u64, end.max(0.0).round() as u64)
}

/// The same by the recording's sound, asked once for each span.
pub fn remove_echo(entries: &[LiveEntry]) -> Vec<LiveEntry> {
    let verdicts: RefCell<HashMap<(u64, u64), Option<Signal>>> = RefCell::default();
    suppress_echo(entries, &|start, end| {
        let span = round_span(start, end);
        let ask = || get_echo_signals(&[span]).into_iter().next().flatten();
        *verdicts.borrow_mut().entry(span).or_insert_with(ask)
    })
}

/// `lines` without their echo of the other side, whose words include `system`'s: lines kept apart from these.
pub(super) fn remove_echo_beside(lines: &[LiveEntry], system: &[LiveEntry]) -> Vec<LiveEntry> {
    if !lines.iter().any(|line| line.source == MeetingSource::Microphone) {
        return lines.to_vec();
    }
    let mut kept = remove_echo(&[lines, system].concat());
    kept.retain(|line| !system.contains(line));
    kept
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

    // What you say over the speakers goes with their echo.
    #[test]
    fn words_said_over_the_speakers_stay_and_their_echo_goes() {
        let line = |text| {
            [
                entry(
                    System,
                    0.0,
                    9_000.0,
                    "we export the videos in standard ways for the whole team",
                ),
                entry(Microphone, 0.0, 9_000.0, text),
            ]
        };
        let hear = |text, spoke_ms: Option<f64>| -> Vec<String> {
            let signal = |start: f64, end: f64| {
                let spoke = spoke_ms.is_some_and(|at| end - start <= 1_000.0 && start <= at && at < end);
                spoke.then_some(Signal::Local)
            };
            let kept = suppress_echo(&line(text), &signal).into_iter();
            kept.filter(|e| e.source == Microphone).map(|e| e.text).collect()
        };
        let over = "we export the videos wait call the plumber in standard ways for the whole team";
        assert_eq!(hear(over, Some(4_500.0)), ["wait call the plumber"]);
        // Nobody spoke here: words that differ are the echo misheard.
        assert!(hear("we export five videos in standard waves for a whole team", None).is_empty());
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
