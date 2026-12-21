//! A transcript as speaker turns: one speaker's lines under 3 s apart join within a chapter; 30 s of quiet is marked.

use serde::Serialize;

use crate::meetings::records::{MeetingDetail, SummaryRow, TranscriptRow};
use crate::search::TextRange;
use crate::transcription::meeting::read_row_segments;
use crate::transcription::types::TranscriptSegment;

/// Lines of one speaker closer than this join into one turn.
const JOIN_GAP_MS: i64 = 3_000;
/// Quiet this long before a turn is shown as a pause.
const PAUSE_MS: i64 = 30_000;

/// One speaker's stretch of talk, from `start_ms`, with the quiet before it when that was a pause.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct Turn {
    pub speaker: Option<String>,
    pub start_ms: i64,
    pub text: String,
    pub pause_before_ms: Option<i64>,
    /// The chapter it falls in (from that chapter's start to the next's); none before the first or without chapters.
    pub chapter: Option<usize>,
    /// Each line it joins, in order: where it sits in `text` and when it was said; none without timings (an import).
    pub lines: Vec<TurnLine>,
}

/// One line of a turn: its words' place in the turn's text, said from `start_ms`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct TurnLine {
    pub start_ms: i64,
    pub range: TextRange,
}

impl Turn {
    /// Adds a line said from `start_ms`, after a space when it follows another.
    fn add_line(&mut self, start_ms: i64, text: &str) {
        if !self.text.is_empty() {
            self.text.push(' ');
        }
        let start = self.text.len();
        self.text.push_str(text);
        let range = TextRange {
            start,
            end: self.text.len(),
        };
        self.lines.push(TurnLine { start_ms, range });
    }
}

/// The turns of timed segments, in order; a turn never runs across a chapter's start (`chapter_starts`, in order).
pub fn make_turns(segments: &[TranscriptSegment], chapter_starts: &[i64]) -> Vec<Turn> {
    let mut turns: Vec<Turn> = Vec::new();
    let mut last_end_ms: Option<i64> = None;
    for segment in segments {
        let text = segment.text.trim();
        if text.is_empty() {
            continue;
        }
        let start_ms = to_ms(segment.start_second);
        let chapter = chapter_starts
            .iter()
            .filter(|start| **start <= start_ms)
            .count()
            .checked_sub(1);
        let gap = last_end_ms.map(|end| start_ms - end);
        // The furthest end so far: a short line inside a long one doesn't open a false gap.
        let end_ms = to_ms(segment.end_second);
        last_end_ms = Some(last_end_ms.map_or(end_ms, |end| end.max(end_ms)));
        let joins = turns.last().is_some_and(|turn| {
            turn.speaker == segment.speaker && turn.chapter == chapter && gap.is_some_and(|gap| gap < JOIN_GAP_MS)
        });
        if !joins {
            turns.push(Turn {
                speaker: segment.speaker.clone(),
                start_ms,
                text: String::new(),
                pause_before_ms: gap.filter(|gap| *gap >= PAUSE_MS),
                chapter,
                lines: Vec::new(),
            });
        }
        if let Some(turn) = turns.last_mut() {
            turn.add_line(start_ms, text);
        }
    }
    turns
}

/// The turns a meeting's detail carries; the rest are read a page at a time (`get_meeting_turns`).
pub const FIRST_TURNS: usize = 100;

/// A stretch of a transcript's turns and how many it has in all.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct TurnPage {
    pub turns: Vec<Turn>,
    pub total: usize,
}

impl TurnPage {
    /// Turns `from..from + limit` of `turns`, and their count.
    pub fn new(turns: Vec<Turn>, from: usize, limit: usize) -> Self {
        let total = turns.len();
        Self {
            turns: turns.into_iter().skip(from).take(limit).collect(),
            total,
        }
    }
}

impl MeetingDetail {
    /// Its transcript as turns, split at its chapters; a transcript with no timings (an import) is one turn of its text.
    pub fn read_turns(&self) -> Vec<Turn> {
        let starts = read_chapter_starts(self.summary.as_ref());
        self.transcript
            .as_ref()
            .map(|transcript| transcript.read_turns(&starts))
            .unwrap_or_default()
    }
}

