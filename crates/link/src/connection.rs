//! A device's one open connection: calls out, answers and events back, and a check that the host is still there.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use parking_lot::Mutex;
use tokio::io::{AsyncRead, AsyncWrite, split};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::{MissedTickBehavior, interval, timeout};

use crate::frame::{Frame, Head, Payload, read_frame, write_frame};
use crate::{Error, Failure};

/// How often a device asks whether the host is still there.
const PING_EVERY: Duration = Duration::from_secs(15);
/// How long either end can be silent before the connection counts as gone.
pub(crate) const SILENCE: Duration = Duration::from_secs(45);
/// How long the host has to answer a check made on waking.
const WAKE_ANSWER: Duration = Duration::from_secs(2);
/// How long a call's next piece waits for a slow line.
const INPUT_WAIT: Duration = Duration::from_secs(2);
/// Frames waiting to be written before their senders wait too.
pub(crate) const OUTGOING: usize = 64;

/// Whoever waits for a call's answer.
enum Waiting {
    Answer(oneshot::Sender<Result<Payload, Error>>),
    Events(mpsc::UnboundedSender<Result<Payload, Failure>>),
}

pub(crate) struct Connection {
    outgoing: mpsc::Sender<Frame>,
    waiting: Mutex<HashMap<u64, Waiting>>,
    next_id: AtomicU64,
    /// Frames heard so far.
    heard: watch::Sender<u64>,
    open: watch::Sender<bool>,
}

impl Connection {
    /// Runs `stream`, past its welcome, until either end closes it.
    pub(crate) fn start(stream: impl AsyncRead + AsyncWrite + Send + 'static) -> Arc<Self> {
        let (outgoing, frames) = mpsc::channel(OUTGOING);
        let connection = Arc::new(Self {
            outgoing,
            waiting: Mutex::default(),
            next_id: AtomicU64::new(1),
            heard: watch::channel(0).0,
            open: watch::channel(true).0,
        });
        let (reader, writer) = split(stream);
        let run = connection.clone();
        tokio::spawn(async move {
            let mut open = run.open.subscribe();
            tokio::select! {
                () = run.read_frames(reader) => {}
                () = write_frames(writer, frames) => {}
                () = run.send_pings() => {}
                _ = open.wait_for(|open| !open) => {}
            }
            run.close();
        });
        connection
    }

    async fn read_frames(&self, mut reader: impl AsyncRead + Unpin) {
        while let Ok(Ok(frame)) = timeout(SILENCE, read_frame(&mut reader)).await {
            self.heard.send_modify(|heard| *heard += 1);
            self.take_frame(frame);
        }
    }

    fn take_frame(&self, Frame { head, bytes }: Frame) {
        match head {
            Head::Answer { id, value } => self.finish_call(id, Ok(Payload { value, bytes })),
            Head::Failed { id, failure } => self.finish_call(id, Err(failure)),
            Head::Event { id, value } => {
                if let Some(Waiting::Events(events)) = self.waiting.lock().get(&id) {
                    let _ = events.send(Ok(Payload { value, bytes }));
                }
            }
            Head::End { id } => drop(self.waiting.lock().remove(&id)),
            _ => {}
        }
    }

    fn finish_call(&self, id: u64, result: Result<Payload, Failure>) {
        match self.waiting.lock().remove(&id) {
            Some(Waiting::Answer(answer)) => drop(answer.send(result.map_err(Error::Failed))),
            Some(Waiting::Events(events)) => drop(events.send(result)),
            None => {}
        }
    }

    async fn send_pings(&self) {
        let mut ticks = interval(PING_EVERY);
        // A phone that slept sends one ping on waking, not every one it missed.
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            ticks.tick().await;
            if self.outgoing.send(Head::Ping.into()).await.is_err() {
                return;
            }
        }
    }

    /// Closes the connection if the host doesn't answer at once: a phone wakes to sockets that only look open.
    pub(crate) async fn check(&self) {
        let mut heard = self.heard.subscribe();
        heard.mark_unchanged();
        let _ = self.outgoing.try_send(Head::Ping.into());
        if !matches!(timeout(WAKE_ANSWER, heard.changed()).await, Ok(Ok(()))) {
            self.close();
        }
    }

    pub(crate) fn close(&self) {
        self.open.send_replace(false);
        self.waiting.lock().clear();
    }

    pub(crate) async fn wait_closed(&self) {
        let _ = self.open.subscribe().wait_for(|open| !open).await;
    }

    async fn send_call(&self, method: &str, arguments: Payload, waiting: Waiting) -> Result<u64, Error> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.waiting.lock().insert(id, waiting);
        // Checked after joining the list, so a close at this moment can't leave the caller waiting.
        if !*self.open.borrow() {
            self.waiting.lock().remove(&id);
            return Err(Error::Unreachable);
        }
        let head = Head::Call {
            id,
            method: method.to_owned(),
            value: arguments.value,
        };
        let frame = Frame {
            head,
            bytes: arguments.bytes,
        };
        self.outgoing.send(frame).await.map_err(|_| Error::Unreachable)?;
        Ok(id)
    }

    pub(crate) async fn call(&self, method: &str, arguments: Payload) -> Result<Payload, Error> {
        let (answer, answered) = oneshot::channel();
        self.send_call(method, arguments, Waiting::Answer(answer)).await?;
        answered.await.unwrap_or(Err(Error::Unreachable))
    }

    pub(crate) async fn subscribe(self: &Arc<Self>, method: &str, arguments: Payload) -> Result<Subscription, Error> {
        let (events, received) = mpsc::unbounded_channel();
        let id = self.send_call(method, arguments, Waiting::Events(events)).await?;
        Ok(Subscription {
            id,
            connection: self.clone(),
            received: tokio::sync::Mutex::new(received),
        })
    }
}

/// Writes frames in order until the connection or its senders are gone.
pub(crate) async fn write_frames(mut writer: impl AsyncWrite + Unpin, mut frames: mpsc::Receiver<Frame>) {
    while let Some(frame) = frames.recv().await {
        if let Err(error) = write_frame(&mut writer, &frame).await {
            tracing::debug!("link: writing stopped: {error}");
            return;
        }
    }
}

/// The events of one call.
pub struct Subscription {
    id: u64,
    connection: Arc<Connection>,
    received: tokio::sync::Mutex<mpsc::UnboundedReceiver<Result<Payload, Failure>>>,
}

impl Subscription {
    /// The next event; None once the host ended it, `Unreachable` when the connection went first.
    pub async fn next_event(&self) -> Result<Option<Payload>, Error> {
        match self.received.lock().await.recv().await {
            Some(event) => event.map(Some).map_err(Error::Failed),
            None if *self.connection.open.borrow() => Ok(None),
            None => Err(Error::Unreachable),
        }
    }

    /// Gives the running call its next piece. A line that takes none for `INPUT_WAIT` counts as lost.
    pub async fn send_input(&self, Payload { value, bytes }: Payload) -> Result<(), Error> {
        let head = Head::Input { id: self.id, value };
        let sent = self.connection.outgoing.send_timeout(Frame { head, bytes }, INPUT_WAIT);
        sent.await.map_err(|_| Error::Unreachable)
    }

    /// Asks the host to stop; the events it still sends arrive.
    pub fn cancel(&self) {
        let _ = self.connection.outgoing.try_send(Head::Cancel { id: self.id }.into());
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        if self.connection.waiting.lock().remove(&self.id).is_some() {
            self.cancel();
        }
    }
}
