//! The computer's speech model as a stream this device's dictations are written by (docs/adr/0048).

use std::time::Duration;

use futures::FutureExt;
use futures::future::BoxFuture;
use parking_lot::Mutex;
use roci_core::transcription::LiveText;
use roci_core::transcription::dictation_session::OutsideStream;
use roci_core::transcription::streaming::LiveStream;
use roci_core::{Error, Result};
use roci_link::{Payload, Subscription};
use roci_wire::{DeviceMessage, WritingMessage, encode_pcm};
use tokio::time::timeout;

use crate::remote::{read_value, write_value};

/// How long the computer has to write the last words before this device writes them all.
const FINISH_LIMIT: Duration = Duration::from_secs(10);

/// One dictation the computer writes. Letting go of it stops that.
struct ComputerSpeech {
    computer: Subscription,
    text: Mutex<LiveText>,
}

/// Waits until the computer took the dictation; its sound may follow from then on.
pub(crate) async fn open_computer_speech(computer: Subscription) -> Result<OutsideStream> {
    let speech = ComputerSpeech {
        computer,
        text: Mutex::default(),
    };
    let WritingMessage::Taken { model } = speech.read_message().await? else {
        return Err(Error::Unavailable("the computer didn't say which model writes".into()));
    };
    Ok(OutsideStream {
        live: std::sync::Arc::new(speech),
        model,
    })
}

impl ComputerSpeech {
    async fn send(&self, message: &DeviceMessage, bytes: Vec<u8>) -> Result<()> {
        let Payload { value, .. } = write_value(message).map_err(|error| Error::Internal(error.to_string()))?;
        let sent = self.computer.send_input(Payload { value, bytes }).await;
        sent.map_err(|error| Error::Unavailable(error.to_string()))
    }

    async fn read_message(&self) -> Result<WritingMessage> {
        let answer = self.computer.next_event().await;
        let answer = answer.map_err(|error| Error::Unavailable(error.to_string()))?;
        let answer = answer.ok_or_else(|| Error::Unavailable("the computer stopped writing".into()))?;
        read_value(answer).map_err(|error| Error::Unavailable(error.to_string()))
    }
}

impl LiveStream for ComputerSpeech {
    fn feed(&self, pcm: Vec<f32>) -> BoxFuture<'_, Result<LiveText>> {
        Box::pin(async move {
            self.send(&DeviceMessage::Heard { playhead: None }, encode_pcm(&pcm))
                .await?;
            // Only what has already arrived: the microphone brings this around again in a moment.
            while let Some(message) = self.read_message().now_or_never() {
                if let WritingMessage::Heard { text } = message? {
                    *self.text.lock() = text.into();
                }
            }
            Ok(self.text.lock().clone())
        })
    }

    fn finish(&self) -> BoxFuture<'_, Result<String>> {
        Box::pin(async move {
            self.send(&DeviceMessage::Finished, Vec::new()).await?;
            let written = async {
                loop {
                    if let WritingMessage::Written { text } = self.read_message().await? {
                        return Ok(text);
                    }
                }
            };
            let late = |_| Err(Error::Unavailable("the computer took too long to write".into()));
            timeout(FINISH_LIMIT, written).await.unwrap_or_else(late)
        })
    }

    fn cancel(&self) -> BoxFuture<'_, ()> {
        Box::pin(async move { self.computer.cancel() })
    }
}
