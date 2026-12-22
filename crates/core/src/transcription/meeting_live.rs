//! The in-call transcript: the recording's live audio transcribed as it comes; a draft with a gap is replaced later.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Weak};

use futures::future::BoxFuture;
use parking_lot::Mutex;
use serde::Serialize;
use tokio::sync::mpsc::UnboundedReceiver;

use super::adapters::{SpeechJob, SpeechRunner};
use super::audio::SAMPLE_RATE;
use super::describe_error;
use super::echo::{
    format_live_transcript, label_source, make_live_transcript_result, remove_echo, remove_echo_beside, take_latest,
};
use super::live_streams::{
    LiveStreams, OpenStream, OpenedStreams, StreamLine, StreamPiece, StreamSink, cancel_opened_streams,
};
use super::pipeline::{CancelToken, Silence, TranscribeOptions, run_sample_transcription};
use super::streaming::{LiveStream, SessionOf, open_live_stream, try_live_streams};
use super::track::{ChunkSpan, LiveEntry, TrackTranscript, accept_chunk, finish_track};
use super::turns::{Turn, make_turns};
use super::types::TranscriptResult;
use super::vad::SpeechSpan;
use crate::Result;
use crate::events::{Event, Events};
use crate::recording::{LiveChunk, MeetingSource};
use crate::store::Store;

/// A source with more audio than this waiting to be transcribed drops its oldest chunks to catch up.
const MAX_BACKLOG_MS: u64 = 120_000;

/// What the in-call transcript runs on: one chunk's transcription and the streams of a model that streams.
pub trait ChunkTranscriber: Send + Sync {
    /// Whether words are written while recording; else only who speaks is noted, for the transcript made at Stop.
    fn goes_live(&self) -> bool;
    /// Where one chunk holds speech, found on this device.
    fn find_speech(&self, samples: Vec<f32>) -> BoxFuture<'static, Result<Vec<SpeechSpan>>>;
    /// One chunk, whole (a silent one is no lines), its usage billed to `meeting_id`.
    fn transcribe_chunk(
        &self,
        samples: Vec<f32>,
        meeting_id: String,
        cancel: CancelToken,
    ) -> BoxFuture<'static, Result<TranscriptResult>>;
    /// Opens one stream; fails when the model can't stream.
    fn open_stream(&self, session_of: SessionOf) -> BoxFuture<'static, Result<Arc<dyn LiveStream>>>;
    /// Opens `count` streams, or none when the engine or model can't.
    fn try_streams(&self, count: usize, session_of: SessionOf) -> BoxFuture<'static, Option<Vec<Arc<dyn LiveStream>>>>;
}

/// The chosen speech model, through the one transcription entry (usage, cancel).
pub struct JobTranscriber {
    pub job: SpeechJob,
    /// Settings ask for live text and the model can keep up.
    pub goes_live: bool,
    pub store: Store,
}

impl ChunkTranscriber for JobTranscriber {
    fn goes_live(&self) -> bool {
        self.goes_live
    }

    fn find_speech(&self, samples: Vec<f32>) -> BoxFuture<'static, Result<Vec<SpeechSpan>>> {
        let job = self.job.clone();
        Box::pin(async move { SpeechRunner::find_speech(&job, &samples).await })
    }

    fn transcribe_chunk(
        &self,
        samples: Vec<f32>,
        meeting_id: String,
        cancel: CancelToken,
    ) -> BoxFuture<'static, Result<TranscriptResult>> {
        let (job, store) = (self.job.clone(), self.store.clone());
        Box::pin(async move {
            let options = TranscribeOptions {
                whole: true,
                cancel: Some(&cancel),
                on_progress: None,
            };
            run_sample_transcription(&job, &store, &samples, Some(&meeting_id), Silence::Empty, &options).await
        })
    }

    fn open_stream(&self, session_of: SessionOf) -> BoxFuture<'static, Result<Arc<dyn LiveStream>>> {
        let (job, store) = (self.job.clone(), self.store.clone());
        Box::pin(async move { open_live_stream(&job, &store, Some(session_of)).await })
    }

    fn try_streams(&self, count: usize, session_of: SessionOf) -> BoxFuture<'static, Option<Vec<Arc<dyn LiveStream>>>> {
        let (job, store) = (self.job.clone(), self.store.clone());
        Box::pin(async move { try_live_streams(&job, &store, count, Some(session_of)).await })
    }
}

impl LiveDraft {
    /// The draft as turns, by the final transcript's rule: lines and the words still being revised, in time order, labelled You and Others.
    pub fn list_turns(&self) -> Vec<Turn> {
        let mut entries = [self.entries.as_slice(), &self.partial].concat();
        entries.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
        make_turns(&make_live_transcript_result(&entries).segments, &[])
    }
}

/// The in-call transcript as the screen shows it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct LiveDraft {
    pub meeting_id: Option<String>,
    pub entries: Vec<LiveEntry>,
    /// The recording is still running.
    pub live: bool,
    /// Why the live transcript stopped, when there is something to fix; empty while it carries on.
    pub reason: String,
    /// A streaming model's words still being revised, one line for each side saying some.
    pub partial: Vec<LiveEntry>,
}

