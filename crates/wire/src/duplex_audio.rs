//! The audio engine a voice conversation runs on, which an app implements: the Mac's and the iPhone's alike (docs/adr/0043, 0048).

use std::sync::Arc;

use roci_core::speech::duplex;
use uniffi::UnexpectedUniFFICallbackError;

use crate::Playhead;

/// Sound both ways in one engine, the speakers taken out of the microphone (AVAudioEngine's voice processing).
#[uniffi::export(foreign)]
pub trait DuplexAudio: Send + Sync {
    /// Opens the speakers and the microphone; `listener` hears from them until `close`.
    fn open_engine(&self, listener: Arc<AudioListener>) -> Result<(), PlatformError>;
    /// Plays mono `samples` after what is already queued, as `clip`.
    fn play(&self, clip: u64, samples: Vec<f32>, rate: u32) -> Result<(), PlatformError>;
    fn pause(&self);
    fn resume(&self);
    /// Drops what is playing and queued; the engine stays open.
    fn clear(&self);
    /// Where playback is; none while nothing plays.
    fn get_playhead(&self) -> Option<Playhead>;
    /// While muted, the microphone gives silence, still in time.
    fn set_muted(&self, muted: bool);
    fn close(&self);
}

/// What the audio engine tells, from its own threads: each call returns at once.
#[derive(uniffi::Object)]
pub struct AudioListener {
    inner: Arc<dyn duplex::DuplexListener>,
}

#[uniffi::export]
impl AudioListener {
    /// 16 kHz mono samples from the microphone, echo removed, from open to close.
    pub fn hear(&self, pcm: Vec<f32>) {
        self.inner.hear(pcm);
    }

    /// `clip` has been played to its end.
    pub fn end_clip(&self, clip: u64) {
        self.inner.end_clip(clip);
    }

    /// The engine stopped and can't go on.
    pub fn fail(&self, message: String) {
        self.inner.fail(message);
    }
}

/// The app's `DuplexAudio` as core's.
pub struct DuplexAudioAdapter(pub Arc<dyn DuplexAudio>);

impl duplex::DuplexAudio for DuplexAudioAdapter {
    fn open(&self, listener: Arc<dyn duplex::DuplexListener>) -> roci_core::Result<()> {
        Ok(self.0.open_engine(Arc::new(AudioListener { inner: listener }))?)
    }

    fn play(&self, clip: u64, samples: Vec<f32>, rate: u32) -> roci_core::Result<()> {
        Ok(self.0.play(clip, samples, rate)?)
    }

    fn pause(&self) {
        self.0.pause();
    }

    fn resume(&self) {
        self.0.resume();
    }

    fn clear(&self) {
        self.0.clear();
    }

    fn get_playhead(&self) -> Option<duplex::Playhead> {
        self.0.get_playhead().map(Into::into)
    }

    fn set_muted(&self, muted: bool) {
        self.0.set_muted(muted);
    }

    fn close(&self) {
        self.0.close();
    }
}

impl From<Playhead> for duplex::Playhead {
    fn from(Playhead { clip, at_ms }: Playhead) -> Self {
        Self { clip, at_ms }
    }
}

impl From<duplex::Playhead> for Playhead {
    fn from(duplex::Playhead { clip, at_ms }: duplex::Playhead) -> Self {
        Self { clip, at_ms }
    }
}

/// A failure a platform implementation (PDFs, the calendar, notifications, launching the app) reports.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum PlatformError {
    /// The feature can't run here.
    #[error("unavailable: {message}")]
    Unavailable { message: String },
    #[error("{message}")]
    Failed { message: String },
}

impl From<UnexpectedUniFFICallbackError> for PlatformError {
    fn from(error: UnexpectedUniFFICallbackError) -> Self {
        Self::Failed { message: error.reason }
    }
}

impl From<PlatformError> for roci_core::Error {
    fn from(error: PlatformError) -> Self {
        match error {
            PlatformError::Unavailable { message } => roci_core::Error::Unavailable(message),
            PlatformError::Failed { message } => roci_core::Error::Internal(message),
        }
    }
}
