//! A streaming meeting: one stream per side, audio fed in order.

use std::future::Future;
use std::sync::Arc;

use futures::future::BoxFuture;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use super::streaming::LiveStream;
use super::{LiveText, describe_error};
use crate::Result;
use crate::recording::MeetingSource;

/// Words are taken to be said up to this long before a model first shows them.
const WORD_DELAY_MS: f64 = 1_500.0;

/// A stretch of one source's speech, on the recording's clock (ms).
#[derive(Debug, Clone, PartialEq)]
pub struct StreamLine {
    pub source: MeetingSource,
    pub start_ms: f64,
    pub end_ms: f64,
    pub text: String,
}

/// A piece of one source's audio, on the recording's clock (ms).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StreamPiece {
    pub source: MeetingSource,
    pub start_ms: f64,
    pub end_ms: f64,
}

/// Where a stream's results go.
pub trait StreamSink: Send + Sync {
    fn add_line(&self, line: StreamLine);
    /// The words still being revised on a source (no text once they settle).
    fn set_partial(&self, line: StreamLine);
    fn fail(&self, reason: String);
}

/// Opens a source's stream.
pub type OpenStream = Arc<dyn Fn(MeetingSource) -> BoxFuture<'static, Result<Arc<dyn LiveStream>>> + Send + Sync>;

/// One source's stream and where its text stands.
struct SourceStream {
    source: MeetingSource,
    live: Option<Arc<dyn LiveStream>>,
    /// The settled text so far.
    committed: String,
    /// Where the audio not yet settled began, and where its first words showed (ms on the recording clock).
    since: Option<f64>,
    shown: Option<f64>,
    /// Where the audio fed so far ends.
    end_ms: f64,
    /// It failed: no more audio goes to it.
    broken: bool,
}

impl SourceStream {
    /// `text` as a line from where its words began: the silence before them isn't theirs.
    fn make_line(&self, text: &str) -> StreamLine {
        let since = self.since.unwrap_or(self.end_ms);
        StreamLine {
            source: self.source,
            start_ms: self.shown.map_or(since, |shown| since.max(shown - WORD_DELAY_MS)),
            end_ms: self.end_ms,
            text: text.trim().to_string(),
        }
    }

    /// The text settled since last time becomes a line spanning the audio it came from.
    fn settle(&mut self, sink: &dyn StreamSink, committed: String) {
        let line = self.make_line(find_added(self.committed.trim_start(), committed.trim_start()));
        self.committed = committed;
        if line.text.is_empty() {
            return;
        }
        sink.add_line(line);
        (self.since, self.shown) = (None, None);
    }

    /// Takes in what the model has heard by the end of `piece`.
    fn take_text(&mut self, sink: &dyn StreamSink, piece: StreamPiece, text: LiveText) {
        self.end_ms = piece.end_ms;
        self.settle(sink, text.committed);
        if !text.tentative.trim().is_empty() {
            // Words left over when a line settles were being said before it did.
            self.since.get_or_insert((piece.end_ms - WORD_DELAY_MS).max(0.0));
            self.shown.get_or_insert(piece.end_ms);
        }
        sink.set_partial(self.make_line(&text.tentative));
    }
}

/// What `now` adds to `had`; a word respelled where they meet is added again, never all the text before it.
fn find_added<'a>(had: &str, now: &'a str) -> &'a str {
    if let Some(added) = now.strip_prefix(had) {
        return added;
    }
    let shared = now.char_indices().zip(had.chars()).take_while(|((_, n), h)| n == h);
    let word_start = shared.filter(|((_, n), _)| n.is_whitespace()).last();
    word_start.map_or(now, |((index, _), _)| &now[index..])
}

/// A source's worker: opens its stream, then feeds it what arrives, one piece at a time, in order.
struct Worker {
    source: MeetingSource,
    sender: mpsc::UnboundedSender<(StreamPiece, Vec<f32>)>,
    task: JoinHandle<SourceStream>,
}

/// The streams opened so far, so they can be abandoned while a finish is still waiting on them.
pub type OpenedStreams = Arc<parking_lot::Mutex<Vec<Arc<dyn LiveStream>>>>;

/// The streams of a meeting's sides.
pub struct LiveStreams {
    open: OpenStream,
    sink: Arc<dyn StreamSink>,
    workers: Vec<Worker>,
    opened: OpenedStreams,
}

