//! A conversation whose microphone and speaker are a paired device's: orders go out, sound and position come in (docs/adr/0048).

use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt;
use futures::stream::BoxStream;
use parking_lot::Mutex;
use roci_core::speech::duplex::{DuplexAudio, DuplexListener, Playhead};
use roci_core::transcription::dictation_session::DictationLevels;
use tokio::sync::mpsc;
use tokio::task::AbortHandle;
use tokio::time::timeout;

use super::{ConversationControl, ConversationEvent, ConversationInput, ConversationStream};
use crate::transcription::DictationLevelsStream;
use crate::{ApiResult, Backend};

/// A device sends sound for as long as it listens, muted too: this long without any and it is gone.
pub(crate) const DEVICE_SILENCE: Duration = Duration::from_secs(5);

/// What a device's speaker is told to do, as `DuplexAudio` is.
#[derive(Debug, Clone, PartialEq)]
pub enum SoundOrder {
    Play { clip: u64, samples: Vec<f32>, rate: u32 },
    Pause,
    Resume,
    Clear,
}

/// What a device's audio engine tells, as `DuplexListener` hears it.
#[derive(Debug, Clone, PartialEq)]
pub enum DevicePiece {
    /// The microphone's newest sound, and where playback was then.
    Heard {
        pcm: Vec<f32>,
        playhead: Option<Playhead>,
    },
    ClipEnded(u64),
}

/// What a device is told of its conversation, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum DeviceTold {
    Event(ConversationEvent),
    Levels(DictationLevels),
    Order(SoundOrder),
}

/// A paired device's open conversation; dropping it ends it.
pub struct DeviceConversation {
    conversation: ConversationStream,
    levels: DictationLevelsStream,
    orders: mpsc::UnboundedReceiver<SoundOrder>,
}

impl DeviceConversation {
    pub fn id(&self) -> String {
        self.conversation.id()
    }

    pub fn get_control(&self) -> ConversationControl {
        self.conversation.get_control()
    }

    /// What the device is told next; None once the conversation is over.
    pub async fn next_told(&mut self) -> Option<DeviceTold> {
        tokio::select! {
            biased;
            Some(order) = self.orders.recv() => Some(DeviceTold::Order(order)),
            event = self.conversation.next_event() => event.map(DeviceTold::Event),
            Some(levels) = self.levels.next_levels() => Some(DeviceTold::Levels(levels)),
        }
    }
}

impl Backend {
    /// Opens a voice conversation with a paired device, which hears and speaks through `pieces` and what it is told.
    pub async fn start_device_conversation(
        &self,
        input: ConversationInput,
        pieces: BoxStream<'static, DevicePiece>,
    ) -> ApiResult<DeviceConversation> {
        let (audio, orders) = DeviceAudio::new(pieces);
        let conversation = self.open_conversation(input, Arc::new(audio)).await?;
        Ok(DeviceConversation {
            levels: conversation.subscribe_levels(),
            conversation,
            orders,
        })
    }
}

/// `DuplexAudio` on a paired device.
struct DeviceAudio {
    orders: mpsc::UnboundedSender<SoundOrder>,
    /// What the device sends, until `open` follows it.
    pieces: Mutex<Option<BoxStream<'static, DevicePiece>>>,
    playhead: Arc<Mutex<Option<Playhead>>>,
    following: Mutex<Option<AbortHandle>>,
}

impl DeviceAudio {
    fn new(pieces: BoxStream<'static, DevicePiece>) -> (Self, mpsc::UnboundedReceiver<SoundOrder>) {
        let (orders, told) = mpsc::unbounded_channel();
        let audio = Self {
            orders,
            pieces: Mutex::new(Some(pieces)),
            playhead: Arc::default(),
            following: Mutex::default(),
        };
        (audio, told)
    }

    fn order(&self, order: SoundOrder) {
        // Nobody listens once the device has gone: its silence ends the conversation.
        let _ = self.orders.send(order);
    }
}

