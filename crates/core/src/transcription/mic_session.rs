//! The microphone kept open for a while, so an iPhone's keyboard can dictate while the app is in the background.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use parking_lot::Mutex;
use tokio::sync::{oneshot, watch};

use super::dictation_session::{OpenSource, SliceSource};
use crate::recording::POLL_INTERVAL;
use crate::settings::keys::{SettingKey, read_scalar};
use crate::settings::values::{SettingValues, get_value};
use crate::{Error, Result, now_ms};

const MINUTE_MS: i64 = 60_000;
/// The times the user can pick, minutes; 0: the microphone opens only while dictating.
pub const MINUTES: [u32; 5] = [0, 5, 15, 30, 60];
const DEFAULT_MINUTES: u32 = 15;

/// How long the user wants the microphone kept open.
pub fn read_mic_minutes(settings: &SettingValues) -> u32 {
    read_scalar(get_value(settings, SettingKey::MicSessionMinutes))
        .filter(|minutes| MINUTES.contains(minutes))
        .unwrap_or(DEFAULT_MINUTES)
}

/// One microphone session at a time. Cheap to clone; every clone is the same session.
#[derive(Clone)]
pub struct MicSession {
    inner: Arc<Inner>,
}

struct Inner {
    open: Mutex<Option<OpenMic>>,
    /// How often it was closed, so a microphone still opening then doesn't stay open.
    closes: AtomicU64,
    /// When it closes by itself (Unix ms); None while it is closed.
    ends_at: watch::Sender<Option<i64>>,
}

/// The dictation listening now, if any: with none, what the microphone hears is dropped at once.
type Listener = Arc<Mutex<Option<Sender<Vec<f32>>>>>;

/// The open microphone, on a thread of its own; dropping it closes the microphone.
struct OpenMic {
    listener: Listener,
    minutes: u32,
    closed: Arc<AtomicBool>,
}

impl Drop for OpenMic {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::SeqCst);
    }
}

impl Default for MicSession {
    fn default() -> Self {
        Self {
            inner: Arc::new(Inner {
                open: Mutex::default(),
                closes: AtomicU64::new(0),
                ends_at: watch::Sender::new(None),
            }),
        }
    }
}

impl MicSession {
    /// When the session closes, now and as it changes; None while it is closed.
    pub fn subscribe_end(&self) -> watch::Receiver<Option<i64>> {
        self.inner.ends_at.subscribe()
    }

    /// Opens the microphone with `open` and keeps it open for `minutes`; an open one starts its time again.
    pub(crate) async fn start(&self, minutes: u32, open: OpenSource) -> Result<()> {
        if let Some(mic) = self.inner.open.lock().as_mut() {
            mic.minutes = minutes;
        }
        if self.extend() {
            return Ok(());
        }
        let closes = self.inner.closes.load(Ordering::SeqCst);
        let (listener, closed) = (Listener::default(), Arc::new(AtomicBool::new(false)));
        let (ready, opened) = oneshot::channel();
        {
            let (session, listener, closed) = (self.clone(), Arc::clone(&listener), Arc::clone(&closed));
            std::thread::spawn(move || session.hold_open(open, &listener, &closed, ready));
        }
        let mic = OpenMic {
            listener,
            minutes,
            closed: Arc::clone(&closed),
        };
        opened
            .await
            .map_err(|_| Error::Internal("the microphone did not open".into()))??;
        {
            let mut open = self.inner.open.lock();
            if self.inner.closes.load(Ordering::SeqCst) != closes {
                return Err(Error::Internal("the microphone was closed as it opened".into()));
            }
            *open = Some(mic);
        }
        self.extend();
        // It stopped before the session knew of it.
        if closed.load(Ordering::SeqCst) {
            self.close();
            return Err(Error::Internal("the microphone stopped".into()));
        }
        tokio::spawn(self.clone().close_in_time());
        Ok(())
    }

    /// Closes the microphone now; a dictation listening keeps what it heard.
    pub fn close(&self) {
        let mut open = self.inner.open.lock();
        self.inner.closes.fetch_add(1, Ordering::SeqCst);
        drop(open.take());
        self.inner.ends_at.send_replace(None);
    }

    /// Starts the session's time again; false when it is closed.
    pub(crate) fn extend(&self) -> bool {
        let open = self.inner.open.lock();
        let Some(mic) = open.as_ref() else { return false };
        let ends_at = now_ms() + i64::from(mic.minutes) * MINUTE_MS;
        self.inner.ends_at.send_replace(Some(ends_at));
        true
    }

    /// The open microphone's audio from now on; None when the session is closed.
    pub(crate) fn listen(&self) -> Option<Box<dyn SliceSource>> {
        let open = self.inner.open.lock();
        let (sender, slices) = channel();
        *open.as_ref()?.listener.lock() = Some(sender);
        Some(Box::new(SessionSlices { slices }))
    }