/// What the in-call transcript hands over at Stop: its lines and who spoke without any, echo removed, and whether nothing was lost.
#[derive(Debug, Clone, PartialEq)]
pub struct FinishedDraft {
    pub entries: Vec<LiveEntry>,
    /// Who spoke where there are no words: it labels a transcript made from the recording.
    pub spoken: Vec<LiveEntry>,
    pub complete: bool,
}

struct SessionState {
    entries: Vec<LiveEntry>,
    /// Each side's words still being revised, echo and all.
    drafts: Vec<LiveEntry>,
    /// Speech with no words: chunks that failed or were never sent.
    spoken: Vec<LiveEntry>,
    /// The next chunk number expected from each source; none until its first chunk.
    expected: HashMap<MeetingSource, u64>,
    /// Each side's transcript as its chunks are joined (chunks only; a stream settles its own lines).
    tracks: Vec<TrackTranscript>,
    /// Nothing lost: every chunk since the recording began arrived and was transcribed.
    complete: bool,
    /// No chunks go to the model: it doesn't go live, or can't go on (`Error::is_lasting`). Stop transcribes the recording.
    ended: bool,
}

struct Session {
    meeting_id: String,
    goes_live: bool,
    /// Stops the chunk being transcribed, and the session's work, when it ends.
    cancel: CancelToken,
    /// Set once the session's audio is all handled (its channel closed and its chunks transcribed or fed).
    done: CancelToken,
    state: Mutex<SessionState>,
    /// A streaming model's streams, one per side; None when the model goes live in chunks.
    streams: Mutex<Option<LiveStreams>>,
    streams_opened: Option<OpenedStreams>,
    /// The streams opened at Record, each taken by its side's first frame.
    opened: Mutex<Vec<(MeetingSource, Arc<dyn LiveStream>)>>,
}

struct Inner {
    events: Events,
    draft: Mutex<LiveDraft>,
    session: Mutex<Option<Arc<Session>>>,
    /// Streams opened at Record for the recording about to start; its session takes them.
    prepared: Mutex<Vec<(MeetingSource, Arc<dyn LiveStream>)>>,
    /// The meeting that took the prepared streams, once one has; their usage is billed to it.
    prepared_for: Mutex<SessionOf>,
}

/// The in-call transcript of the recording running now. Cheap to clone; every clone shares the one session and draft.
#[derive(Clone)]
pub struct MeetingLive {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for MeetingLive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MeetingLive").finish_non_exhaustive()
    }
}

/// Abandons streams opened but never used (a side that sent no audio, or a Record that failed).
fn cancel_streams(streams: Vec<(MeetingSource, Arc<dyn LiveStream>)>) {
    if streams.is_empty() {
        return;
    }
    let cancelling = async move {
        futures::future::join_all(streams.iter().map(|(_, s)| s.cancel())).await;
    };
    match tokio::runtime::Handle::try_current() {
        Ok(runtime) => {
            runtime.spawn(cancelling);
        }
        Err(_) => tracing::error!("no runtime to close unused live streams"),
    }
}

/// Falling behind: a source with more than the backlog limit waiting drops its oldest chunks.
pub fn shed_backlog(waiting: &mut VecDeque<LiveChunk>) -> usize {
    let backlog = |waiting: &VecDeque<LiveChunk>, source| {
        waiting
            .iter()
            .filter(|c| c.source == source)
            .map(|c| c.end_ms.saturating_sub(c.start_ms))
            .sum::<u64>()
    };
    let mut shed = 0;
    for source in [MeetingSource::Microphone, MeetingSource::System] {
        while backlog(waiting, source) > MAX_BACKLOG_MS {
            let Some(oldest) = waiting.iter().position(|c| c.source == source) else {
                break;
            };
            waiting.remove(oldest);
            shed += 1;
        }
    }
    shed
}

fn to_span(chunk: &LiveChunk) -> ChunkSpan {
    ChunkSpan {
        start_ms: chunk.start_ms as f64,
        end_ms: chunk.end_ms as f64,
        overlap_ms: chunk.overlap_ms as f64,
        tail_ms: chunk.tail_ms as f64,
    }
}

impl SessionState {
    /// `lines`' other side: what the speakers played, for the echo check.
    fn list_system(lines: &[LiveEntry]) -> Vec<LiveEntry> {
        let system = lines.iter().filter(|line| line.source == MeetingSource::System);
        system.cloned().collect()
    }

    /// The settled lines, echo removed.
    fn list_heard(&self) -> Vec<LiveEntry> {
        remove_echo_beside(&self.entries, &Self::list_system(&self.drafts))
    }

    /// The words still being revised, echo removed.
    fn list_partials(&self) -> Vec<LiveEntry> {
        remove_echo_beside(&self.drafts, &Self::list_system(&self.entries))
    }
}

/// A stream's line on the session's timeline.
fn to_entry(line: StreamLine) -> LiveEntry {
    LiveEntry {
        source: line.source,
        start_ms: line.start_ms,
        end_ms: line.end_ms,
        text: line.text,
        timed: false,
    }
}

/// A stream's lines join the session's draft (echo removed) the same way chunk results do.
struct SessionSink {
    live: MeetingLive,
    session: Weak<Session>,
}