/// Passes on what the device sends until it stops sending.
async fn follow_device(
    mut pieces: BoxStream<'static, DevicePiece>,
    playhead: Arc<Mutex<Option<Playhead>>>,
    listener: Arc<dyn DuplexListener>,
) {
    while let Ok(Some(piece)) = timeout(DEVICE_SILENCE, pieces.next()).await {
        match piece {
            DevicePiece::Heard { pcm, playhead: now } => {
                *playhead.lock() = now;
                listener.hear(pcm);
            }
            DevicePiece::ClipEnded(clip) => listener.end_clip(clip),
        }
    }
    listener.fail("the device stopped sending sound".into());
}

impl DuplexAudio for DeviceAudio {
    fn open(&self, listener: Arc<dyn DuplexListener>) -> roci_core::Result<()> {
        let Some(pieces) = self.pieces.lock().take() else {
            return Err(roci_core::Error::Internal("a device's sound was opened twice".into()));
        };
        let following = tokio::spawn(follow_device(pieces, self.playhead.clone(), listener));
        *self.following.lock() = Some(following.abort_handle());
        Ok(())
    }

    fn play(&self, clip: u64, samples: Vec<f32>, rate: u32) -> roci_core::Result<()> {
        self.order(SoundOrder::Play { clip, samples, rate });
        Ok(())
    }

    fn pause(&self) {
        self.order(SoundOrder::Pause);
    }

    fn resume(&self) {
        self.order(SoundOrder::Resume);
    }

    fn clear(&self) {
        *self.playhead.lock() = None;
        self.order(SoundOrder::Clear);
    }

    fn get_playhead(&self) -> Option<Playhead> {
        *self.playhead.lock()
    }

    /// The device mutes itself, without waiting for this end.
    fn set_muted(&self, _muted: bool) {}

    fn close(&self) {
        if let Some(following) = self.following.lock().take() {
            following.abort();
        }
    }
}

#[cfg(test)]
mod tests {
    use futures::stream;
    use tokio::time::Instant;

    use super::*;

    #[derive(Default)]
    struct Heard(Mutex<Vec<String>>);

    impl DuplexListener for Heard {
        fn hear(&self, pcm: Vec<f32>) {
            self.0.lock().push(format!("heard {}", pcm.len()));
        }

        fn end_clip(&self, clip: u64) {
            self.0.lock().push(format!("ended {clip}"));
        }

        fn fail(&self, _message: String) {
            self.0.lock().push("failed".into());
        }
    }

    // D1: the position is the device's last word, none after a clear; a device gone quiet ends it after five seconds.
    #[tokio::test(start_paused = true)]
    async fn a_devices_position_is_followed_and_its_silence_ends_it() {
        let at = |clip, at_ms| Some(Playhead { clip, at_ms });
        let (sender, pieces) = mpsc::unbounded_channel();
        let pieces = stream::unfold(pieces, |mut pieces| async move { Some((pieces.recv().await?, pieces)) });
        let (audio, mut orders) = DeviceAudio::new(pieces.boxed());
        let heard = Arc::new(Heard::default());
        audio.open(heard.clone()).unwrap();
        audio.play(1, vec![0.5], 24_000).unwrap();
        audio.pause();
        let send_heard = |playhead| {
            let pcm = vec![0.0; 160];
            sender.send(DevicePiece::Heard { pcm, playhead }).unwrap();
        };
        send_heard(at(1, 40));
        send_heard(at(1, 90));
        tokio::time::sleep(Duration::from_millis(1)).await;
        assert_eq!(audio.get_playhead(), at(1, 90));
        audio.clear();
        assert_eq!(audio.get_playhead(), None);
        sender.send(DevicePiece::ClipEnded(1)).unwrap();

        let quiet_from = Instant::now();
        while !heard.0.lock().contains(&"failed".to_string()) {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(quiet_from.elapsed() >= DEVICE_SILENCE);
        assert_eq!(*heard.0.lock(), ["heard 160", "heard 160", "ended 1", "failed"]);
        let (samples, rate) = (vec![0.5], 24_000);
        assert_eq!(orders.recv().await, Some(SoundOrder::Play { clip: 1, samples, rate }));
        assert_eq!(orders.recv().await, Some(SoundOrder::Pause));
        assert_eq!(orders.recv().await, Some(SoundOrder::Clear));
    }
}