/// Where a summary's chapters start, in order; none without a summary.
pub fn read_chapter_starts(summary: Option<&SummaryRow>) -> Vec<i64> {
    summary
        .map(|summary| summary.read_chapters().iter().map(|chapter| chapter.start_ms).collect())
        .unwrap_or_default()
}

impl TranscriptRow {
    /// The transcript as turns split at `chapter_starts`; one with no timings (an import) is one turn of its text.
    pub fn read_turns(&self, chapter_starts: &[i64]) -> Vec<Turn> {
        let turns = make_turns(&read_row_segments(self), chapter_starts);
        let text = self.text.trim();
        if turns.is_empty() && !text.is_empty() {
            return vec![Turn {
                speaker: None,
                start_ms: 0,
                text: text.to_string(),
                pause_before_ms: None,
                chapter: None,
                lines: Vec::new(),
            }];
        }
        turns
    }
}

fn to_ms(seconds: f64) -> i64 {
    (seconds * 1000.0).round() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(speaker: &str, start: f64, end: f64, text: &str) -> TranscriptSegment {
        TranscriptSegment {
            speaker: Some(speaker.into()),
            ..TranscriptSegment::new(text, start, end)
        }
    }

    // T1: one speaker's close lines join, a new speaker or a 3 s gap starts a turn, 30 s of quiet is a pause.
    #[test]
    fn segments_become_turns_by_one_rule() {
        let turns = make_turns(
            &[
                said("You", 0.0, 2.0, "So the plan"),
                said("You", 3.0, 4.0, "is the fifteenth."),
                said("Others", 4.5, 6.0, "Yes."),
                said("Others", 10.0, 11.0, "Legal has it."),
                said("You", 45.0, 60.0, "Okay."),
                said("Others", 50.0, 51.0, "Mm."),
                said("You", 62.0, 63.0, "Then Friday."),
                said("You", 47.5, 48.0, "  "),
            ],
            &[],
        );
        let shape: Vec<(&str, i64, &str, Option<i64>)> = turns
            .iter()
            .map(|t| {
                (
                    t.speaker.as_deref().unwrap_or(""),
                    t.start_ms,
                    t.text.as_str(),
                    t.pause_before_ms,
                )
            })
            .collect();
        assert_eq!(
            shape,
            [
                ("You", 0, "So the plan is the fifteenth.", None),
                ("Others", 4_500, "Yes.", None),
                ("Others", 10_000, "Legal has it.", None),
                ("You", 45_000, "Okay.", Some(34_000)),
                ("Others", 50_000, "Mm.", None),
                ("You", 62_000, "Then Friday.", None),
            ]
        );
    }

    // T2: a chapter's start splits one speaker's talk; each turn knows its chapter, none before the first.
    #[test]
    fn a_turn_never_runs_across_a_chapters_start() {
        let turns = make_turns(
            &[
                said("Others", 0.0, 2.0, "Welcome."),
                said("Others", 2.5, 5.0, "First, the release."),
                said("Others", 5.5, 8.0, "It shipped."),
                said("Others", 8.5, 10.0, "Next, the watch."),
            ],
            &[2_000, 8_500],
        );
        let shape: Vec<(i64, &str, Option<usize>)> =
            turns.iter().map(|t| (t.start_ms, t.text.as_str(), t.chapter)).collect();
        assert_eq!(
            shape,
            [
                (0, "Welcome.", None),
                (2_500, "First, the release. It shipped.", Some(0)),
                (8_500, "Next, the watch.", Some(1)),
            ]
        );
    }

    // T3: each joined line keeps its place in the turn's text and when it was said, for the player to mark.
    #[test]
    fn a_turn_knows_where_each_line_sits() {
        let turns = make_turns(
            &[
                said("You", 0.0, 2.0, "So the plan"),
                said("You", 3.0, 4.0, " is the fifteenth. "),
            ],
            &[],
        );
        let lines: Vec<(i64, &str)> = turns[0]
            .lines
            .iter()
            .map(|line| (line.start_ms, &turns[0].text[line.range.start..line.range.end]))
            .collect();
        assert_eq!(lines, [(0, "So the plan"), (3_000, "is the fifteenth.")]);
    }
}