impl StreamSink for SessionSink {
    fn add_line(&self, line: StreamLine) {
        let Some(session) = self.session.upgrade() else { return };
        {
            let mut state = session.state.lock();
            // The words being revised have just settled into this line.
            state.drafts.retain(|draft| draft.source != line.source);
            state.entries.push(to_entry(line));
        }
        self.live.show_draft(&session);
    }

    fn set_partial(&self, line: StreamLine) {
        let Some(session) = self.session.upgrade() else { return };
        let partial = {
            let mut state = session.state.lock();
            state.drafts.retain(|draft| draft.source != line.source);
            if !line.text.is_empty() {
                state.drafts.push(to_entry(line));
            }
            state.list_partials()
        };
        if !self.live.is_current(&session) {
            return;
        }
        self.live.inner.draft.lock().partial = partial;
        self.live.announce_draft();
    }

    fn fail(&self, reason: String) {
        if let Some(session) = self.session.upgrade() {
            self.live.mark_failed(&session, Some(reason));
        }
    }
}

impl MeetingLive {
    /// No session yet; draft changes are announced on `events`.
    pub fn new(events: Events) -> Self {
        Self {
            inner: Arc::new(Inner {
                events,
                draft: Mutex::new(LiveDraft::default()),
                session: Mutex::new(None),
                prepared: Mutex::new(Vec::new()),
                prepared_for: Mutex::new(SessionOf::default()),
            }),
        }
    }

    fn is_current(&self, session: &Arc<Session>) -> bool {
        self.inner
            .session
            .lock()
            .as_ref()
            .is_some_and(|s| Arc::ptr_eq(s, session))
    }

    /// Announces the draft as it stands.
    fn announce_draft(&self) {
        let draft = self.inner.draft.lock().clone();
        let Some(meeting_id) = draft.meeting_id else { return };
        let tentative = draft
            .partial
            .iter()
            .filter(|p| !p.text.trim().is_empty())
            .map(|p| format!("{}: {}", label_source(p.source), p.text.trim()))
            .collect::<Vec<_>>()
            .join("\n");
        self.inner.events.send_event(Event::LiveTextUpdated {
            meeting_id: Some(meeting_id),
            committed: format_live_transcript(&draft.entries),
            tentative,
        });
    }

    /// The draft, echo removed, shown.
    fn show_draft(&self, session: &Arc<Session>) {
        let entries = session.state.lock().list_heard();
        if !self.is_current(session) {
            return;
        }
        self.inner.draft.lock().entries = entries;
        self.announce_draft();
    }

    /// A chunk was lost: the draft has a gap, which the screen says.
    fn mark_failed(&self, session: &Arc<Session>, reason: Option<String>) {
        session.state.lock().complete = false;
        let Some(reason) = reason.filter(|_| self.is_current(session)) else {
            return;
        };
        {
            let mut draft = self.inner.draft.lock();
            if draft.reason.is_empty() {
                draft.reason = reason;
            }
        }
        self.announce_draft();
    }

    /// Stops a session's work and waits for it to stop; what it heard is no longer whole.
    async fn abandon(session: &Arc<Session>) {
        session.state.lock().complete = false;
        session.cancel.cancel();
        session.done.cancelled().await;
        let streams = session.streams.lock().take();
        if let Some(streams) = streams {
            streams.cancel().await;
        }
        if let Some(opened) = &session.streams_opened {
            cancel_opened_streams(opened).await;
        }
        cancel_streams(std::mem::take(&mut *session.opened.lock()));
    }

    /// Each source's chunks arrive numbered 0, 1, 2…; a number skipped is a chunk never received.
    fn check_sequence(&self, session: &Arc<Session>, chunk: &LiveChunk) {
        let gap = {
            let mut state = session.state.lock();
            let expected = state.expected.insert(chunk.source, chunk.seq + 1);
            match expected {
                None if chunk.seq != 0 => {
                    state.complete = false;
                    false
                }
                Some(expected) => expected != chunk.seq,
                None => false,
            }
        };
        if gap {
            self.mark_failed(session, None);
        }
    }

    /// One chunk's words; where there are none to have, who spoke.
    async fn handle_chunk(&self, session: &Arc<Session>, transcriber: &dyn ChunkTranscriber, chunk: LiveChunk) {
        let ended = session.state.lock().ended;
        if !ended && self.transcribe_chunk(session, transcriber, &chunk).await {
            return;
        }
        if !session.cancel.is_cancelled() {
            Self::note_speech(session, transcriber, chunk).await;
        }
    }

    /// Notes where a side spoke, without words, so the transcript made at Stop can say who.
    async fn note_speech(session: &Session, transcriber: &dyn ChunkTranscriber, chunk: LiveChunk) {
        let spans = match transcriber.find_speech(chunk.samples).await {
            Ok(spans) => spans,
            Err(error) => return tracing::warn!("who spoke wasn't noted: {error}"),
        };
        let to_ms = |sample: i64| chunk.start_ms as f64 + sample as f64 * 1_000.0 / f64::from(SAMPLE_RATE);
        let mut state = session.state.lock();
        state.spoken.extend(spans.iter().map(|span| LiveEntry {
            source: chunk.source,
            start_ms: to_ms(span.start_sample),
            end_ms: to_ms(span.end_sample),
            text: String::new(),
            timed: true,
        }));
        // Checked as it comes: the next recording replaces the sound it is checked against.
        state.spoken = remove_echo(&state.spoken);
    }