/// Abandons every stream opened so far.
pub async fn cancel_opened_streams(opened: &OpenedStreams) {
    let streams: Vec<_> = opened.lock().drain(..).collect();
    futures::future::join_all(streams.iter().map(|s| s.cancel())).await;
}

async fn run_worker(
    source: MeetingSource,
    opening: impl Future<Output = Result<Arc<dyn LiveStream>>>,
    sink: Arc<dyn StreamSink>,
    opened: OpenedStreams,
    mut pieces: mpsc::UnboundedReceiver<(StreamPiece, Vec<f32>)>,
) -> SourceStream {
    let live = match opening.await {
        Ok(live) => {
            opened.lock().push(Arc::clone(&live));
            Some(live)
        }
        Err(error) => {
            sink.fail(describe_error(&error));
            None
        }
    };
    let mut stream = SourceStream {
        source,
        live,
        committed: String::new(),
        since: None,
        shown: None,
        end_ms: 0.0,
        broken: false,
    };
    while let Some((piece, samples)) = pieces.recv().await {
        let Some(live) = stream.live.clone().filter(|_| !stream.broken) else {
            continue;
        };
        stream.since.get_or_insert(piece.start_ms);
        match live.feed(samples).await {
            Ok(text) => stream.take_text(sink.as_ref(), piece, text),
            // A stream that failed takes no more audio (its frames would be sent, and counted, for nothing).
            Err(error) => {
                stream.broken = true;
                sink.fail(describe_error(&error));
            }
        }
    }
    stream
}

impl LiveStreams {
    pub fn new(open: OpenStream, sink: Arc<dyn StreamSink>) -> Self {
        Self {
            open,
            sink,
            workers: Vec::new(),
            opened: OpenedStreams::default(),
        }
    }

    /// The streams opened so far (shared: it fills as sides open).
    pub fn get_opened_streams(&self) -> OpenedStreams {
        Arc::clone(&self.opened)
    }

    /// Feeds a piece of one source's audio; its stream opens with the source's first piece.
    pub fn feed(&mut self, piece: StreamPiece, samples: Vec<f32>) {
        let index = match self.workers.iter().position(|w| w.source == piece.source) {
            Some(index) => index,
            None => {
                let (sender, receiver) = mpsc::unbounded_channel();
                let opening = (self.open)(piece.source);
                let task = tokio::spawn(run_worker(
                    piece.source,
                    opening,
                    Arc::clone(&self.sink),
                    Arc::clone(&self.opened),
                    receiver,
                ));
                self.workers.push(Worker {
                    source: piece.source,
                    sender,
                    task,
                });
                self.workers.len() - 1
            }
        };
        let _ = self.workers[index].sender.send((piece, samples));
    }

    /// Waits for every worker to feed what it was given; the streams as they stand.
    async fn drain_workers(self) -> Vec<SourceStream> {
        let mut streams = Vec::new();
        for Worker { sender, task, .. } in self.workers {
            drop(sender);
            match task.await {
                Ok(stream) => streams.push(stream),
                Err(error) => tracing::error!("live stream worker stopped: {error}"),
            }
        }
        streams
    }

    /// No more audio: each stream's final text is settled.
    pub async fn finish(self) {
        let sink = Arc::clone(&self.sink);
        let opened = Arc::clone(&self.opened);
        for mut stream in self.drain_workers().await {
            let Some(live) = stream.live.clone() else {
                continue;
            };
            match live.finish().await {
                Ok(text) => stream.settle(sink.as_ref(), text),
                Err(error) => sink.fail(describe_error(&error)),
            }
            sink.set_partial(stream.make_line(""));
        }
        opened.lock().clear();
    }

