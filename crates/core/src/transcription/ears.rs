//! Listening in a conversation: speech found as it comes, each stretch of it transcribed live, both told as they happen.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::mpsc;

use super::adapters::SpeechJob;
use super::audio::SAMPLE_RATE;
use super::capture::transcribe_dictation_clip;
use super::streaming::{LiveStream, open_live_stream, runs_live};
use super::vad::{MODEL_RESOURCE, SpeechChange, SpeechWatch};
use crate::Result;
use crate::conversation::Message;
use crate::store::Store;

/// Audio kept from before speech is certain, so its first word is whole.
const LEAD_IN: usize = SAMPLE_RATE as usize / 2;
/// Audio sent to the live model at once.
const FEED: usize = SAMPLE_RATE as usize / 10;

/// What transcribes, and who is told.
pub struct Ears {
    job: SpeechJob,
    store: Store,
    detector: PathBuf,
    tell: Box<dyn Fn(Message) + Send + Sync>,
}

/// A stretch of speech being heard.
struct Stretch {
    /// The live model's stream; None for a model that takes the whole clip at the end.
    live: Option<Arc<dyn LiveStream>>,
    clip: Vec<f32>,
    unsent: Vec<f32>,
}

impl Ears {
    pub fn new(job: SpeechJob, store: Store, tell: impl Fn(Message) + Send + Sync + 'static) -> Self {
        let detector = store.paths().resources.join(MODEL_RESOURCE);
        Self {
            job,
            store,
            detector,
            tell: Box::new(tell),
        }
    }

    /// Listens to 16 kHz mono `audio` until its sender goes away.
    pub async fn listen(self, mut audio: mpsc::UnboundedReceiver<Vec<f32>>) -> Result<()> {
        let mut watch = SpeechWatch::open(&self.detector)?;
        let mut lead_in: VecDeque<f32> = VecDeque::with_capacity(LEAD_IN);
        let mut stretch: Option<Stretch> = None;
        while let Some(pcm) = audio.recv().await {
            let change = watch.hear(&pcm)?;
            if let Some(open) = &mut stretch {
                self.feed(open, &pcm).await?;
            } else {
                lead_in.extend(&pcm);
                let extra = lead_in.len().saturating_sub(LEAD_IN);
                lead_in.drain(..extra);
            }
            match change {
                Some(SpeechChange::Started) if stretch.is_none() => {
                    (self.tell)(Message::SpeechStarted);
                    let mut open = self.open_stretch().await?;
                    self.feed(&mut open, lead_in.make_contiguous()).await?;
                    lead_in.clear();
                    stretch = Some(open);
                }
                Some(SpeechChange::Ended { quiet }) => {
                    if let Some(open) = stretch.take() {
                        self.end_stretch(open, quiet).await?;
                    }
                }
                _ => {}
            }
        }
        // Dropped with the conversation: nobody waits for its last words.
        if let Some(live) = stretch.and_then(|open| open.live) {
            live.cancel().await;
        }
        Ok(())
    }

    async fn open_stretch(&self) -> Result<Stretch> {
        let live = if runs_live(&self.job, 1) {
            Some(open_live_stream(&self.job, &self.store, None).await?)
        } else {
            None
        };
        Ok(Stretch {
            live,
            clip: Vec::new(),
            unsent: Vec::new(),
        })
    }

    async fn feed(&self, stretch: &mut Stretch, pcm: &[f32]) -> Result<()> {
        let Some(live) = &stretch.live else {
            stretch.clip.extend_from_slice(pcm);
            return Ok(());
        };
        stretch.unsent.extend_from_slice(pcm);
        if stretch.unsent.len() < FEED {
            return Ok(());
        }
        let text = live.feed(std::mem::take(&mut stretch.unsent)).await?;
        let words = format!("{}{}", text.committed, text.tentative);
        if !words.trim().is_empty() {
            (self.tell)(Message::WordsHeard(words.trim().to_string()));
        }
        Ok(())
    }

    /// The stretch's last words, finished while the quiet that may end the turn runs on.
    async fn end_stretch(&self, stretch: Stretch, quiet: Duration) -> Result<()> {
        let began = Instant::now();
        let words = match &stretch.live {
            Some(live) => {
                if !stretch.unsent.is_empty() {
                    live.feed(stretch.unsent).await?;
                }
                live.finish().await?
            }
            None => transcribe_dictation_clip(&self.job, &self.store, &stretch.clip, "").await?,
        };
        (self.tell)(Message::SpeechEnded {
            words: words.trim().to_string(),
            quiet: quiet + began.elapsed(),
        });
        Ok(())
    }
}