    /// One chunk through the one transcription entry, joined into its side's transcript; false when it failed.
    async fn transcribe_chunk(
        &self,
        session: &Arc<Session>,
        transcriber: &dyn ChunkTranscriber,
        chunk: &LiveChunk,
    ) -> bool {
        let (source, span) = (chunk.source, to_span(chunk));
        let result = transcriber
            .transcribe_chunk(
                chunk.samples.clone(),
                session.meeting_id.clone(),
                session.cancel.clone(),
            )
            .await;
        match result {
            Ok(result) => {
                if !self.is_current(session) {
                    return true;
                }
                {
                    let mut state = session.state.lock();
                    let index = match state.tracks.iter().position(|t| t.source == source) {
                        Some(index) => index,
                        None => {
                            let kept: Vec<LiveEntry> =
                                state.entries.iter().filter(|e| e.source == source).cloned().collect();
                            state.tracks.push(TrackTranscript::new(source, kept));
                            state.tracks.len() - 1
                        }
                    };
                    accept_chunk(&mut state.tracks[index], span, &result);
                    let track = state.tracks[index].clone();
                    show_track(&mut state, &track);
                }
                self.show_draft(session);
                true
            }
            Err(_) if session.cancel.is_cancelled() => false,
            Err(error) => {
                tracing::error!("live chunk failed: {error}");
                session.state.lock().ended = error.is_lasting();
                self.mark_failed(session, Some(describe_error(&error)));
                false
            }
        }
    }

    /// Takes in a chunk: numbered, then fed to the streams or queued (shedding a backlog).
    fn take_chunk(&self, session: &Arc<Session>, chunk: LiveChunk, waiting: &mut VecDeque<LiveChunk>) {
        self.check_sequence(session, &chunk);
        let mut streams = session.streams.lock();
        if let Some(streams) = streams.as_mut() {
            let piece = StreamPiece {
                source: chunk.source,
                start_ms: chunk.start_ms as f64,
                end_ms: chunk.end_ms as f64,
            };
            streams.feed(piece, chunk.samples);
            return;
        }
        drop(streams);
        waiting.push_back(chunk);
        if shed_backlog(waiting) > 0 {
            self.mark_failed(session, None);
        }
    }

    /// The session's loop: takes every chunk as it comes and transcribes the queue one chunk at a time.
    async fn run_session(
        self,
        session: Arc<Session>,
        transcriber: Arc<dyn ChunkTranscriber>,
        mut chunks: UnboundedReceiver<LiveChunk>,
    ) {
        let mut waiting: VecDeque<LiveChunk> = VecDeque::new();
        let mut open = true;
        loop {
            if waiting.is_empty() {
                if !open {
                    break;
                }
                let next = tokio::select! {
                    next = chunks.recv() => next,
                    () = session.cancel.cancelled() => None,
                };
                match next {
                    Some(chunk) => self.take_chunk(&session, chunk, &mut waiting),
                    None => break,
                }
            }
            while open {
                match chunks.try_recv() {
                    Ok(chunk) => self.take_chunk(&session, chunk, &mut waiting),
                    Err(tokio::sync::mpsc::error::TryRecvError::Empty) => break,
                    Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => open = false,
                }
            }
            if session.cancel.is_cancelled() {
                break;
            }
            if let Some(chunk) = waiting.pop_front() {
                self.handle_chunk(&session, transcriber.as_ref(), chunk).await;
            }
        }
        session.done.cancel();
    }

    /// Before Record: tries real-time for each side the recording will capture.
    pub async fn prepare_live_streams(&self, transcriber: &dyn ChunkTranscriber, sides: &[MeetingSource]) -> bool {
        self.release_live_streams();
        let owner = SessionOf::default();
        *self.inner.prepared_for.lock() = Arc::clone(&owner);
        let Some(streams) = transcriber.try_streams(sides.len(), owner).await else {
            return false;
        };
        *self.inner.prepared.lock() = sides.iter().copied().zip(streams).collect();
        true
    }

    /// Record failed: the streams opened for it are closed.
    pub fn release_live_streams(&self) {
        cancel_streams(std::mem::take(&mut *self.inner.prepared.lock()));
    }

