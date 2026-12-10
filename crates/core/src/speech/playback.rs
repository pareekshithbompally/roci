//! Speech output through cpal: one clip at a time; `play_samples` blocks until the clip has played out, it's stopped, or
//! the device fails — woken by the audio callback or the stop, never by a timer.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::mpsc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use parking_lot::Mutex;

use super::Halt;
use crate::transcription::audio::resample;
use crate::{Error, Result};

fn to_internal(error: impl std::fmt::Display) -> Error {
    Error::Internal(error.to_string())
}

/// Play `samples` (mono, `rate` Hz). Returns when played out or stopped.
pub(super) fn play_samples(samples: &[f32], rate: u32, halt: &Halt) -> Result<()> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or_else(|| Error::Unavailable("No audio output device".into()))?;
    let config = device.default_output_config().map_err(to_internal)?;
    let channels = usize::from(config.channels());
    let queue = Arc::new(Mutex::new(VecDeque::from(resample(
        samples,
        rate,
        config.sample_rate(),
    )?)));

    // One wake-up ends the wait: played out, stopped, or the device failed.
    let (done, finished) = mpsc::channel::<Result<()>>();
    let (drained, failed, stopped) = (done.clone(), done.clone(), done);
    let feed = Arc::clone(&queue);
    let mut played_out = false;
    let stream = device
        .build_output_stream(
            config.config(),
            move |out: &mut [f32], _| {
                let mut queue = feed.lock();
                for frame in out.chunks_mut(channels) {
                    frame.fill(queue.pop_front().unwrap_or(0.0));
                }
                if queue.is_empty() && !played_out {
                    played_out = true;
                    let _ = drained.send(Ok(()));
                }
            },
            move |error| {
                tracing::warn!("playback error: {error}");
                let _ = failed.send(Err(to_internal(error)));
            },
            None,
        )
        .map_err(to_internal)?;
    halt.on_stop(move || {
        let _ = stopped.send(Ok(()));
    });
    stream.play().map_err(to_internal)?;
    finished.recv().unwrap_or(Ok(()))
}
