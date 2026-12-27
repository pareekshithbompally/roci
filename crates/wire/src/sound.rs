//! A device's sound on its way to the computer and back: the messages of `converse` and `transcribe_speech`, and the
//! samples beside them (docs/adr/0048).

use serde::{Deserialize, Serialize};

use crate::{ConversationEvent, DictationLevels, LiveText};

/// How far playback has come: into which clip, and where in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct Playhead {
    pub clip: u64,
    pub at_ms: u64,
}

/// What a device sends while either call runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DeviceMessage {
    /// The microphone's newest sound is beside it, 16 kHz mono; `playhead`: where playback was then.
    Heard {
        playhead: Option<Playhead>,
    },
    ClipEnded {
        clip: u64,
    },
    /// The user has finished dictating: no more sound comes.
    Finished,
}

/// What the computer sends while a conversation runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConversationMessage {
    /// It is open: always the first.
    Started {
        id: String,
    },
    Event {
        event: ConversationEvent,
    },
    Levels {
        levels: DictationLevels,
    },
    /// Part of a clip's sound is beside it, mono; the clip plays once its last part is here.
    Play {
        clip: u64,
        rate: u32,
        is_last: bool,
    },
    Pause,
    Resume,
    Clear,
}

/// What the computer sends while it writes a device's dictation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WritingMessage {
    /// It is taken, and `model` (its key) writes it: always the first.
    Taken {
        model: String,
    },
    Heard {
        text: LiveText,
    },
    /// All of it; nothing follows.
    Written {
        text: String,
    },
}

/// Mono samples as 16-bit little-endian sound.
pub fn encode_pcm(samples: &[f32]) -> Vec<u8> {
    let to_i16 = |sample: &f32| (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
    samples.iter().flat_map(|sample| to_i16(sample).to_le_bytes()).collect()
}

/// The samples `encode_pcm` wrote.
pub fn decode_pcm(bytes: &[u8]) -> Vec<f32> {
    let (samples, _) = bytes.as_chunks::<2>();
    samples
        .iter()
        .map(|sample| f32::from(i16::from_le_bytes(*sample)) / f32::from(i16::MAX))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // S1: samples cross within a 16-bit step, and louder than full scale stays at it.
    #[test]
    fn samples_cross_as_sixteen_bits() {
        let sent = [0.0, 0.25, -0.5, 1.0, -1.0, 1.7];
        let got = decode_pcm(&encode_pcm(&sent));
        for (sent, got) in sent.iter().zip(&got) {
            assert!(
                (sent.clamp(-1.0, 1.0) - got).abs() < 1.0 / 32_000.0,
                "{sent} came as {got}"
            );
        }
        assert_eq!(got.len(), sent.len());
    }
}