    /// Starts transcribing a recording's live audio, dropping any earlier session; call from the async runtime.
    pub fn start_live_transcript(
        &self,
        meeting_id: &str,
        transcriber: Arc<dyn ChunkTranscriber>,
        chunks: UnboundedReceiver<LiveChunk>,
        streaming: bool,
    ) {
        let previous = self.inner.session.lock().clone();
        if let Some(previous) = previous {
            if previous.meeting_id == meeting_id {
                return;
            }
            *self.inner.session.lock() = None;
            tokio::spawn(async move { Self::abandon(&previous).await });
        }
        let goes_live = transcriber.goes_live();
        let kept = {
            let mut draft = self.inner.draft.lock();
            if draft.meeting_id.as_deref() != Some(meeting_id) {
                draft.entries.clear();
            }
            draft.meeting_id = Some(meeting_id.to_string());
            draft.live = goes_live;
            draft.reason.clear();
            draft.partial.clear();
            draft.entries.clone()
        };
        let opened = std::mem::take(&mut *self.inner.prepared.lock());
        let session_of = Arc::clone(&*self.inner.prepared_for.lock());
        if !opened.is_empty() {
            *session_of.lock() = Some(meeting_id.to_string());
        }
        let session = Arc::new_cyclic(|weak: &Weak<Session>| {
            let streams = streaming.then(|| {
                let session = weak.clone();
                let transcriber = Arc::clone(&transcriber);
                let meeting = meeting_id.to_string();
                let open: OpenStream = Arc::new(move |side| {
                    let ready = session.upgrade().and_then(|session: Arc<Session>| {
                        let mut opened = session.opened.lock();
                        let index = opened.iter().position(|(s, _)| *s == side)?;
                        Some(opened.remove(index).1)
                    });
                    match ready {
                        Some(stream) => Box::pin(async move { Ok(stream) }),
                        None => transcriber.open_stream(Arc::new(Mutex::new(Some(meeting.clone())))),
                    }
                });
                let sink = Arc::new(SessionSink {
                    live: self.clone(),
                    session: weak.clone(),
                });
                LiveStreams::new(open, sink)
            });
            let streams_opened = streams.as_ref().map(LiveStreams::get_opened_streams);
            Session {
                meeting_id: meeting_id.to_string(),
                goes_live,
                cancel: CancelToken::new(),
                done: CancelToken::new(),
                state: Mutex::new(SessionState {
                    entries: kept,
                    drafts: Vec::new(),
                    spoken: Vec::new(),
                    expected: HashMap::new(),
                    tracks: Vec::new(),
                    complete: goes_live,
                    ended: !goes_live,
                }),
                streams: Mutex::new(streams),
                streams_opened,
                opened: Mutex::new(opened),
            }
        });
        *self.inner.session.lock() = Some(Arc::clone(&session));
        self.announce_draft();
        tokio::spawn(self.clone().run_session(session, transcriber, chunks));
    }

    /// Whether a recording's in-call transcript is running (its chunks still arriving or being transcribed).
    pub fn is_live_transcript_active(&self, meeting_id: &str) -> bool {
        self.inner
            .session
            .lock()
            .as_ref()
            .is_some_and(|s| s.goes_live && s.meeting_id == meeting_id)
    }

    /// After Stop: the queued chunks are transcribed or the streams finished.
    pub async fn finish_live_transcript(
        &self,
        meeting_id: &str,
        cancel: Option<&CancelToken>,
    ) -> Option<FinishedDraft> {
        let session = self
            .inner
            .session
            .lock()
            .clone()
            .filter(|s| s.meeting_id == meeting_id)?;
        let settled = async {
            session.done.cancelled().await;
            let streams = session.streams.lock().take();
            if let Some(streams) = streams {
                streams.finish().await;
            }
        };
        match cancel {
            Some(cancel) => {
                tokio::select! {
                    () = settled => {}
                    () = cancel.cancelled() => Self::abandon(&session).await,
                }
            }
            None => settled.await,
        }
        cancel_streams(std::mem::take(&mut *session.opened.lock()));
        let (entries, spoken, complete) = {
            let mut state = session.state.lock();
            let mut tracks = std::mem::take(&mut state.tracks);
            for track in &mut tracks {
                finish_track(track);
                show_track(&mut state, track);
            }
            (
                remove_echo(&state.entries),
                std::mem::take(&mut state.spoken),
                state.complete,
            )
        };
        let current = {
            let mut slot = self.inner.session.lock();
            let current = slot.as_ref().is_some_and(|s| Arc::ptr_eq(s, &session));
            if current {
                *slot = None;
            }
            current
        };
        if current {
            {
                let mut draft = self.inner.draft.lock();
                draft.entries = entries.clone();
                draft.live = false;
                draft.partial.clear();
            }
            self.announce_draft();
        }
        Some(FinishedDraft {
            entries,
            spoken,
            complete,
        })
    }

    /// The draft as it stands.
    pub fn get_live_draft(&self) -> LiveDraft {
        self.inner.draft.lock().clone()
    }

    /// Whether `meeting_id` is being recorded with an in-call transcript now; reads no text.
    pub fn is_recording(&self, meeting_id: &str) -> bool {
        let draft = self.inner.draft.lock();
        draft.live && draft.meeting_id.as_deref() == Some(meeting_id)
    }

    /// The transcript so far of the meeting being recorded now, as a model reads it; None for any other meeting.
    pub fn get_running_transcript(&self, meeting_id: &str, chars: Option<usize>) -> Option<String> {
        let draft = self.inner.draft.lock();
        if !draft.live || draft.meeting_id.as_deref() != Some(meeting_id) {
            return None;
        }
        let text = format_live_transcript(&draft.entries);
        Some(chars.map_or(text.clone(), |chars| take_latest(&text, chars)))
    }
}

