//! Live transcription, one rule: try real-time, and go live in chunks (a few seconds behind) when it can't.

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use futures::future::BoxFuture;
use parking_lot::Mutex;

use super::LiveText;
use super::adapters::{SpeechJob, SpeechRunner, describe_apple_speech_error, describe_on_device_error};
use super::apple::{
    cancel_apple_live_speech, feed_apple_live_speech, finish_apple_live_speech, start_apple_live_speech,
};
use super::audio::SAMPLE_RATE;
use super::catalog::SpeechAdapter;
use super::cloud_live::{CloudStream, DICTATION_TURNS, MEETING_TURNS};
use super::vocabulary::respell_text;
use crate::models::ModelId;
use crate::models::catalog::find_model;
use crate::store::Store;
use crate::{Error, Result};

/// What this device is called in messages.
const DEVICE_NAME: &str = if cfg!(target_os = "macos") { "Mac" } else { "device" };

/// One running stream: 16 kHz mono audio in, the text so far out.
pub trait LiveStream: Send + Sync {
    fn feed(&self, pcm: Vec<f32>) -> BoxFuture<'_, Result<LiveText>>;
    /// No more audio → the final text.
    fn finish(&self) -> BoxFuture<'_, Result<String>>;
    /// Abandons the stream.
    fn cancel(&self) -> BoxFuture<'_, ()>;
}

/// Streams `model` runs at once: a meeting needs two (you and the call), dictation one. None: it doesn't stream.
fn count_concurrent_streams(adapter: SpeechAdapter, model: &str) -> Option<usize> {
    match adapter {
        // The engine holds its one loaded model for the whole stream, so one stream runs at a time.
        SpeechAdapter::OnDevice => find_model(model).is_ok_and(|m| m.streams).then_some(1),
        // Each stream is its own analyzer under its own id.
        SpeechAdapter::AppleSpeech => Some(2),
        // A provider's model says in its profile whether it streams (`runs_live`).
        SpeechAdapter::Hex | SpeechAdapter::Cloud => None,
    }
}

/// Whether `job`'s model runs `count` streams at once: worth trying real-time.
pub fn runs_live(job: &SpeechJob, count: usize) -> bool {
    // Each stream with a provider's model is its own session, so any number run at once.
    if job.read_session_limit().is_some() {
        return true;
    }
    count_concurrent_streams(job.adapter, &job.model).is_some_and(|concurrent| concurrent >= count)
}

/// The on-device engine's one stream is taken (a meeting or a dictation holds it until it finishes or is cancelled).
static ON_DEVICE_STREAM_TAKEN: AtomicBool = AtomicBool::new(false);

/// The on-device engine's one stream, taken until it finishes, is cancelled or is dropped.
struct OnDeviceSlot(());

impl OnDeviceSlot {
    fn take() -> Result<Self> {
        if ON_DEVICE_STREAM_TAKEN.swap(true, Ordering::SeqCst) {
            return Err(Error::Unavailable(format!(
                "Live speech is already running on this {DEVICE_NAME}."
            )));
        }
        Ok(Self(()))
    }
}

impl Drop for OnDeviceSlot {
    fn drop(&mut self) {
        ON_DEVICE_STREAM_TAKEN.store(false, Ordering::SeqCst);
    }
}

/// Streaming on-device with a model that streams (Parakeet, Nemotron: the catalog knows which).
struct OnDeviceStream {
    job: SpeechJob,
    slot: Mutex<Option<OnDeviceSlot>>,
}

impl OnDeviceStream {
    async fn open(job: &SpeechJob) -> Result<Self> {
        let slot = OnDeviceSlot::take()?;
        job.engines
            .transcription
            .start_live_dictation(&job.paths, &ModelId(job.model.clone()), &job.language)
            .await
            .map_err(|error| describe_on_device_error(error, &job.model))?;
        Ok(Self {
            job: job.clone(),
            slot: Mutex::new(Some(slot)),
        })
    }
}

impl Drop for OnDeviceStream {
    fn drop(&mut self) {
        // The engine's stream goes before the slot, so a stream opened next is never the one cancelled.
        if let Some(slot) = self.slot.get_mut().take() {
            self.job.engines.transcription.cancel_live_dictation();
            drop(slot);
        }
    }
}

impl LiveStream for OnDeviceStream {
    fn feed(&self, pcm: Vec<f32>) -> BoxFuture<'_, Result<LiveText>> {
        Box::pin(async move {
            self.job
                .engines
                .transcription
                .feed_live_dictation(&pcm)
                .await
                .map_err(|error| describe_on_device_error(error, &self.job.model))
        })
    }

    fn finish(&self) -> BoxFuture<'_, Result<String>> {
        Box::pin(async move {
            let text = self.job.engines.transcription.finish_live_dictation().await;
            self.slot.lock().take();
            text.map(|t| format!("{}{}", t.committed, t.tentative).trim().to_string())
                .map_err(|error| describe_on_device_error(error, &self.job.model))
        })
    }

    fn cancel(&self) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            self.job.engines.transcription.cancel_live_dictation();
            self.slot.lock().take();
        })
    }
}

