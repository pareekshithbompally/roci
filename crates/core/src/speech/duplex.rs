//! Sound both ways at once, for a conversation: what Roci says, and the microphone with that taken out of it.

use std::sync::Arc;

use crate::Result;

/// How far playback has come: into which clip, and where in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Playhead {
    pub clip: u64,
    pub at_ms: u64,
}

/// Plays and records in one audio engine, so the speakers' sound is removed from the microphone (the Mac app's).
pub trait DuplexAudio: Send + Sync {
    /// Opens the speakers and the microphone; `listener` hears from them until `close`.
    fn open(&self, listener: Arc<dyn DuplexListener>) -> Result<()>;
    /// Plays mono `samples` after what is already queued, as `clip`.
    fn play(&self, clip: u64, samples: Vec<f32>, rate: u32) -> Result<()>;
    fn pause(&self);
    fn resume(&self);
    /// Drops what is playing and queued; the engine stays open.
    fn clear(&self);
    /// Where playback is; None while nothing plays.
    fn get_playhead(&self) -> Option<Playhead>;
    /// While muted, the microphone gives silence, still in time.
    fn set_muted(&self, muted: bool);
    fn close(&self);
}

/// What the audio engine tells, from its own threads: each call returns at once.
pub trait DuplexListener: Send + Sync {
    /// 16 kHz mono samples from the microphone, echo removed, from open to close: also the clock playback is followed by.
    fn hear(&self, pcm: Vec<f32>);
    /// `clip` has been played to its end.
    fn end_clip(&self, clip: u64);
    /// The engine stopped and can't go on.
    fn fail(&self, message: String);
}