    /// Abandons every stream (once what it was given is fed).
    pub async fn cancel(self) {
        let opened = Arc::clone(&self.opened);
        self.drain_workers().await;
        cancel_opened_streams(&opened).await;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use parking_lot::Mutex;

    use super::*;
    use crate::Error;
    use crate::Recovery;
    use crate::transcription::streaming::tests::FakeStream;

    #[derive(Default)]
    pub(crate) struct RecordingSink {
        pub lines: Mutex<Vec<String>>,
        pub starts: Mutex<Vec<f64>>,
        pub partials: Mutex<Vec<String>>,
        pub failures: Mutex<Vec<String>>,
    }

    impl StreamSink for RecordingSink {
        fn add_line(&self, line: StreamLine) {
            self.lines.lock().push(line.text);
            self.starts.lock().push(line.start_ms);
        }
        fn set_partial(&self, line: StreamLine) {
            self.partials.lock().push(line.text);
        }
        fn fail(&self, reason: String) {
            self.failures.lock().push(reason);
        }
    }

    fn frame(seq: usize) -> StreamPiece {
        StreamPiece {
            source: MeetingSource::Microphone,
            start_ms: seq as f64 * 250.0,
            end_ms: (seq + 1) as f64 * 250.0,
        }
    }

    fn opening(stream: Result<Arc<dyn LiveStream>, String>) -> OpenStream {
        let stream = Mutex::new(Some(stream));
        Arc::new(move |_| {
            let next = stream.lock().take().unwrap_or_else(|| Err("opened twice".into()));
            Box::pin(async move { next.map_err(|message| Error::setup_required(Recovery::Retry, message)) })
        })
    }

    #[tokio::test]
    async fn turns_newly_settled_text_into_lines_shows_the_rest_and_settles_everything_at_the_end() {
        let words = ["Okay", "lets", "start"];
        // one word per frame, the last one still being revised
        let stream = FakeStream::new(
            move |fed| {
                Ok(LiveText {
                    committed: words[..fed - 1].join(" "),
                    tentative: words.get(fed - 1).unwrap_or(&"").to_string(),
                })
            },
            move || Ok(words.join(" ")),
        );
        let sink = Arc::new(RecordingSink::default());
        let mut streams = LiveStreams::new(opening(Ok(Arc::new(stream))), sink.clone());
        (0..3).for_each(|seq| streams.feed(frame(seq), vec![0.0; 4]));
        streams.finish().await;
        assert_eq!(*sink.lines.lock(), vec!["Okay", "lets", "start"]);
        assert!(sink.partials.lock().contains(&"start".to_string()));
        assert_eq!(sink.partials.lock().last().map(String::as_str), Some(""));
    }

    // A line is placed where a long silence before it began, above what the other side said meanwhile.
    #[tokio::test]
    async fn a_line_starts_where_its_words_began_not_at_the_silence_before_them() {
        let stream = FakeStream::new(
            |fed| {
                Ok(LiveText {
                    committed: if fed < 40 { "" } else { "Sounds good" }.into(),
                    tentative: if (36..40).contains(&fed) { " Sounds" } else { "" }.into(),
                })
            },
            || Ok("Sounds good".into()),
        );
        let sink = Arc::new(RecordingSink::default());
        let mut streams = LiveStreams::new(opening(Ok(Arc::new(stream))), sink.clone());
        (0..40).for_each(|seq| streams.feed(frame(seq), vec![0.0; 4]));
        streams.finish().await;
        assert_eq!(*sink.starts.lock(), vec![7_500.0]);
        assert!(
            sink.partials.lock().contains(&"Sounds".to_string()),
            "no space before it"
        );
    }

    #[test]
    fn a_word_respelled_where_settled_text_meets_new_never_repeats_the_text_before_it() {
        assert_eq!(find_added("Open it", "Open it now"), " now");
        assert_eq!(find_added("Run cube", "Run Kubectl now"), " Kubectl now");
    }

    #[tokio::test]
    async fn a_stream_that_fails_mid_meeting_takes_no_more_audio_and_says_so_once() {
        let stream = Arc::new(FakeStream::new(
            |_| Err(Error::Network("connection lost".into())),
            || Ok(String::new()),
        ));
        let sink = Arc::new(RecordingSink::default());
        let mut streams = LiveStreams::new(opening(Ok(stream.clone())), sink.clone());
        (0..3).for_each(|seq| streams.feed(frame(seq), vec![0.0; 4]));
        streams.finish().await;
        assert_eq!(stream.fed.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(sink.failures.lock().len(), 1);
    }

    #[tokio::test]
    async fn a_stream_that_cannot_open_says_why_once_and_feeds_nothing() {
        let sink = Arc::new(RecordingSink::default());
        let mut streams = LiveStreams::new(opening(Err("Choose a transcription model.".into())), sink.clone());
        streams.feed(frame(0), vec![0.0; 4]);
        streams.feed(frame(1), vec![0.0; 4]);
        streams.finish().await;
        assert_eq!(*sink.failures.lock(), vec!["Choose a transcription model.".to_string()]);
    }
}