    /// The session's thread: reads the microphone until the session closes or the microphone stops.
    fn hold_open(
        &self,
        open: OpenSource,
        listener: &Listener,
        closed: &AtomicBool,
        ready: oneshot::Sender<Result<()>>,
    ) {
        let mut source = match open() {
            Ok(source) => source,
            Err(error) => return drop(ready.send(Err(error))),
        };
        if ready.send(Ok(())).is_err() {
            return;
        }
        while !closed.load(Ordering::SeqCst) {
            match source.next_slice(POLL_INTERVAL) {
                Ok(Some(slice)) => {
                    let mut listening = listener.lock();
                    // A dictation that ended has let go of its end.
                    if listening.as_ref().is_some_and(|to| to.send(slice).is_err()) {
                        *listening = None;
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    tracing::warn!(%error, "the microphone session stopped");
                    closed.store(true, Ordering::SeqCst);
                    listener.lock().take();
                    return self.close_own(closed);
                }
            }
        }
        // Its dictation, if one still listens, hears that the microphone is gone.
        listener.lock().take();
    }

    /// Closes the session unless another has taken its place.
    fn close_own(&self, closed: &AtomicBool) {
        let is_own = |mic: &mut OpenMic| std::ptr::eq(Arc::as_ptr(&mic.closed), closed);
        if self.inner.open.lock().take_if(is_own).is_some() {
            self.inner.ends_at.send_replace(None);
        }
    }

    /// Waits for the session's end, however often it moves, then closes the microphone unless a dictation is using it.
    async fn close_in_time(self) {
        let mut end = self.subscribe_end();
        loop {
            let Some(ends_at) = *end.borrow_and_update() else {
                return;
            };
            let left = u64::try_from(ends_at - now_ms()).unwrap_or(0);
            tokio::select! {
                _ = end.changed() => continue,
                () = tokio::time::sleep(Duration::from_millis(left)) => {}
            }
            if !self.is_heard() {
                return self.close();
            }
            self.extend();
        }
    }

    /// Whether a dictation is listening.
    fn is_heard(&self) -> bool {
        let open = self.inner.open.lock();
        open.as_ref().is_some_and(|mic| mic.listener.lock().is_some())
    }
}

/// What a dictation hears of the open microphone.
struct SessionSlices {
    slices: Receiver<Vec<f32>>,
}

impl SliceSource for SessionSlices {
    fn next_slice(&mut self, wait: Duration) -> Result<Option<Vec<f32>>> {
        match self.slices.recv_timeout(wait) {
            Ok(slice) => Ok(Some(slice)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(Error::Internal("the microphone session ended".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A microphone that always hears the same, and says when it is closed.
    struct FakeMic(Arc<AtomicBool>);

    impl SliceSource for FakeMic {
        fn next_slice(&mut self, _wait: Duration) -> Result<Option<Vec<f32>>> {
            std::thread::sleep(Duration::from_millis(1));
            Ok(Some(vec![0.5; 16]))
        }
    }

    impl Drop for FakeMic {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    fn open_fake(closed: &Arc<AtomicBool>) -> OpenSource {
        let closed = Arc::clone(closed);
        Box::new(move || Ok(Box::new(FakeMic(closed)) as Box<dyn SliceSource>))
    }

    #[tokio::test]
    async fn dictations_share_the_open_microphone_until_the_session_closes() {
        let (session, closed) = (MicSession::default(), Arc::new(AtomicBool::new(false)));
        assert!(session.listen().is_none(), "nothing is open yet");
        session.start(5, open_fake(&closed)).await.unwrap();
        assert!(session.subscribe_end().borrow().is_some());
        for _ in 0..2 {
            let mut heard = session.listen().unwrap();
            assert_eq!(heard.next_slice(Duration::from_secs(1)).unwrap().unwrap().len(), 16);
        }
        let mut heard = session.listen().unwrap();
        session.close();
        while heard.next_slice(Duration::from_secs(1)).is_ok() {}
        while !closed.load(Ordering::SeqCst) {
            tokio::task::yield_now().await;
        }
        assert!(session.listen().is_none());
        assert_eq!(*session.subscribe_end().borrow(), None);
    }

    #[tokio::test(start_paused = true)]
    async fn the_microphone_closes_by_itself_when_its_time_is_up() {
        let (session, closed) = (MicSession::default(), Arc::new(AtomicBool::new(false)));
        session.start(1, open_fake(&closed)).await.unwrap();
        let mut end = session.subscribe_end();
        end.wait_for(Option::is_none).await.unwrap();
        assert!(session.listen().is_none());
    }

    #[tokio::test]
    async fn a_session_closed_while_its_microphone_opens_stays_closed() {
        let (session, closed) = (MicSession::default(), Arc::new(AtomicBool::new(false)));
        let (closing, fake) = (session.clone(), open_fake(&closed));
        let open: OpenSource = Box::new(move || {
            closing.close();
            fake()
        });
        assert!(session.start(5, open).await.is_err());
        assert!(session.listen().is_none());
        assert_eq!(*session.subscribe_end().borrow(), None);
    }

    #[tokio::test]
    async fn a_microphone_that_does_not_open_opens_no_session() {
        let session = MicSession::default();
        let refused: OpenSource = Box::new(|| Err(Error::Internal("no microphone".into())));
        assert!(session.start(5, refused).await.is_err());
        assert_eq!(*session.subscribe_end().borrow(), None);
    }
}
