//! A provider's model streaming: its live session, the turns its audio is cut into, and a long stream's move to a new session.

use std::time::{Duration, Instant};

use futures::future::BoxFuture;
use tokio::sync::Mutex;

use super::LiveText;
use super::adapters::{CloudSession, SpeechJob, SpeechRunner};
use super::audio::SAMPLE_RATE;
use super::streaming::LiveStream;
use crate::recording::{PauseRule, PauseSegmenter};
use crate::{Error, Result};

/// Audio is listened to for a pause this much at a time.
const STEP_SAMPLES: usize = SAMPLE_RATE as usize / 50;

/// When a turn ends. The provider writes each turn as sentences of its own, so one cut where the speaker only stops to think reads broken.
#[derive(Clone, Copy)]
pub(super) struct TurnRule {
    pauses: PauseRule,
    /// Speech without a pause ends a turn at this length.
    longest: Duration,
}

/// A meeting's words settle after a real silence, else at a pause every 20 to 30 s.
pub(super) const MEETING_TURNS: TurnRule = TurnRule {
    pauses: PauseRule {
        minimum_piece: Duration::from_secs(3),
        pause: Duration::from_millis(2_500),
        long_piece: Duration::from_secs(20),
        long_piece_pause: Duration::from_millis(600),
    },
    longest: Duration::from_secs(30),
};

/// A dictation is one turn, except a long one.
pub(super) const DICTATION_TURNS: TurnRule = TurnRule {
    pauses: PauseRule {
        minimum_piece: Duration::from_secs(60),
        pause: Duration::from_millis(600),
        long_piece: Duration::from_secs(60),
        long_piece_pause: Duration::from_millis(600),
    },
    longest: Duration::from_secs(90),
};

/// The audio since the last pause worth ending a turn at.
struct Stretch {
    rule: TurnRule,
    audio: Vec<f32>,
    pauses: PauseSegmenter,
}

impl Stretch {
    fn new(rule: TurnRule) -> Self {
        Self {
            rule,
            audio: Vec::new(),
            pauses: PauseSegmenter::new(rule.pauses),
        }
    }

    /// Takes in a step of audio → whether the stretch ends with it.
    fn hear(&mut self, step: &[f32]) -> bool {
        self.audio.extend_from_slice(step);
        if self.pauses.push(step).is_some() {
            return true;
        }
        if self.audio.len() < self.rule.longest.as_secs() as usize * SAMPLE_RATE as usize {
            return false;
        }
        self.pauses = PauseSegmenter::new(self.rule.pauses);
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
    pub(super) async fn open(job: &SpeechJob, turns: TurnRule) -> Result<Self> {
        let session_limit = job
            .read_session_limit()
            .ok_or_else(|| Error::InvalidInput(format!("{} doesn't stream.", job.model)))?;
        let running = Running {
            session: job.open_cloud_session().await?,
            opened: Instant::now(),
            settled: String::new(),
            stretch: Stretch::new(turns),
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

    /// Where the turns end (seconds) in `sounds`: steps of quiet, and of speech with its dips between syllables.
    fn list_ends(rule: TurnRule, sounds: &[(bool, f32)]) -> Vec<f32> {
        let mut stretch = Stretch::new(rule);
        let (mut ends, mut step) = (Vec::new(), 0);
        for (is_speech, seconds) in sounds {
            for _ in 0..(seconds * 50.0) as usize {
                step += 1;
                let level = if *is_speech && step % 5 != 0 { 0.1 } else { 0.0003 };
                // The level both ways round zero: the pause finder removes a constant offset.
                if stretch.hear(&[level, -level].repeat(STEP_SAMPLES / 2)) {
                    stretch.audio.clear();
                    ends.push(step as f32 / 50.0);
                }
            }
        }
        ends
    }

    // T1: a sentence is cut where the speaker stops to think, and reads as several.
    #[test]
    fn a_pause_to_think_never_ends_a_turn() {
        let thinking = [
            (false, 0.2),
            (true, 4.0),
            (false, 1.5),
            (true, 1.0),
            (false, 2.0),
            (true, 4.0),
        ];
        assert!(list_ends(MEETING_TURNS, &thinking).is_empty());
        let dictated = [&thinking[..], &[(false, 5.0)], &thinking[..]].concat();
        assert!(list_ends(DICTATION_TURNS, &dictated).is_empty());
    }

    // T2: words never settle: not in silence, not at a pause in long talk, not when nobody pauses.
    #[test]
    fn a_turn_ends_in_silence_at_a_late_pause_or_at_its_longest() {
        let ends_at = |sounds: &[(bool, f32)]| list_ends(MEETING_TURNS, sounds);
        let silence = ends_at(&[(false, 0.2), (true, 4.0), (false, 4.0)]);
        assert!(matches!(silence[..], [end] if end > 6.5 && end < 7.0), "{silence:?}");
        let late = ends_at(&[(false, 0.2), (true, 21.0), (false, 1.0), (true, 3.0)]);
        assert!(matches!(late[..], [end] if end > 21.7 && end < 22.1), "{late:?}");
        assert_eq!(ends_at(&[(false, 0.2), (true, 35.0)]), [30.0]);
    }
}
