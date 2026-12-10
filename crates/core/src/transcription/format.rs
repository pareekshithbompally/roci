//! A transcript as text: timed segments as `[mm:ss] speaker: text` lines, and dictated text without the engine's
//! non-speech markers.

use super::types::{StoredSegment, TranscriptResult, TranscriptSegment};
use crate::Result;
use crate::meetings::records::NewTranscript;

/// `mm:ss` (minutes keep counting past an hour), each part rounded down.
pub fn format_clock(seconds: f64) -> String {
    let pad = |n: f64| format!("{:02}", n.floor() as i64);
    format!("{}:{}", pad(seconds / 60.0), pad(seconds % 60.0))
}

/// Seconds from `mm:ss` or `h:mm:ss`, bracketed as a transcript line writes it or not; None for anything else.
pub fn parse_clock(text: &str) -> Option<f64> {
    let parts: Vec<f64> = text
        .trim()
        .trim_matches(['[', ']'])
        .split(':')
        .map(|part| part.parse::<f64>().ok())
        .collect::<Option<_>>()?;
    match parts[..] {
        [minutes, seconds] => Some(minutes * 60.0 + seconds),
        [hours, minutes, seconds] => Some(hours * 3600.0 + minutes * 60.0 + seconds),
        _ => None,
    }
}

/// The transcript text to save and its segments: one `[mm:ss] speaker: text` line per segment, or the plain text when
/// the result has no segments.
pub fn format_transcript(result: &TranscriptResult) -> (String, Vec<TranscriptSegment>) {
    if result.segments.is_empty() {
        return (result.text.clone(), Vec::new());
    }
    let formatted = result
        .segments
        .iter()
        .map(|seg| match &seg.speaker {
            Some(speaker) => format!("[{}] {speaker}: {}", format_clock(seg.start_second), seg.text),
            None => format!("[{}] {}", format_clock(seg.start_second), seg.text),
        })
        .collect::<Vec<_>>()
        .join("\n");
    (formatted, result.segments.clone())
}

/// A transcript as a meeting stores it: the formatted text, and its segments as the column keeps them (none when the
/// result has no segments). `model`: the speech model that wrote it, when one did.
pub fn make_stored_transcript(result: &TranscriptResult, model: Option<String>) -> Result<NewTranscript> {
    let (text, segments) = format_transcript(result);
    let stored: Vec<StoredSegment> = segments.iter().map(StoredSegment::from).collect();
    Ok(NewTranscript {
        text,
        language: None,
        model,
        segments: if stored.is_empty() {
            None
        } else {
            Some(serde_json::to_string(&stored)?)
        },
    })
}

/// The length of a non-speech marker some engines emit for sound they heard (`<noise>`, `[BLANK_AUDIO]`, `[MUSIC]`)
/// starting at `text[0]`: `<…>` without a `<` or `>` inside, or `[…]` of capitals, `_` and spaces.
fn match_non_speech_tag(text: &[char]) -> Option<usize> {
    let (open, close) = match text.first()? {
        '<' => ('<', '>'),
        '[' => ('[', ']'),
        _ => return None,
    };
    for (i, &c) in text.iter().enumerate().skip(1) {
        if c == close {
            return (open == '<' || i > 1).then_some(i + 1);
        }
        let inside = if open == '<' {
            c != '<'
        } else {
            c.is_ascii_uppercase() || c == '_' || c == ' '
        };
        if !inside {
            return None;
        }
    }
    None
}

/// Dictated text without the engine's non-speech markers; empty when nothing was said.
pub fn strip_non_speech(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut kept = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        match match_non_speech_tag(&chars[i..]) {
            Some(len) => {
                kept.push(' ');
                i += len;
            }
            None => {
                kept.push(chars[i]);
                i += 1;
            }
        }
    }
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    // A chapter's start, as the model copies a transcript time, reads back to the second; anything else is no time.
    #[test]
    fn a_transcript_time_reads_back_as_seconds() {
        let cases = [
            ("03:19", Some(199.0)),
            ("75:02", Some(4502.0)),
            ("1:02:03", Some(3723.0)),
            ("[03:19]", Some(199.0)),
            ("soon", None),
            ("", None),
        ];
        for (text, seconds) in cases {
            assert_eq!(parse_clock(text), seconds, "{text}");
        }
        assert_eq!(parse_clock(&format_clock(4502.0)), Some(4502.0));
    }

    #[test]
    fn drops_a_lone_noise_marker() {
        assert_eq!(strip_non_speech("<noise>"), "");
    }

    #[test]
    fn drops_engine_markers_around_speech() {
        assert_eq!(
            strip_non_speech("[BLANK_AUDIO] hello <noise> there [MUSIC]"),
            "hello there"
        );
    }

    #[test]
    fn keeps_ordinary_brackets_in_speech() {
        assert_eq!(strip_non_speech("item [a] and (b)"), "item [a] and (b)");
    }

    #[test]
    fn formats_segments_as_timed_lines_with_their_speaker() {
        let mut first = TranscriptSegment::new("We ship Friday?", 0.2, 2.8);
        first.speaker = Some("You".into());
        let second = TranscriptSegment::new("Friday works.", 63.1, 65.6);
        let result = TranscriptResult {
            text: String::new(),
            segments: vec![first, second],
            words: vec![],
        };
        let (formatted, segments) = format_transcript(&result);
        assert_eq!(formatted, "[00:00] You: We ship Friday?\n[01:03] Friday works.");
        assert_eq!(segments.len(), 2);
    }

    #[test]
    fn plain_text_stays_plain() {
        let (formatted, segments) = format_transcript(&TranscriptResult::from_text("hello"));
        assert_eq!((formatted.as_str(), segments.len()), ("hello", 0));
    }
}
