//! A transcript as speaker turns: one speaker's lines under 3 s apart join; 30 s or more of quiet is marked.

use serde::Serialize;

use crate::meetings::records::{MeetingDetail, TranscriptRow};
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
}

/// The turns of timed segments, in order.
pub fn make_turns(segments: &[TranscriptSegment]) -> Vec<Turn> {
    let mut turns: Vec<Turn> = Vec::new();
    let mut last_end_ms: Option<i64> = None;
    for segment in segments {
        let text = segment.text.trim();
        if text.is_empty() {
            continue;
        }
        let start_ms = to_ms(segment.start_second);
        let gap = last_end_ms.map(|end| start_ms - end);
        // The furthest end so far: a short line inside a long one doesn't open a false gap.
        let end_ms = to_ms(segment.end_second);
        last_end_ms = Some(last_end_ms.map_or(end_ms, |end| end.max(end_ms)));
        match turns.last_mut() {
            Some(turn) if turn.speaker == segment.speaker && gap.is_some_and(|gap| gap < JOIN_GAP_MS) => {
                turn.text.push(' ');
                turn.text.push_str(text);
            }
            _ => turns.push(Turn {
                speaker: segment.speaker.clone(),
                start_ms,
                text: text.to_string(),
                pause_before_ms: gap.filter(|gap| *gap >= PAUSE_MS),
            }),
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
    /// Its transcript as turns; a transcript with no timings (an import) is one turn of its text.
    pub fn read_turns(&self) -> Vec<Turn> {
        self.transcript
            .as_ref()
            .map(TranscriptRow::read_turns)
            .unwrap_or_default()
    }
}

impl TranscriptRow {
    /// The transcript as turns; one with no timings (an import) is one turn of its text.
    pub fn read_turns(&self) -> Vec<Turn> {
        let turns = make_turns(&read_row_segments(self));
        let text = self.text.trim();
        if turns.is_empty() && !text.is_empty() {
            return vec![Turn {
                speaker: None,
                start_ms: 0,
                text: text.to_string(),
                pause_before_ms: None,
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
        let turns = make_turns(&[
            said("You", 0.0, 2.0, "So the plan"),
            said("You", 3.0, 4.0, "is the fifteenth."),
            said("Others", 4.5, 6.0, "Yes."),
            said("Others", 10.0, 11.0, "Legal has it."),
            said("You", 45.0, 60.0, "Okay."),
            said("Others", 50.0, 51.0, "Mm."),
            said("You", 62.0, 63.0, "Then Friday."),
            said("You", 47.5, 48.0, "  "),
        ]);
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
}
