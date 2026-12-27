//! Dictation capture behind one interface: record-then-transcribe, or live engine text as it's spoken.

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use futures::future::BoxFuture;
use parking_lot::Mutex;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use super::LiveText;
use super::adapters::SpeechJob;
use super::format::strip_non_speech;
use super::pipeline::{Silence, TranscribeOptions, run_sample_transcription};
use super::streaming::{LiveStream, open_live_stream, runs_live};
use crate::Result;
use crate::store::Store;

/// Transcribes a dictation's whole clip (16 kHz mono) into text.
pub type TranscribeClip = Arc<dyn Fn(Vec<f32>) -> BoxFuture<'static, Result<String>> + Send + Sync>;
/// The engine's text so far: settled words, then the ones still being revised.
pub type OnText = Arc<dyn Fn(LiveText) + Send + Sync>;
/// Says once that the stream was lost, so the screen can say the clip will be transcribed instead.
pub type OnLost = Arc<dyn Fn() + Send + Sync>;

/// A dictation's clip as text; its usage row carries the dictation's id. No speech is no text.
pub(crate) async fn transcribe_dictation_clip(
    job: &SpeechJob,
    store: &Store,
    samples: &[f32],
    dictation_id: &str,
) -> Result<String> {
    let result = run_sample_transcription(
        job,
        store,
        samples,
        Some(dictation_id),
        Silence::Empty,
        &TranscribeOptions::default(),
    )
    .await?;
    Ok(result.text)
}

/// `job` for the clips of dictation `id`.
pub(crate) fn make_clip_transcriber(job: &SpeechJob, store: &Store, id: &str) -> TranscribeClip {
    let (job, store, id) = (job.clone(), store.clone(), id.to_string());
    Arc::new(move |clip| {
        let (job, store, id) = (job.clone(), store.clone(), id.clone());
        Box::pin(async move { transcribe_dictation_clip(&job, &store, &clip, &id).await })
    })
}

/// The capture of dictation `id` with `job`: live text while its model streams here, else the clip transcribed at the end.
pub fn open_capture(
    job: SpeechJob,
    store: Store,
    id: &str,
    on_text: OnText,
    on_lost: OnLost,
    cancelled: Arc<AtomicBool>,
) -> DictationCapture {
    let transcribe = make_clip_transcriber(&job, &store, id);
    if !runs_live(&job, 1) {
        return DictationCapture::record(transcribe, cancelled);
    }
    let open = async move { open_live_stream(&job, &store, None).await };
    DictationCapture::stream(open, on_text, transcribe, on_lost, cancelled)
}

struct Shared {
    clip: Mutex<Vec<f32>>,
    /// The stream failed (refused or broke): no more audio goes to it, and the clip is the dictation.
    lost: Mutex<Option<String>>,
    on_lost: OnLost,
    /// The dictation was cancelled: audio still queued is dropped, never fed.
    cancelled: Arc<AtomicBool>,
}

impl Shared {
    fn fail(&self, reason: String) {
        let mut lost = self.lost.lock();
        if lost.is_some() {
            return;
        }
        *lost = Some(reason);
        drop(lost);
        (self.on_lost)();
    }

    fn is_lost(&self) -> bool {
        self.lost.lock().is_some()
    }

    fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

/// Where the microphone's slices go, and the task feeding them to the stream (it answers with the stream).
type Feeder = (mpsc::UnboundedSender<Vec<f32>>, JoinHandle<Option<Arc<dyn LiveStream>>>);

/// One dictation being captured.
pub struct DictationCapture {
    shared: Arc<Shared>,
    transcribe: TranscribeClip,
    /// Feeds the stream one slice at a time, in order; None when recording only.
    feeder: Option<Feeder>,
}

impl DictationCapture {
    /// Record-then-transcribe: the clip is kept and transcribed whole at `finish`.
    pub fn record(transcribe: TranscribeClip, cancelled: Arc<AtomicBool>) -> Self {
        Self {
            shared: Arc::new(Shared {
                clip: Mutex::default(),
                lost: Mutex::default(),
                on_lost: Arc::new(|| {}),
                cancelled,
            }),
            transcribe,
            feeder: None,
        }
    }

    /// Feeds the microphone to one live stream and reports its text as it comes; call from the async runtime.
    pub fn stream<F>(
        open: F,
        on_text: OnText,
        transcribe: TranscribeClip,
        on_lost: OnLost,
        cancelled: Arc<AtomicBool>,
    ) -> Self
    where
        F: Future<Output = Result<Arc<dyn LiveStream>>> + Send + 'static,
    {
        let shared = Arc::new(Shared {
            clip: Mutex::default(),
            lost: Mutex::default(),
            on_lost,
            cancelled,
        });
        let (sender, mut slices) = mpsc::unbounded_channel::<Vec<f32>>();
        let worker = Arc::clone(&shared);
        let task = tokio::spawn(async move {
            let live = match open.await {
                Ok(live) => Some(live),
                Err(error) => {
                    worker.fail(error.to_string());
                    None
                }
            };
            while let Some(pcm) = slices.recv().await {
                let Some(stream) = live.as_ref().filter(|_| !worker.is_lost() && !worker.is_cancelled()) else {
                    continue;
                };
                match stream.feed(pcm).await {
                    Ok(text) => on_text(LiveText {
                        committed: text.committed.trim_start().to_string(),
                        tentative: text.tentative,
                    }),
                    Err(error) => worker.fail(error.to_string()),
                }
            }
            live
        });
        Self {
            shared,
            transcribe,
            feeder: Some((sender, task)),
        }
    }

