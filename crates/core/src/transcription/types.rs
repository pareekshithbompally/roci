//! The pipeline's shapes: timed text, a transcription's result, its progress, and the chosen speech model.

use serde::{Deserialize, Serialize};

use super::engine::{Timed, TimedText};

/// A piece of text and its span in seconds from the start of the audio; `speaker` once known.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct TranscriptSegment {
    pub text: String,
    pub start_second: f64,
    pub end_second: f64,
    pub speaker: Option<String>,
}

impl TranscriptSegment {
    pub fn new(text: impl Into<String>, start_second: f64, end_second: f64) -> Self {
        Self {
            text: text.into(),
            start_second,
            end_second,
            speaker: None,
        }
    }
}

/// What a transcription heard: its text, timed segments, and each word's own time when the engine gives them (the
/// on-device engine does).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct TranscriptResult {
    pub text: String,
    pub segments: Vec<TranscriptSegment>,
    #[serde(default)]
    pub words: Vec<TranscriptSegment>,
}

impl TranscriptResult {
    /// An engine's timed answer: its segments' text joined, its segments and words as they are.
    pub fn from_timed(timed: Timed) -> Self {
        let span = |t: TimedText| TranscriptSegment::new(t.text, t.start, t.end);
        Self {
            text: timed
                .segments
                .iter()
                .map(|s| s.text.as_str())
                .collect::<Vec<_>>()
                .join(" ")
                .trim()
                .to_string(),
            segments: timed.segments.into_iter().map(span).collect(),
            words: timed.words.into_iter().map(span).collect(),
        }
    }

    /// Untimed text (Hex answers with text alone).
    pub fn from_text(text: &str) -> Self {
        Self {
            text: text.trim().to_string(),
            ..Self::default()
        }
    }
}

/// Which part of a long recording is being sent (1-based).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct TranscriptionProgress {
    pub current: usize,
    pub total: usize,
}

/// Between a stored model key's provider and model (`SpeechSelection::key`).
const KEY_SEPARATOR: &str = "::";

/// A transcription model choice: which engine, which of its models (empty for Hex: its first downloaded one).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SpeechSelection {
    pub provider: String,
    pub model: String,
}

impl SpeechSelection {
    pub fn new(provider: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            provider: provider.into(),
            model: model.into(),
        }
    }

    /// `provider::model`, as a meeting's transcript and a dictation name their model.
    pub fn key(&self) -> String {
        format!("{}{KEY_SEPARATOR}{}", self.provider, self.model)
    }

    /// The selection a stored `key` names; None when it isn't `provider::model`.
    pub fn from_key(key: &str) -> Option<Self> {
        let (provider, model) = key.split_once(KEY_SEPARATOR)?;
        (!provider.is_empty() && !model.is_empty()).then(|| Self::new(provider, model))
    }
}

/// A transcript segment as the `transcripts.segments` column stores it: the old app's camelCase JSON, kept so saved
/// transcripts stay readable (docs/adr/0015).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredSegment {
    pub text: String,
    #[serde(rename = "startSecond")]
    pub start_second: f64,
    #[serde(rename = "endSecond")]
    pub end_second: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker: Option<String>,
}

impl From<&TranscriptSegment> for StoredSegment {
    fn from(segment: &TranscriptSegment) -> Self {
        Self {
            text: segment.text.clone(),
            start_second: segment.start_second,
            end_second: segment.end_second,
            speaker: segment.speaker.clone(),
        }
    }
}

impl From<StoredSegment> for TranscriptSegment {
    fn from(segment: StoredSegment) -> Self {
        Self {
            text: segment.text,
            start_second: segment.start_second,
            end_second: segment.end_second,
            speaker: segment.speaker,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timed_answer_joins_its_segments_text() {
        let timed = Timed {
            segments: vec![
                TimedText {
                    text: " Hello".into(),
                    start: 0.0,
                    end: 1.0,
                },
                TimedText {
                    text: "there ".into(),
                    start: 1.0,
                    end: 2.0,
                },
            ],
            words: vec![],
        };
        let result = TranscriptResult::from_timed(timed);
        assert_eq!(result.text, "Hello there");
        assert_eq!(result.segments[1].start_second, 1.0);
    }

    #[test]
    fn a_stored_segment_keeps_the_old_shape() {
        let segment = TranscriptSegment::new("hi", 1.0, 2.0);
        let json = serde_json::to_value(StoredSegment::from(&segment)).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "text": "hi", "startSecond": 1.0, "endSecond": 2.0 })
        );
    }
}