/// The session's lines with a side's lines brought up to date.
fn show_track(state: &mut SessionState, track: &TrackTranscript) {
    state.entries.retain(|e| e.source != track.source);
    state.entries.extend(track.entries.iter().cloned());
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tokio::sync::mpsc;

    use super::*;
    use crate::Error;
    use crate::transcription::LiveText;
    use crate::transcription::streaming::tests::FakeStream;

    /// Answers each chunk in turn; a `None` answer waits until cancelled.
    #[derive(Default)]
    struct FakeTranscriber {
        answers: Mutex<VecDeque<Option<Result<TranscriptResult>>>>,
        calls: AtomicUsize,
        streams: Mutex<Option<Vec<Arc<dyn LiveStream>>>>,
        not_live: bool,
    }

    impl FakeTranscriber {
        fn answering(answers: Vec<Option<Result<&str>>>) -> Arc<Self> {
            let answers = answers
                .into_iter()
                .map(|a| a.map(|a| a.map(TranscriptResult::from_text)))
                .collect();
            Arc::new(Self {
                answers: Mutex::new(answers),
                ..Default::default()
            })
        }
    }

    impl ChunkTranscriber for FakeTranscriber {
        fn goes_live(&self) -> bool {
            !self.not_live
        }

        /// Speech in each chunk's first second.
        fn find_speech(&self, _samples: Vec<f32>) -> BoxFuture<'static, Result<Vec<SpeechSpan>>> {
            let span = SpeechSpan {
                start_sample: 0,
                end_sample: 16_000,
            };
            Box::pin(async move { Ok(vec![span]) })
        }

        fn transcribe_chunk(
            &self,
            _samples: Vec<f32>,
            _meeting_id: String,
            cancel: CancelToken,
        ) -> BoxFuture<'static, Result<TranscriptResult>> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let answer = self
                .answers
                .lock()
                .pop_front()
                .unwrap_or(Some(Ok(TranscriptResult::default())));
            Box::pin(async move {
                match answer {
                    Some(answer) => answer,
                    None => {
                        cancel.cancelled().await;
                        Err(Error::Cancelled)
                    }
                }
            })
        }

        fn open_stream(&self, _session_of: SessionOf) -> BoxFuture<'static, Result<Arc<dyn LiveStream>>> {
            Box::pin(async { Err(Error::InvalidInput("no stream".into())) })
        }

        fn try_streams(
            &self,
            _count: usize,
            _session_of: SessionOf,
        ) -> BoxFuture<'static, Option<Vec<Arc<dyn LiveStream>>>> {
            let streams = self.streams.lock().take();
            Box::pin(async move { streams })
        }
    }

    fn chunk(source: MeetingSource, start_ms: u64, end_ms: u64, seq: u64) -> LiveChunk {
        LiveChunk {
            source,
            start_ms,
            end_ms,
            overlap_ms: 0,
            tail_ms: 0,
            samples: vec![0.0; 4],
            seq,
        }
    }

    fn entry(source: MeetingSource, start_ms: f64, end_ms: f64, text: &str) -> LiveEntry {
        LiveEntry {
            source,
            start_ms,
            end_ms,
            text: text.into(),
            timed: false,
        }
    }

    use MeetingSource::{Microphone, System};

    fn start(
        live: &MeetingLive,
        id: &str,
        transcriber: Arc<FakeTranscriber>,
        streaming: bool,
    ) -> mpsc::UnboundedSender<LiveChunk> {
        let (sender, receiver) = mpsc::unbounded_channel();
        live.start_live_transcript(id, transcriber, receiver, streaming);
        sender
    }

    #[tokio::test]
    async fn transcribes_each_chunk_whole_in_order_and_stop_keeps_the_draft() {
        let live = MeetingLive::new(Events::new());
        let sender = start(
            &live,
            "m1",
            FakeTranscriber::answering(vec![Some(Ok("First.")), Some(Ok("Second."))]),
            false,
        );
        sender.send(chunk(Microphone, 0, 6_000, 0)).unwrap();
        sender.send(chunk(System, 6_000, 12_000, 0)).unwrap();
        drop(sender);
        let draft = live.finish_live_transcript("m1", None).await.unwrap();
        let expected = vec![
            entry(Microphone, 0.0, 6_000.0, "First."),
            entry(System, 6_000.0, 12_000.0, "Second."),
        ];
        assert_eq!(
            draft,
            FinishedDraft {
                entries: expected.clone(),
                spoken: vec![],
                complete: true
            }
        );
        let shown = live.get_live_draft();
        assert_eq!(
            (shown.meeting_id.as_deref(), shown.live, shown.reason.as_str()),
            (Some("m1"), false, "")
        );
        assert_eq!(shown.entries, expected);
        assert!(!live.is_live_transcript_active("m1"));
    }

    // A refused model is asked again for every chunk, or one dropped connection ends the live transcript.
    #[tokio::test]
    async fn a_refusal_ends_live_and_a_lost_connection_does_not() {
        for (error, calls) in [
            (Error::Refused("the limit is reached".into()), 1),
            (Error::Network("the limit is reached".into()), 3),
        ] {
            let live = MeetingLive::new(Events::new());
            let transcriber = FakeTranscriber::answering(vec![Some(Err(error))]);
            let sender = start(&live, "m2", transcriber.clone(), false);
            for seq in 0..3 {
                sender
                    .send(chunk(Microphone, seq * 6_000, (seq + 1) * 6_000, seq))
                    .unwrap();
            }
            drop(sender);
            let draft = live.finish_live_transcript("m2", None).await.unwrap();
            assert_eq!(transcriber.calls.load(Ordering::SeqCst), calls);
            assert!(!draft.complete);
            assert_eq!(live.get_live_draft().reason, "the limit is reached");
            // The chunks with no words still say who spoke; the lost connection's later ones were silent.
            assert_eq!(draft.spoken.len(), 4 - calls);
        }
    }

    // A meeting whose model doesn't go live is sent to it anyway, looks live, or its transcript has no speakers.
    #[tokio::test]
    async fn without_live_text_only_who_spoke_is_noted() {
        let live = MeetingLive::new(Events::new());
        let transcriber = Arc::new(FakeTranscriber {
            not_live: true,
            ..Default::default()
        });
        let sender = start(&live, "m3", transcriber.clone(), false);
        sender.send(chunk(System, 6_000, 12_000, 0)).unwrap();
        drop(sender);
        assert!(!live.get_live_draft().live && !live.is_live_transcript_active("m3"));
        let draft = live.finish_live_transcript("m3", None).await.unwrap();
        assert!(!draft.complete);
        assert_eq!(transcriber.calls.load(Ordering::SeqCst), 0);
        let spoke = LiveEntry {
            timed: true,
            ..entry(System, 6_000.0, 7_000.0, "")
        };
        assert_eq!(draft.spoken, [spoke]);
        assert!(live.get_live_draft().entries.is_empty(), "nothing shows as a line");
    }

    #[tokio::test]
    async fn a_chunk_number_skipped_marks_a_gap_and_a_late_join_is_not_whole() {
        let live = MeetingLive::new(Events::new());
        let sender = start(&live, "m4", FakeTranscriber::answering(vec![Some(Ok("Hi."))]), false);
        sender.send(chunk(Microphone, 0, 6_000, 0)).unwrap();
        sender.send(chunk(Microphone, 12_000, 18_000, 2)).unwrap();
        drop(sender);
        assert!(!live.finish_live_transcript("m4", None).await.unwrap().complete);

        let sender = start(
            &live,
            "m-joined",
            FakeTranscriber::answering(vec![Some(Ok("Joined.")), Some(Ok("Again."))]),
            false,
        );
        sender.send(chunk(Microphone, 30_000, 36_000, 5)).unwrap();
        sender.send(chunk(Microphone, 36_000, 42_000, 6)).unwrap();
        drop(sender);
        let draft = live.finish_live_transcript("m-joined", None).await.unwrap();
        assert_eq!(draft.entries.len(), 2);
        assert!(!draft.complete);
        assert_eq!(live.get_live_draft().reason, "", "it carries on without a reason");
    }

    #[tokio::test]
    async fn cancelling_the_wait_stops_the_chunk_in_flight_and_drops_the_queue() {
        let live = MeetingLive::new(Events::new());
        let transcriber = FakeTranscriber::answering(vec![None, Some(Ok("never"))]);
        let sender = start(&live, "m9", transcriber.clone(), false);
        sender.send(chunk(Microphone, 0, 6_000, 0)).unwrap();
        sender.send(chunk(Microphone, 6_000, 12_000, 1)).unwrap();
        let cancel = CancelToken::new();
        let stopper = cancel.clone();
        tokio::spawn(async move {
            tokio::task::yield_now().await;
            stopper.cancel();
        });
        let draft = live.finish_live_transcript("m9", Some(&cancel)).await.unwrap();
        assert!(!draft.complete);
        assert_eq!(transcriber.calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn stopping_a_meeting_never_touches_the_next_recordings_session() {
        let live = MeetingLive::new(Events::new());
        let _first = start(&live, "m7", FakeTranscriber::answering(vec![]), false);
        let _second = start(&live, "m8", FakeTranscriber::answering(vec![]), false);
        assert!(live.finish_live_transcript("m7", None).await.is_none());
        assert!(live.is_live_transcript_active("m8"));
        let draft = live.get_live_draft();
        assert_eq!((draft.meeting_id.as_deref(), draft.live), (Some("m8"), true));
        assert!(live.finish_live_transcript("unknown", None).await.is_none());
    }

    #[tokio::test]
    async fn a_new_recording_starts_empty_and_the_same_one_keeps_its_draft() {
        let live = MeetingLive::new(Events::new());
        let sender = start(
            &live,
            "m-again",
            FakeTranscriber::answering(vec![Some(Ok("First."))]),
            false,
        );
        sender.send(chunk(Microphone, 0, 6_000, 0)).unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            while live.get_live_draft().entries.is_empty() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        let _ignored = start(&live, "m-again", FakeTranscriber::answering(vec![]), false);
        assert_eq!(
            live.get_live_draft().entries,
            vec![entry(Microphone, 0.0, 6_000.0, "First.")]
        );
        let _next = start(&live, "m-new", FakeTranscriber::answering(vec![]), false);
        assert!(live.get_live_draft().entries.is_empty());
    }

    #[tokio::test]
    async fn record_tries_real_time_for_each_side_and_each_sides_first_frame_uses_its_stream() {
        let live = MeetingLive::new(Events::new());
        let side = |word: &'static str| {
            Arc::new(FakeStream::new(
                move |_| {
                    Ok(LiveText {
                        committed: word.into(),
                        tentative: String::new(),
                    })
                },
                move || Ok(word.into()),
            )) as Arc<dyn LiveStream>
        };
        let transcriber = FakeTranscriber::answering(vec![]);
        *transcriber.streams.lock() = Some(vec![side("Mine."), side("Theirs.")]);
        assert!(
            live.prepare_live_streams(transcriber.as_ref(), &[Microphone, System])
                .await
        );
        let sender = start(&live, "m-stream", transcriber.clone(), true);
        sender.send(chunk(Microphone, 0, 250, 0)).unwrap();
        sender.send(chunk(System, 0, 250, 0)).unwrap();
        drop(sender);
        let draft = live.finish_live_transcript("m-stream", None).await.unwrap();
        let mut lines: Vec<String> = draft
            .entries
            .iter()
            .map(|e| format!("{}: {}", label_source(e.source), e.text))
            .collect();
        lines.sort();
        assert_eq!(lines, vec!["Others: Theirs.", "You: Mine."]);
        // a model that refuses real-time keeps nothing open (the recorder sends chunks)
        assert!(
            !live
                .prepare_live_streams(transcriber.as_ref(), &[Microphone, System])
                .await
        );
    }

    // The speakers' words show under You for as long as they are still being revised.
    #[tokio::test]
    async fn words_still_being_revised_show_without_the_echo_and_with_your_own() {
        let show = async |mine: &'static str| {
            let side = |words: &'static str| {
                let feed = move |_| {
                    Ok(LiveText {
                        committed: String::new(),
                        tentative: words.into(),
                    })
                };
                Arc::new(FakeStream::new(feed, || Ok(String::new()))) as Arc<dyn LiveStream>
            };
            let live = MeetingLive::new(Events::new());
            let transcriber = FakeTranscriber::answering(vec![]);
            *transcriber.streams.lock() = Some(vec![side(mine), side(" Can everyone hear me now")]);
            live.prepare_live_streams(transcriber.as_ref(), &[Microphone, System])
                .await;
            let sender = start(&live, "m-echo", transcriber, true);
            for source in [Microphone, System] {
                sender.send(chunk(source, 0, 250, 0)).unwrap();
            }
            let both_heard = async {
                while !live.get_live_draft().partial.iter().any(|p| p.source == System) {
                    tokio::task::yield_now().await;
                }
                live.get_live_draft().partial
            };
            let partial = tokio::time::timeout(std::time::Duration::from_secs(5), both_heard);
            let shown = partial.await.unwrap();
            shown
                .iter()
                .map(|p| format!("{}: {}", label_source(p.source), p.text))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            show(" can everyone here me").await,
            ["Others: Can everyone hear me now"]
        );
        let own = show(" Yes loud and clear").await;
        assert!(own.contains(&"You: Yes loud and clear".to_string()), "{own:?}");
    }

    // T1: someone still speaking shows twice: their settled words, then a second block of the ones being revised.
    #[test]
    fn words_still_being_revised_continue_their_speakers_turn() {
        let say = |start_ms: f64, text: &str| LiveEntry {
            source: Microphone,
            start_ms,
            end_ms: start_ms + 2_000.0,
            text: text.into(),
            timed: true,
        };
        let draft = LiveDraft {
            entries: vec![say(0.0, "Is it in general random?")],
            partial: vec![say(4_000.0, "Or is it")],
            ..LiveDraft::default()
        };
        let turns: Vec<String> = draft.list_turns().into_iter().map(|turn| turn.text).collect();
        assert_eq!(turns, ["Is it in general random? Or is it"]);
    }

    #[tokio::test]
    async fn a_failed_record_closes_the_prepared_streams() {
        let live = MeetingLive::new(Events::new());
        let unused = Arc::new(FakeStream::new(|_| Ok(LiveText::default()), || Ok(String::new())));
        let transcriber = FakeTranscriber::answering(vec![]);
        *transcriber.streams.lock() = Some(vec![unused.clone(), unused.clone()]);
        live.prepare_live_streams(transcriber.as_ref(), &[Microphone, System])
            .await;
        live.release_live_streams();
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            while unused.cancelled.load(Ordering::SeqCst) < 2 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
    }

    #[test]
    fn falling_behind_sheds_a_sources_oldest_chunks_beyond_two_minutes_and_only_that_sources() {
        let mut waiting: VecDeque<LiveChunk> = (0..14)
            .map(|i| chunk(Microphone, i * 10_000, (i + 1) * 10_000, i))
            .chain([chunk(System, 0, 10_000, 0)])
            .collect();
        assert_eq!(shed_backlog(&mut waiting), 2);
        assert_eq!(
            waiting.iter().find(|c| c.source == Microphone).unwrap().start_ms,
            20_000
        );
        assert_eq!(waiting.iter().filter(|c| c.source == System).count(), 1);
    }
}