    /// A slice of the microphone (16 kHz mono): kept in the clip, and fed to the stream while it works.
    pub fn feed_audio(&self, pcm: &[f32]) {
        self.shared.clip.lock().extend_from_slice(pcm);
        if self.shared.is_lost() {
            return;
        }
        if let Some((sender, _)) = &self.feeder {
            let _ = sender.send(pcm.to_vec());
        }
    }

    /// Stops feeding; the stream once every slice is fed (None when it never opened).
    async fn stop_feeding(&mut self) -> Option<Arc<dyn LiveStream>> {
        let (sender, task) = self.feeder.take()?;
        drop(sender);
        task.await.unwrap_or_else(|error| {
            tracing::error!("dictation feed stopped: {error}");
            None
        })
    }

    /// Ends capture → the transcript, without the engine's non-speech markers.
    pub async fn finish(mut self) -> Result<String> {
        let live = self.stop_feeding().await;
        let final_text = match &live {
            Some(stream) if !self.shared.is_lost() => match stream.finish().await {
                Ok(text) => Some(text),
                Err(error) => {
                    self.shared.fail(error.to_string());
                    None
                }
            },
            _ => None,
        };
        if let Some(text) = final_text {
            return Ok(strip_non_speech(&text));
        }
        if let Some(reason) = self.shared.lost.lock().clone() {
            tracing::info!("live dictation fell back to the recorded clip: {reason}");
        }
        if let Some(stream) = live {
            stream.cancel().await;
        }
        let clip = std::mem::take(&mut *self.shared.clip.lock());
        Ok(strip_non_speech(&(self.transcribe)(clip).await?))
    }

    /// Ends capture and discards it: audio still queued is dropped, not fed.
    pub async fn cancel(mut self) {
        self.shared.cancelled.store(true, Ordering::SeqCst);
        if let Some(stream) = self.stop_feeding().await {
            stream.cancel().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::Error;
    use crate::transcription::streaming::tests::FakeStream;

    fn clip_says(text: &'static str, calls: Arc<AtomicUsize>) -> TranscribeClip {
        Arc::new(move |_clip| {
            calls.fetch_add(1, Ordering::SeqCst);
            Box::pin(async move { Ok(text.to_string()) })
        })
    }

    async fn opened(stream: Arc<dyn LiveStream>) -> Result<Arc<dyn LiveStream>> {
        Ok(stream)
    }

    #[tokio::test]
    async fn a_stream_that_works_gives_its_own_words_and_the_clip_is_not_transcribed() {
        let calls = Arc::new(AtomicUsize::new(0));
        let stream = Arc::new(FakeStream::new(
            |_| {
                Ok(LiveText {
                    committed: "Ship it Friday.".into(),
                    tentative: String::new(),
                })
            },
            || Ok("Ship it Friday.".into()),
        ));
        let capture = DictationCapture::stream(
            opened(stream),
            Arc::new(|_| {}),
            clip_says("from the clip", calls.clone()),
            Arc::new(|| {}),
            Arc::default(),
        );
        capture.feed_audio(&[0.0; 1_600]);
        assert_eq!(capture.finish().await.unwrap(), "Ship it Friday.");
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn keeps_the_engines_own_spacing() {
        let settled = [
            "I am not a good hum",
            "I am not a good human being",
            "I am not a good human being in dictation mode",
            "I am not a good human being in dictation mode.",
        ];
        let stream = Arc::new(FakeStream::new(
            move |fed| {
                Ok(LiveText {
                    committed: settled[(fed - 1).min(settled.len() - 1)].into(),
                    tentative: String::new(),
                })
            },
            move || Ok(settled[3].into()),
        ));
        let calls = Arc::new(AtomicUsize::new(0));
        let capture = DictationCapture::stream(
            opened(stream),
            Arc::new(|_| {}),
            clip_says("", calls),
            Arc::new(|| {}),
            Arc::default(),
        );
        for _ in settled {
            capture.feed_audio(&[0.0; 1_600]);
        }
        assert_eq!(
            capture.finish().await.unwrap(),
            "I am not a good human being in dictation mode."
        );
    }

    #[tokio::test]
    async fn a_stream_that_breaks_is_closed_and_the_clip_is_used_and_the_screen_told_once() {
        let stream = Arc::new(FakeStream::new(
            |_| Err(Error::Network("connection lost".into())),
            || Ok(String::new()),
        ));
        let lost = Arc::new(AtomicUsize::new(0));
        let told = Arc::clone(&lost);
        let capture = DictationCapture::stream(
            opened(stream.clone()),
            Arc::new(|_| {}),
            clip_says("from the clip", Arc::default()),
            Arc::new(move || {
                told.fetch_add(1, Ordering::SeqCst);
            }),
            Arc::default(),
        );
        capture.feed_audio(&[0.0; 1_600]);
        capture.feed_audio(&[0.0; 1_600]);
        assert_eq!(capture.finish().await.unwrap(), "from the clip");
        assert_eq!(stream.cancelled.load(Ordering::SeqCst), 1);
        assert_eq!(lost.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_stream_the_model_refuses_gives_way_to_the_clip() {
        let calls = Arc::new(AtomicUsize::new(0));
        let refused = async { Err::<Arc<dyn LiveStream>, _>(Error::InvalidInput("can't stream".into())) };
        let capture = DictationCapture::stream(
            refused,
            Arc::new(|_| {}),
            clip_says("Ship it Friday.", calls.clone()),
            Arc::new(|| {}),
            Arc::default(),
        );
        capture.feed_audio(&[0.0; 1_600]);
        assert_eq!(capture.finish().await.unwrap(), "Ship it Friday.");
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_recorded_dictation_strips_the_engines_markers() {
        let capture =
            DictationCapture::record(clip_says("[BLANK_AUDIO] hello <noise>", Arc::default()), Arc::default());
        capture.feed_audio(&[0.0; 16]);
        assert_eq!(capture.finish().await.unwrap(), "hello");
    }
}
