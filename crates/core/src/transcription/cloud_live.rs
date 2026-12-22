//! A provider's model streaming: its live session, the turns its audio is cut into, and a long stream's move to a new session.

use std::time::{Duration, Instant};

use futures::future::BoxFuture;
use tokio::sync::Mutex;

use super::LiveText;
use super::adapters::{CloudSession, SpeechJob, SpeechRunner};
use super::audio::SAMPLE_RATE;
use super::streaming::LiveStream;
use crate::{Error, Result};

/// Audio is checked for speech this much at a time; a window without any is a pause.
const WINDOW_SAMPLES: usize = SAMPLE_RATE as usize / 2;
/// A turn is at least this long, so each one gives the model enough to go on.
const MIN_TURN_SAMPLES: usize = SAMPLE_RATE as usize * 3;

/// The stretch of speech the model is hearing now, which the next pause ends.
#[derive(Default)]
struct Turn {
    samples: usize,
    spoke: bool,
}

impl Turn {
    /// Takes in a window of audio → whether the turn ends with it.
    fn hear(&mut self, samples: usize, has_speech: bool) -> bool {
        self.samples += samples;
        self.spoke |= has_speech;
        if has_speech || !self.spoke || self.samples < MIN_TURN_SAMPLES {
            return false;
        }
        *self = Self::default();
        true
    }
}

/// The session open now and what the stream has heard.
struct Running {
    session: Box<dyn CloudSession>,
    opened: Instant,
    /// The final text of the sessions before this one.
    settled: String,
    /// Audio not yet checked for speech.
    window: Vec<f32>,
    turn: Turn,
}

impl Running {
    /// The session's audio is over: its last turn ends and its final text joins the settled text.
    async fn settle(&mut self) -> Result<()> {
        if std::mem::take(&mut self.turn).spoke {
            self.session.end_turn()?;
        }
        self.settled.push_str(&self.session.finish().await?);
        Ok(())
    }
}

/// Streaming with a provider's model: a session per stream, so a meeting runs two.
pub(super) struct CloudStream {
    job: SpeechJob,
    session_limit: Duration,
    /// None once finished or cancelled.
    running: Mutex<Option<Running>>,
}

impl CloudStream {
    pub(super) async fn open(job: &SpeechJob) -> Result<Self> {
        let session_limit = job
            .read_session_limit()
            .ok_or_else(|| Error::InvalidInput(format!("{} doesn't stream.", job.model)))?;
        let running = Running {
            session: job.open_cloud_session().await?,
            opened: Instant::now(),
            settled: String::new(),
            window: Vec::new(),
            turn: Turn::default(),
        };
        Ok(Self {
            job: job.clone(),
            session_limit,
            running: Mutex::new(Some(running)),
        })
    }

    /// Whether `samples` hold speech; when the detector can't say, they do.
    async fn has_speech(&self, samples: &[f32]) -> bool {
        match self.job.find_speech(samples).await {
            Ok(spans) => !spans.is_empty(),
            Err(error) => {
                tracing::warn!("live audio wasn't checked for speech: {error}");
                true
            }
        }
    }

    /// Checks one window: a pause ends the turn, and a session near its limit gives way to a new one.
    async fn check_window(&self, running: &mut Running, window: &[f32]) -> Result<()> {
        let has_speech = self.has_speech(window).await;
        if running.turn.hear(window.len(), has_speech) {
            running.session.end_turn()?;
        }
        if has_speech || running.opened.elapsed() < self.session_limit {
            return Ok(());
        }
        running.settle().await?;
        running.session = self.job.open_cloud_session().await?;
        running.opened = Instant::now();
        Ok(())
    }
}

impl LiveStream for CloudStream {
    fn feed(&self, pcm: Vec<f32>) -> BoxFuture<'_, Result<LiveText>> {
        Box::pin(async move {
            let mut slot = self.running.lock().await;
            let running = slot.as_mut().ok_or(Error::Cancelled)?;
            running.session.feed(&pcm)?;
            running.window.extend_from_slice(&pcm);
            while running.window.len() >= WINDOW_SAMPLES {
                let window: Vec<f32> = running.window.drain(..WINDOW_SAMPLES).collect();
                self.check_window(running, &window).await?;
            }
            let text = running.session.read_text();
            Ok(LiveText {
                committed: format!("{}{}", running.settled, text.committed),
                tentative: text.tentative,
            })
        })
    }

    fn finish(&self) -> BoxFuture<'_, Result<String>> {
        Box::pin(async move {
            let mut running = self.running.lock().await.take().ok_or(Error::Cancelled)?;
            if !running.window.is_empty() {
                running.turn.spoke |= self.has_speech(&running.window).await;
            }
            running.settle().await?;
            Ok(running.settled.trim().to_string())
        })
    }

    fn cancel(&self) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            // Dropping the session closes it.
            self.running.lock().await.take();
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // T1: silence is sent to be transcribed, a word is cut in half, or a turn never ends.
    #[test]
    fn a_turn_ends_at_the_first_pause_after_three_seconds_of_audio_with_speech() {
        let list_ends = |windows: &[bool]| -> Vec<usize> {
            let mut turn = Turn::default();
            let ends = windows.iter().enumerate();
            ends.filter(|(_, has_speech)| turn.hear(WINDOW_SAMPLES, **has_speech))
                .map(|(index, _)| index)
                .collect()
        };
        assert!(list_ends(&[false; 20]).is_empty());
        assert!(list_ends(&[true; 20]).is_empty());
        // The pause at 1 s is too early; the one at 3 s ends it, and the silence after it ends nothing.
        let speech_then_silence = [
            true, true, false, true, true, true, false, false, false, false, false, false, false,
        ];
        assert_eq!(list_ends(&speech_then_silence), [6]);
    }
}
