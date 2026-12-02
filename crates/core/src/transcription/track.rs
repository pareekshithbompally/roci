//! One side's in-call transcript, built chunk by chunk: a chunk's timed words join the side's open words at its overlap,
//! word by word, and sentences no later chunk can change become lines; a model without word times gives its segments as
//! lines, joined at the overlap by its repeated words.

use serde::{Deserialize, Serialize};

use super::types::{TranscriptResult, TranscriptSegment};
use crate::recording::MeetingSource;

/// A hard-cut chunk's re-heard start: without word times, its first `MIN_WORDS`–`MAX_WORDS` words repeating the
/// previous line are dropped; with them, the chunks join at a word both heard within `ANCHOR_MS` of each other inside
/// the overlap. A sentence ends at . ? ! or a pause of `SENTENCE_PAUSE_MS`.
const MAX_WORDS: usize = 12;
const MIN_WORDS: usize = 2;
const ANCHOR_MS: f64 = 300.0;
const SENTENCE_PAUSE_MS: f64 = 600.0;

/// One transcribed line of one source, on the recording's timeline (ms).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct LiveEntry {
    pub source: MeetingSource,
    pub start_ms: f64,
    pub end_ms: f64,
    pub text: String,
    /// The model gave this line's own times; otherwise it spans its chunk and shows no time of its own.
    pub timed: bool,
}

/// A word on the recording's clock (ms).
#[derive(Debug, Clone, PartialEq)]
struct Word {
    text: String,
    start_ms: f64,
    end_ms: f64,
}

#[derive(Debug, Clone)]
pub struct TrackTranscript {
    pub source: MeetingSource,
    /// The lines no later chunk changes.
    pub entries: Vec<LiveEntry>,
    /// Words of a sentence the next chunk can still change: one that runs into its overlap.
    words: Vec<Word>,
    /// Recording time before which lines are final.
    settled_ms: f64,
}

/// Where a chunk sits on the recording's clock (ms).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChunkSpan {
    pub start_ms: f64,
    pub end_ms: f64,
    pub overlap_ms: f64,
    pub tail_ms: f64,
}

fn ends_sentence(text: &str) -> bool {
    text.ends_with(['.', '?', '!'])
}

impl TrackTranscript {
    /// A side's transcript, starting from the lines it already has.
    pub fn new(source: MeetingSource, entries: Vec<LiveEntry>) -> Self {
        let settled_ms = entries.iter().map(|e| e.end_ms).fold(0.0, f64::max);
        Self {
            source,
            entries,
            words: Vec::new(),
            settled_ms,
        }
    }
}