/// Streaming with Apple speech: each stream is its own analyzer under its own random id, so a meeting runs two.
struct AppleStream {
    job: SpeechJob,
    id: u32,
}

impl AppleStream {
    async fn open(job: &SpeechJob) -> Result<Self> {
        let id = uuid::Uuid::new_v4().as_u128() as u32;
        start_apple_live_speech(job.engines.apple_speech.as_ref(), id, job.told_language())
            .await
            .map_err(describe_apple_speech_error)?;
        Ok(Self { job: job.clone(), id })
    }
}

impl LiveStream for AppleStream {
    fn feed(&self, pcm: Vec<f32>) -> BoxFuture<'_, Result<LiveText>> {
        Box::pin(async move {
            feed_apple_live_speech(self.job.engines.apple_speech.as_ref(), self.id, &pcm)
                .await
                .map_err(describe_apple_speech_error)
        })
    }

    fn finish(&self) -> BoxFuture<'_, Result<String>> {
        Box::pin(async move {
            finish_apple_live_speech(self.job.engines.apple_speech.as_ref(), self.id)
                .await
                .map_err(describe_apple_speech_error)
        })
    }

    fn cancel(&self) -> BoxFuture<'_, ()> {
        Box::pin(async move { cancel_apple_live_speech(self.job.engines.apple_speech.as_ref(), self.id) })
    }
}

/// Which meeting a stream's usage belongs to, read when the stream ends (none for dictation).
pub type SessionOf = Arc<Mutex<Option<String>>>;

/// A stream as every engine's is used: its text has the vocabulary's spellings, and the audio it heard is recorded once, as usage.
struct TrackedStream {
    inner: Box<dyn LiveStream>,
    job: SpeechJob,
    store: Store,
    session_of: Option<SessionOf>,
    heard_seconds: Mutex<f64>,
    recorded: AtomicBool,
}

impl TrackedStream {
    async fn record(&self) {
        let heard = *self.heard_seconds.lock();
        if heard == 0.0 || self.recorded.swap(true, Ordering::SeqCst) {
            return;
        }
        let session = self.session_of.as_ref().and_then(|s| s.lock().clone());
        self.job.record_usage(&self.store, session, heard).await;
    }
}

impl LiveStream for TrackedStream {
    fn feed(&self, pcm: Vec<f32>) -> BoxFuture<'_, Result<LiveText>> {
        *self.heard_seconds.lock() += pcm.len() as f64 / f64::from(SAMPLE_RATE);
        Box::pin(async move {
            let text = self.inner.feed(pcm).await?;
            Ok(LiveText {
                committed: respell_text(&text.committed),
                tentative: respell_text(&text.tentative),
            })
        })
    }

    fn finish(&self) -> BoxFuture<'_, Result<String>> {
        Box::pin(async move {
            let text = self.inner.finish().await;
            self.record().await;
            text.map(|text| respell_text(&text))
        })
    }

    fn cancel(&self) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            self.inner.cancel().await;
            self.record().await;
        })
    }
}

/// Opens one stream; fails when the model can't stream. The audio it hears is recorded as usage when it ends.
pub async fn open_live_stream(
    job: &SpeechJob,
    store: &Store,
    session_of: Option<SessionOf>,
) -> Result<Arc<dyn LiveStream>> {
    let inner: Box<dyn LiveStream> = match job.adapter {
        SpeechAdapter::OnDevice => Box::new(OnDeviceStream::open(job).await?),
        SpeechAdapter::AppleSpeech => Box::new(AppleStream::open(job).await?),
        SpeechAdapter::Cloud => {
            // Only a meeting's stream is billed to a session.
            let turns = if session_of.is_some() {
                MEETING_TURNS
            } else {
                DICTATION_TURNS
            };
            Box::new(CloudStream::open(job, turns).await?)
        }
        SpeechAdapter::Hex => {
            return Err(Error::InvalidInput(format!("{} doesn't stream.", job.model)));
        }
    };
    Ok(Arc::new(TrackedStream {
        inner,
        job: job.clone(),
        store: store.clone(),
        session_of,
        heard_seconds: Mutex::new(0.0),
        recorded: AtomicBool::new(false),
    }))
}

