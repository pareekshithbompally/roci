//! A provider's model streaming: its live session, the turns its audio is cut into, and a long stream's move to a new session.

use std::time::{Duration, Instant};

use futures::future::BoxFuture;
use tokio::sync::Mutex;

use super::LiveText;
use super::adapters::{CloudSession, SpeechJob, SpeechRunner};
use super::audio::SAMPLE_RATE;
use super::streaming::LiveStream;
use crate::recording::PauseSegmenter;
use crate::{Error, Result};

/// Audio is listened to for a pause this much at a time.
const STEP_SAMPLES: usize = SAMPLE_RATE as usize / 50;
/// Speech with no pause becomes a turn at this length, so its words still settle.
const MAX_STRETCH_SAMPLES: usize = SAMPLE_RATE as usize * 15;

/// The audio since the last pause worth ending a turn at.
#[derive(Default)]
struct Stretch {
    audio: Vec<f32>,
    pauses: PauseSegmenter,
}

impl Stretch {
    /// Takes in a step of audio → whether the stretch ends with it.
    fn hear(&mut self, step: &[f32]) -> bool {
        self.audio.extend_from_slice(step);
        if self.pauses.push(step).is_some() {
            return true;
        }
        if self.audio.len() < MAX_STRETCH_SAMPLES {
            return false;
        }
        self.pauses = PauseSegmenter::default();
        true
    }
}

/// The session open now and what the stream has heard.
struct Running {
    session: Box<dyn CloudSession>,
    opened: Instant,
    /// The final text of the sessions before this one.
    settled: String,
    stretch: Stretch,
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
            stretch: Stretch::default(),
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

    /// The stretch is over: with speech in it, it ends a turn, since a model invents text for silence.
    async fn end_stretch(&self, running: &mut Running) -> Result<()> {
        let audio = std::mem::take(&mut running.stretch.audio);
        if !audio.is_empty() && self.has_speech(&audio).await {
            running.session.end_turn()?;
        }
        Ok(())
    }

    /// Between stretches, a session near its limit gives way to a new one.
    async fn renew_session(&self, running: &mut Running) -> Result<()> {
        if running.opened.elapsed() < self.session_limit {
            return Ok(());
        }
        running.settled.push_str(&running.session.finish().await?);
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
            for step in pcm.chunks(STEP_SAMPLES) {
                running.session.feed(step)?;
                if running.stretch.hear(step) {
                    self.end_stretch(running).await?;
                    self.renew_session(running).await?;
                }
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
            self.end_stretch(&mut running).await?;
            running.settled.push_str(&running.session.finish().await?);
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

    // T1: words never settle while nobody pauses, or a turn ends while someone is speaking.
    #[test]
    fn a_stretch_ends_in_a_pause_else_at_its_longest() {
        // Steps of quiet, and of speech with its dips between syllables.
        let quiet = |steps: usize| vec![0.0003; steps];
        let speech = |steps: usize| (0..steps).map(|n| if n % 5 == 4 { 0.0003 } else { 0.1 }).collect();
        let list_ends = |sounds: [Vec<f32>; 3]| -> Vec<f32> {
            let mut stretch = Stretch::default();
            let mut ends = Vec::new();
            for (index, level) in sounds.concat().into_iter().enumerate() {
                // The level both ways round zero: the pause finder removes a constant offset.
                let step: Vec<f32> = [level, -level].repeat(STEP_SAMPLES / 2);
                if stretch.hear(&step) {
                    stretch.audio.clear();
                    ends.push((index + 1) as f32 * 0.02);
                }
            }
            ends
        };
        let paused = list_ends([quiet(10), speech(200), quiet(100)]);
        assert!(matches!(paused[..], [end] if end > 4.5 && end < 5.0), "{paused:?}");
        assert_eq!(list_ends([quiet(10), speech(800), quiet(0)]), [15.0]);
    }
}