fn normalize_word(word: &str) -> String {
    word.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// How many words (two to twelve) at the start of `next` repeat the end of `previous`.
fn count_repeated_prefix(previous: &[String], next: &[String]) -> usize {
    let most = previous.len().min(next.len()).min(MAX_WORDS);
    (MIN_WORDS..=most)
        .rev()
        .find(|&count| previous[previous.len() - count..] == next[..count])
        .unwrap_or(0)
}

/// `next` without its first words that repeat the end of `previous`.
fn strip_repeated_prefix(previous: &str, next: &str) -> String {
    let next_words: Vec<&str> = next.split_whitespace().collect();
    let previous: Vec<String> = previous.split_whitespace().map(normalize_word).collect();
    let normalized: Vec<String> = next_words.iter().map(|w| normalize_word(w)).collect();
    next_words[count_repeated_prefix(&previous, &normalized)..].join(" ")
}

/// A word both chunks heard inside their overlap at nearly the same time, nearest the overlap's middle: the earlier chunk
/// keeps it and the words before it, the later supplies what follows. How many open words to keep and incoming words to
/// skip.
fn find_seam_anchor(
    previous: &[Word],
    incoming: &[Word],
    overlap_start_ms: f64,
    overlap_ms: f64,
) -> Option<(usize, usize)> {
    let middle = overlap_start_ms + overlap_ms / 2.0;
    let in_overlap = |w: &Word| w.start_ms >= overlap_start_ms && w.start_ms < overlap_start_ms + overlap_ms;
    let mut best: Option<(f64, usize, usize)> = None;
    for (kept, old) in previous.iter().enumerate() {
        let text = normalize_word(&old.text);
        if !in_overlap(old) || text.is_empty() {
            continue;
        }
        for (skipped, word) in incoming.iter().enumerate() {
            if !in_overlap(word)
                || (old.start_ms - word.start_ms).abs() > ANCHOR_MS
                || normalize_word(&word.text) != text
            {
                continue;
            }
            let distance = (old.start_ms - middle).abs();
            if best.is_none_or(|(d, _, _)| distance < d) {
                best = Some((distance, kept + 1, skipped + 1));
            }
        }
    }
    best.map(|(_, kept, skipped)| (kept, skipped))
}

/// Word ranges of each sentence: a sentence ends after . ? ! or before a pause.
fn group_sentences(words: &[Word]) -> Vec<(usize, usize)> {
    let mut groups: Vec<(usize, usize)> = Vec::new();
    for (index, word) in words.iter().enumerate() {
        match groups.last_mut() {
            Some(group)
                if !ends_sentence(&words[group.1 - 1].text)
                    && word.start_ms
                        - words[group.0..group.1]
                            .iter()
                            .map(|w| w.end_ms)
                            .fold(f64::MIN, f64::max)
                        < SENTENCE_PAUSE_MS =>
            {
                group.1 = index + 1;
            }
            _ => groups.push((index, index + 1)),
        }
    }
    groups
}

/// Moves sentences no later chunk can change into the lines: every one when nothing overlaps the next chunk, else those
/// wholly before `seam_ms` and closed by punctuation or a later sentence.
fn publish_sentences(track: &mut TrackTranscript, seam_ms: f64, all: bool) {
    let groups = group_sentences(&track.words);
    let before_seam = |w: &Word| w.start_ms < seam_ms;
    let closed = |index: usize| {
        let (start, end) = groups[index];
        track.words[start..end].iter().all(before_seam)
            && (ends_sentence(&track.words[end - 1].text)
                || groups
                    .get(index + 1)
                    .is_some_and(|next| before_seam(&track.words[next.0])))
    };
    let mut published = if all { groups.len() } else { 0 };
    while !all && published < groups.len() && closed(published) {
        published += 1;
    }
    let cut = groups.get(published).map_or(track.words.len(), |g| g.0);
    let words: Vec<Word> = track.words.drain(..cut).collect();
    for &(start, end) in &groups[..published] {
        let sentence = &words[start..end];
        track.entries.push(LiveEntry {
            source: track.source,
            start_ms: sentence[0].start_ms,
            end_ms: sentence.iter().map(|w| w.end_ms).fold(f64::MIN, f64::max),
            text: sentence.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "),
            timed: true,
        });
    }
}

/// Joins a chunk's timed words at the seam word by word, so a sentence across a hard cut keeps every word from one side
/// or the other.
fn accept_words(track: &mut TrackTranscript, chunk: ChunkSpan, words: &[TranscriptSegment]) {
    let duration = chunk.end_ms - chunk.start_ms;
    let mut incoming: Vec<Word> = words
        .iter()
        .filter_map(|w| {
            let text = w.text.trim();
            let start = (w.start_second * 1_000.0).max(0.0).min(duration);
            let end = (w.end_second * 1_000.0).max(start).min(duration);
            (!text.is_empty()).then(|| Word {
                text: text.to_string(),
                start_ms: chunk.start_ms + start,
                end_ms: chunk.start_ms + end,
            })
        })
        .collect();
    if chunk.overlap_ms > 0.0 {
        match find_seam_anchor(&track.words, &incoming, chunk.start_ms, chunk.overlap_ms) {
            Some((kept, skipped)) => {
                track.words.truncate(kept);
                incoming.drain(..skipped);
            }
            None => {
                let seam = chunk.start_ms + chunk.overlap_ms / 2.0;
                track.words.retain(|w| w.start_ms < seam);
                incoming.retain(|w| w.start_ms >= seam);
                let previous: Vec<String> = if track.words.is_empty() {
                    track
                        .entries
                        .last()
                        .map(|e| e.text.split_whitespace().map(normalize_word).collect())
                        .unwrap_or_default()
                } else {
                    track.words.iter().map(|w| normalize_word(&w.text)).collect()
                };
                let next: Vec<String> = incoming.iter().map(|w| normalize_word(&w.text)).collect();
                incoming.drain(..count_repeated_prefix(&previous, &next));
            }
        }
    }
    track.words.extend(incoming);
}

/// A model without word times: its timed segments (or its text over the chunk) as lines, the overlap's re-heard words
/// dropped.
fn accept_segments(track: &mut TrackTranscript, chunk: ChunkSpan, result: &TranscriptResult) {
    let duration = chunk.end_ms - chunk.start_ms;
    let at = |second: f64| (second * 1_000.0).max(0.0).min(duration);
    let segmented = !result.segments.is_empty()
        && result
            .segments
            .iter()
            .all(|s| s.text.trim().is_empty() || at(s.end_second) > at(s.start_second));
    let text = if segmented || !result.text.trim().is_empty() {
        result.text.trim().to_string()
    } else {
        result
            .segments
            .iter()
            .map(|s| s.text.trim())
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let line = |start_ms: f64, end_ms: f64, text: &str, timed: bool| LiveEntry {
        source: track.source,
        start_ms,
        end_ms,
        text: text.to_string(),
        timed,
    };
    let mut incoming: Vec<LiveEntry> = if segmented {
        result
            .segments
            .iter()
            .filter(|s| !s.text.trim().is_empty() && at(s.end_second) > at(s.start_second))
            .map(|s| {
                line(
                    chunk.start_ms + at(s.start_second),
                    chunk.start_ms + at(s.end_second),
                    s.text.trim(),
                    true,
                )
            })
            .collect()
    } else if text.is_empty() {
        Vec::new()
    } else {
        vec![line(chunk.start_ms, chunk.end_ms, &text, false)]
    };
    if chunk.overlap_ms > 0.0 {
        if segmented {
            let seam = chunk.start_ms + chunk.overlap_ms / 2.0;
            track.entries.retain(|e| e.start_ms < seam);
            incoming.retain(|e| e.start_ms >= seam);
        }
        if let (Some(previous), Some(first)) = (track.entries.last(), incoming.first_mut()) {
            first.text = strip_repeated_prefix(&previous.text, &first.text);
        }
        incoming.retain(|e| !e.text.is_empty());
    }
    track.entries.extend(incoming);
}

/// Publishes every open word, as when no chunk follows.
pub fn finish_track(track: &mut TrackTranscript) {
    if !track.words.is_empty() {
        let heard_until = track.words.iter().map(|w| w.end_ms).fold(f64::MIN, f64::max);
        track.settled_ms = track.settled_ms.max(heard_until + 1.0);
    }
    let settled = track.settled_ms;
    publish_sentences(track, settled, true);
}

/// Takes a transcribed chunk: its words when the model gives them (or, with words still open, an empty chunk), else its
/// segments.
pub fn accept_chunk(track: &mut TrackTranscript, chunk: ChunkSpan, result: &TranscriptResult) {
    let next_seam = chunk.end_ms - chunk.tail_ms / 2.0;
    track.settled_ms = track.settled_ms.max(next_seam);
    let heard = !result.segments.is_empty() || !result.text.trim().is_empty();
    if !result.words.is_empty() || (!heard && !track.words.is_empty()) {
        accept_words(track, chunk, &result.words);
        publish_sentences(track, next_seam, chunk.tail_ms == 0.0);
        return;
    }
    // a model without word times took over mid-track
    finish_track(track);
    accept_segments(track, chunk, result);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Words of a chunk, timed in seconds from the chunk's start.
    fn heard(words: &[(&str, f64, f64)]) -> TranscriptResult {
        TranscriptResult {
            text: words.iter().map(|w| w.0).collect::<Vec<_>>().join(" "),
            segments: vec![TranscriptSegment::new("x", 0.0, 1.0)],
            words: words
                .iter()
                .map(|(text, start, end)| TranscriptSegment::new(*text, *start, *end))
                .collect(),
        }
    }

    fn span(start_ms: f64, end_ms: f64, overlap_ms: f64, tail_ms: f64) -> ChunkSpan {
        ChunkSpan {
            start_ms,
            end_ms,
            overlap_ms,
            tail_ms,
        }
    }

    fn texts(track: &TrackTranscript) -> Vec<&str> {
        track.entries.iter().map(|e| e.text.as_str()).collect()
    }

    #[test]
    fn publishes_finished_sentences_each_timed_from_its_first_word() {
        let mut track = TrackTranscript::new(MeetingSource::Microphone, vec![]);
        accept_chunk(
            &mut track,
            span(0.0, 6_000.0, 0.0, 0.0),
            &heard(&[
                ("Ship", 1.0, 1.3),
                ("it.", 1.3, 1.6),
                ("Friday", 3.0, 3.4),
                ("works.", 3.4, 3.9),
            ]),
        );
        let lines: Vec<(f64, &str)> = track.entries.iter().map(|e| (e.start_ms, e.text.as_str())).collect();
        assert_eq!(lines, vec![(1_000.0, "Ship it."), (3_000.0, "Friday works.")]);
    }

    #[test]
    fn a_sentence_into_the_next_chunks_overlap_stays_open_then_joins_at_a_word_both_heard() {
        let mut track = TrackTranscript::new(MeetingSource::Microphone, vec![]);
        // hard cut at 10 s; the next chunk starts at 8 s and hears 8–10 s again
        accept_chunk(
            &mut track,
            span(0.0, 10_000.0, 0.0, 2_000.0),
            &heard(&[
                ("We", 7.0, 7.2),
                ("ship", 7.3, 7.9),
                ("the", 8.2, 8.5),
                ("beta", 8.9, 9.3),
                ("on", 9.5, 9.9),
            ]),
        );
        assert!(track.entries.is_empty());
        accept_chunk(
            &mut track,
            span(8_000.0, 14_000.0, 2_000.0, 0.0),
            &heard(&[
                ("the", 0.2, 0.5),
                ("beta", 0.9, 1.3),
                ("on", 1.5, 1.9),
                ("Friday.", 2.0, 2.6),
            ]),
        );
        assert_eq!(texts(&track), vec!["We ship the beta on Friday."]);
    }

    #[test]
    fn stop_publishes_what_is_still_open() {
        let mut track = TrackTranscript::new(MeetingSource::System, vec![]);
        accept_chunk(
            &mut track,
            span(0.0, 10_000.0, 0.0, 2_000.0),
            &heard(&[("Almost", 8.5, 9.0), ("there", 9.2, 9.8)]),
        );
        assert!(track.entries.is_empty());
        finish_track(&mut track);
        assert_eq!(texts(&track), vec!["Almost there"]);
    }

    #[test]
    fn a_model_without_word_times_gives_its_segments_the_overlaps_repeated_words_dropped() {
        let mut track = TrackTranscript::new(MeetingSource::Microphone, vec![]);
        accept_chunk(
            &mut track,
            span(0.0, 10_000.0, 0.0, 2_000.0),
            &TranscriptResult::from_text("we ship on Friday if QA"),
        );
        accept_chunk(
            &mut track,
            span(8_000.0, 14_000.0, 2_000.0, 0.0),
            &TranscriptResult::from_text("Friday if QA signs off"),
        );
        assert_eq!(texts(&track), vec!["we ship on Friday if QA", "signs off"]);
    }

    #[test]
    fn carries_on_from_the_lines_it_kept() {
        let kept = vec![LiveEntry {
            source: MeetingSource::Microphone,
            start_ms: 0.0,
            end_ms: 4_000.0,
            text: "Before.".into(),
            timed: true,
        }];
        let mut track = TrackTranscript::new(MeetingSource::Microphone, kept);
        accept_chunk(
            &mut track,
            span(12_000.0, 18_000.0, 0.0, 0.0),
            &heard(&[("After.", 1.0, 1.5)]),
        );
        assert_eq!(texts(&track), vec!["Before.", "After."]);
    }
}