/// Opens `count` streams with `open`, or none: when one is refused (the reason is logged) the opened ones are closed.
pub(super) async fn open_all_streams<F, Fut>(count: usize, open: F) -> Option<Vec<Arc<dyn LiveStream>>>
where
    F: Fn() -> Fut,
    Fut: Future<Output = Result<Arc<dyn LiveStream>>>,
{
    let opened = futures::future::join_all((0..count).map(|_| open())).await;
    let mut streams = Vec::new();
    let mut refusal = None;
    for result in opened {
        match result {
            Ok(stream) => streams.push(stream),
            Err(error) => {
                refusal.get_or_insert(error);
            }
        }
    }
    let Some(refusal) = refusal else {
        return Some(streams);
    };
    tracing::info!("real-time refused, going live in chunks: {refusal}");
    futures::future::join_all(streams.iter().map(|s| s.cancel())).await;
    None
}

/// Opens `count` streams, or none: None when the engine can't run that many or the model refuses.
pub async fn try_live_streams(
    job: &SpeechJob,
    store: &Store,
    count: usize,
    session_of: Option<SessionOf>,
) -> Option<Vec<Arc<dyn LiveStream>>> {
    if !runs_live(job, count) {
        return None;
    }
    open_all_streams(count, || open_live_stream(job, store, session_of.clone())).await
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::atomic::AtomicUsize;

    use super::*;

    /// A stream whose answers come from closures; counts its cancels.
    pub(crate) struct FakeStream {
        pub feed: Box<dyn Fn(usize) -> Result<LiveText> + Send + Sync>,
        pub finish: Box<dyn Fn() -> Result<String> + Send + Sync>,
        pub fed: AtomicUsize,
        pub cancelled: Arc<AtomicUsize>,
    }

    impl FakeStream {
        pub(crate) fn new(
            feed: impl Fn(usize) -> Result<LiveText> + Send + Sync + 'static,
            finish: impl Fn() -> Result<String> + Send + Sync + 'static,
        ) -> Self {
            Self {
                feed: Box::new(feed),
                finish: Box::new(finish),
                fed: AtomicUsize::new(0),
                cancelled: Arc::default(),
            }
        }
    }

    impl LiveStream for FakeStream {
        fn feed(&self, _pcm: Vec<f32>) -> BoxFuture<'_, Result<LiveText>> {
            let n = self.fed.fetch_add(1, Ordering::SeqCst) + 1;
            Box::pin(async move { (self.feed)(n) })
        }

        fn finish(&self) -> BoxFuture<'_, Result<String>> {
            Box::pin(async move { (self.finish)() })
        }

        fn cancel(&self) -> BoxFuture<'_, ()> {
            self.cancelled.fetch_add(1, Ordering::SeqCst);
            Box::pin(async {})
        }
    }

    // B5: an on-device stream dropped without a finish or cancel frees the engine's one stream.
    #[test]
    fn a_dropped_on_device_stream_lets_the_next_one_open() {
        let held = OnDeviceSlot::take().unwrap();
        assert!(OnDeviceSlot::take().is_err());
        drop(held);
        assert!(OnDeviceSlot::take().is_ok());
    }

    #[test]
    fn worth_trying_only_when_the_model_runs_a_stream_per_side() {
        let runs = |adapter, model: &str| count_concurrent_streams(adapter, model);
        assert_eq!(runs(SpeechAdapter::AppleSpeech, ""), Some(2));
        assert_eq!(runs(SpeechAdapter::OnDevice, "parakeet-unified-en"), Some(1));
        // an on-device model its catalog says doesn't stream, and an engine that doesn't (Hex), go live in chunks
        assert_eq!(runs(SpeechAdapter::OnDevice, "indic-transcribe-flex"), None);
        assert_eq!(runs(SpeechAdapter::Hex, ""), None);
    }

    #[tokio::test]
    async fn every_side_taken_gives_the_streams_and_one_refused_closes_the_opened_ones() {
        let cancelled: Arc<AtomicUsize> = Arc::default();
        let open = |refuse_at: Option<usize>| {
            let opened = AtomicUsize::new(0);
            let cancelled = Arc::clone(&cancelled);
            move || {
                let n = opened.fetch_add(1, Ordering::SeqCst);
                let cancelled = Arc::clone(&cancelled);
                async move {
                    if Some(n) == refuse_at {
                        return Err(Error::InvalidInput("this model can't transcribe live".into()));
                    }
                    let mut stream = FakeStream::new(|_| Ok(LiveText::default()), || Ok(String::new()));
                    stream.cancelled = cancelled;
                    Ok(Arc::new(stream) as Arc<dyn LiveStream>)
                }
            }
        };
        assert_eq!(open_all_streams(2, open(None)).await.map(|s| s.len()), Some(2));
        assert!(open_all_streams(2, open(Some(1))).await.is_none());
        assert_eq!(cancelled.load(Ordering::SeqCst), 1);
    }
}
