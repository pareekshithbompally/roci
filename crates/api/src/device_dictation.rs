//! A paired device's dictation written here: its sound in, the chosen speech model's words out (docs/adr/0048).

use std::future::ready;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use futures::StreamExt;
use futures::stream::{self, BoxStream};
use roci_core::models::reservation::check_unreserved;
use roci_core::recording::{MicHolder, is_recording};
use roci_core::transcription::LiveText;
use roci_core::transcription::capture::{DictationCapture, open_capture};
use roci_core::transcription::dictations::DictationId;
use tokio::sync::{OwnedMutexGuard, oneshot, watch};
use tokio::time::timeout;

use crate::conversation::DEVICE_SILENCE;
use crate::meetings::RunChoices;
use crate::{ApiResult, Backend};

/// What a device hears of its dictation. A stream that ends without `Written` failed: the device has the recording.
#[derive(Debug, Clone, PartialEq)]
pub enum DeviceWords {
    /// It is taken, and `model` (its key) writes it.
    Taken {
        model: String,
    },
    Heard(LiveText),
    /// All of it; nothing follows.
    Written {
        text: String,
    },
}

/// The one dictation written for a device. This computer's own listening comes first: the device can write its own.
#[derive(Default)]
pub(crate) struct DeviceWriting {
    turn: Arc<tokio::sync::Mutex<()>>,
    stop: watch::Sender<()>,
}

/// A device's turn, until it is dropped.
struct Turn {
    stop: watch::Receiver<()>,
    _held: OwnedMutexGuard<()>,
}

impl DeviceWriting {
    /// None while another device has its turn.
    fn take_turn(&self) -> Option<Turn> {
        let _held = self.turn.clone().try_lock_owned().ok()?;
        let stop = self.stop.subscribe();
        Some(Turn { stop, _held })
    }

    /// Ends the turn, and waits until the speech model is free.
    pub(crate) async fn give_way(&self) {
        self.stop.send_replace(());
        drop(self.turn.lock().await);
    }
}

impl Backend {
    /// Writes a device's 16 kHz mono `sound`, which ends when its user has finished. Nothing is kept here: the device
    /// saves it. Refused while this computer records, dictates or talks, and dropped once it starts to.
    pub async fn transcribe_device_speech(
        &self,
        sound: BoxStream<'static, Vec<f32>>,
    ) -> ApiResult<BoxStream<'static, DeviceWords>> {
        let turn = self.inner.device_writing.take_turn();
        let turn = turn.ok_or(roci_core::Error::MicBusy(MicHolder::Dictation))?;
        self.check_listening_free()?;
        let job = self.prepare_speech_job(&RunChoices::default()).await?;
        let model = job.make_key();
        let (hearing, heard) = watch::channel(LiveText::default());
        let (writing, written) = oneshot::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let capture = open_capture(
            job,
            self.store().clone(),
            &DictationId::new_random().0,
            Arc::new(move |text| tell_heard(&hearing, text)),
            Arc::new(|| {}),
            cancelled.clone(),
        );
        tokio::spawn(write_speech(capture, sound, writing, turn, cancelled));
        // On a slow line only the newest words go out, and the last of them never wait behind older ones.
        let heard = stream::unfold(heard, |mut heard| async move {
            heard.changed().await.ok()?;
            let text = heard.borrow_and_update().clone();
            Some((DeviceWords::Heard(text), heard))
        });
        let written =
            stream::once(written).filter_map(|text| ready(text.ok().map(|text| DeviceWords::Written { text })));
        let taken = stream::iter([DeviceWords::Taken { model }]);
        Ok(taken.chain(heard).chain(written).boxed())
    }

    /// Refuses while this computer listens for itself.
    fn check_listening_free(&self) -> ApiResult<()> {
        if is_recording() {
            return Err(roci_core::Error::MicBusy(MicHolder::Meeting).into());
        }
        if self.inner.dictation.get_current_dictation_id().is_some() {
            return Err(roci_core::Error::MicBusy(MicHolder::Dictation).into());
        }
        Ok(check_unreserved()?)
    }
}

fn tell_heard(hearing: &watch::Sender<LiveText>, text: LiveText) {
    hearing.send_if_modified(|now| {
        let is_new = *now != text;
        *now = text;
        is_new
    });
}

/// Feeds the capture until the sound ends, then sends all the words; dropped once the device goes or its turn ends.
async fn write_speech(
    capture: DictationCapture,
    sound: BoxStream<'static, Vec<f32>>,
    mut writing: oneshot::Sender<String>,
    Turn { mut stop, _held }: Turn,
    cancelled: Arc<AtomicBool>,
) {
    let written = {
        let given_up = async {
            tokio::select! {
                () = writing.closed() => {}
                _ = stop.changed() => {}
            }
        };
        tokio::pin!(given_up);
        let is_whole = tokio::select! {
            biased;
            () = &mut given_up => false,
            is_whole = feed_sound(&capture, sound) => is_whole,
        };
        if !is_whole {
            return capture.cancel().await;
        }
        tokio::select! {
            biased;
            () = &mut given_up => return cancelled.store(true, Ordering::SeqCst),
            written = capture.finish() => written,
        }
    };
    match written {
        Ok(text) => drop(writing.send(text)),
        Err(error) => tracing::warn!(%error, "a device's dictation wasn't written here"),
    }
}

/// Feeds all of a device's sound; false when it went quiet, which one still there never does.
async fn feed_sound(capture: &DictationCapture, mut sound: BoxStream<'static, Vec<f32>>) -> bool {
    loop {
        match timeout(DEVICE_SILENCE, sound.next()).await {
            Ok(Some(pcm)) => capture.feed_audio(&pcm),
            Ok(None) => return true,
            Err(_) => return false,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    // W1: the computer's own listening ends a device's turn at once, with its words unsent, and has the model after it.
    #[tokio::test(start_paused = true)]
    async fn a_devices_dictation_gives_way_to_the_computers_own() {
        let desk = DeviceWriting::default();
        let turn = desk.take_turn().unwrap();
        assert!(desk.take_turn().is_none());
        let cancelled = Arc::new(AtomicBool::new(false));
        let clip: roci_core::transcription::capture::TranscribeClip =
            Arc::new(|_| Box::pin(async { Ok("all of it".to_string()) }));
        let capture = DictationCapture::record(clip, cancelled.clone());
        let (writing, written) = oneshot::channel();
        // A device that goes on speaking.
        let sound = stream::unfold((), |()| async {
            tokio::time::sleep(Duration::from_millis(20)).await;
            Some((vec![0.1; 320], ()))
        });
        tokio::spawn(write_speech(capture, sound.boxed(), writing, turn, cancelled));
        tokio::time::sleep(Duration::from_secs(1)).await;
        desk.give_way().await;
        assert!(desk.take_turn().is_some());
        assert!(written.await.is_err());
    }
}
