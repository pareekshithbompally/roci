//! Who said each line of a transcript, from a reference transcript that knows: each segment takes the speaker the
//! reference heard longest over its span (the in-call draft, whose lines come from the user's microphone and the call
//! separately). A segment the reference heard nothing over keeps what it had.

use super::types::{TranscriptResult, TranscriptSegment};

/// How long each labelled reference segment overlaps `[start, end)`, summed per speaker, in the order first heard.
fn sum_overlap_by_speaker(start: f64, end: f64, reference: &[TranscriptSegment]) -> Vec<(&str, f64)> {
    let mut heard: Vec<(&str, f64)> = Vec::new();
    for line in reference {
        let overlap = line.end_second.min(end) - line.start_second.max(start);
        let Some(speaker) = line.speaker.as_deref().filter(|_| overlap > 0.0) else {
            continue;
        };
        match heard.iter_mut().find(|(s, _)| *s == speaker) {
            Some((_, total)) => *total += overlap,
            None => heard.push((speaker, overlap)),
        }
    }
    heard
}

fn find_speaker(segment: &TranscriptSegment, reference: &[TranscriptSegment]) -> Option<String> {
    let mut heard = sum_overlap_by_speaker(segment.start_second, segment.end_second, reference);
    // stable, so the first heard wins a tie, as the old sort kept it
    heard.sort_by(|(_, a), (_, b)| b.total_cmp(a));
    heard
        .first()
        .map(|(speaker, _)| speaker.to_string())
        .or_else(|| segment.speaker.clone())
}

/// `result` with each segment labelled by `reference`; unchanged when there is no reference.
pub fn label_speakers(result: TranscriptResult, reference: &[TranscriptSegment]) -> TranscriptResult {
    if reference.is_empty() {
        return result;
    }
    let segments = result
        .segments
        .iter()
        .map(|segment| TranscriptSegment {
            speaker: find_speaker(segment, reference),
            ..segment.clone()
        })
        .collect();
    TranscriptResult { segments, ..result }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(start: f64, end: f64, speaker: Option<&str>) -> TranscriptSegment {
        TranscriptSegment {
            speaker: speaker.map(str::to_string),
            ..TranscriptSegment::new("words", start, end)
        }
    }

    fn transcript(segments: Vec<TranscriptSegment>) -> TranscriptResult {
        TranscriptResult {
            segments,
            ..TranscriptResult::default()
        }
    }

    fn draft() -> Vec<TranscriptSegment> {
        vec![
            seg(0.0, 4.0, Some("You")),
            seg(4.0, 10.0, Some("Others")),
            seg(10.0, 12.0, Some("You")),
        ]
    }

    fn speakers(result: &TranscriptResult) -> Vec<Option<&str>> {
        result.segments.iter().map(|s| s.speaker.as_deref()).collect()
    }

    #[test]
    fn labels_each_line_with_the_speaker_the_draft_heard_over_its_span() {
        let result = label_speakers(
            transcript(vec![seg(0.5, 3.5, None), seg(4.2, 9.0, None), seg(10.1, 11.8, None)]),
            &draft(),
        );
        assert_eq!(speakers(&result), vec![Some("You"), Some("Others"), Some("You")]);
    }

    #[test]
    fn a_line_spanning_both_sides_takes_the_one_heard_longest() {
        let result = label_speakers(transcript(vec![seg(3.0, 9.0, None)]), &draft());
        assert_eq!(speakers(&result), vec![Some("Others")]);
    }

    #[test]
    fn a_line_the_draft_heard_nothing_over_keeps_its_own_label_and_no_draft_changes_nothing() {
        let result = label_speakers(transcript(vec![seg(20.0, 25.0, Some("Speaker 1"))]), &draft());
        assert_eq!(speakers(&result), vec![Some("Speaker 1")]);
        let untouched = transcript(vec![seg(0.0, 3.0, None)]);
        assert_eq!(label_speakers(untouched.clone(), &[]), untouched);
    }
}
