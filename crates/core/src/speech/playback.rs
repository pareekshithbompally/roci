//! Speech output through cpal: chunks synthesized one ahead and played in turn, each mark reported as the speaker reaches it.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::mpsc;
use std::thread;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use parking_lot::Mutex;

use super::Halt;
use super::marks::{SpeechMark, SpokenChunk};
use crate::transcription::audio::resample;
use crate::{Error, Result};

/// A report the stream plays on through (a dropout, no real-time priority, a rerouted output): logged, never fatal.
fn is_glitch(error: &cpal::Error) -> bool {
    matches!(
        error.kind(),
        cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied | cpal::ErrorKind::DeviceChanged
    )
}

fn to_internal(error: impl std::fmt::Display) -> Error {
    Error::Internal(error.to_string())
}

/// What a reply reports as it plays: a chunk began, or one of its marks was reached.
pub(super) enum Progress<'a> {
    Chunk { index: usize, text: &'a str },
    Mark { chunk: usize, mark: &'a SpeechMark },
}

/// What playing one clip reports, in order: a cue passed, then its end (played out, stopped, or the device failed).
enum Played {
    Cue(usize),
    End(Result<()>),
}

/// Speaks `chunks` (each synthesized while the one before plays), reporting each chunk and mark as it is reached.
pub(super) fn play_chunks(
    chunks: Vec<String>,
    halt: Arc<Halt>,
    mut report: impl FnMut(Progress) + Send + 'static,
    mut synthesize: impl FnMut(&str) -> Result<SpokenChunk>,
) -> Result<()> {
    let (tx, rx) = mpsc::sync_channel::<(String, SpokenChunk)>(1);
    let player_halt = Arc::clone(&halt);
    let player = thread::spawn(move || -> Result<()> {
        for (index, (text, spoken)) in rx.into_iter().enumerate() {
            if player_halt.is_stopped() {
                break;
            }
            report(Progress::Chunk { index, text: &text });
            let cues: Vec<u64> = spoken.marks.iter().map(|mark| mark.at_ms).collect();
            play_samples(&spoken.samples, spoken.rate, &cues, &player_halt, |cue| {
                report(Progress::Mark {
                    chunk: index,
                    mark: &spoken.marks[cue],
                })
            })?;
        }
        Ok(())
    });
    for chunk in chunks {
        if halt.is_stopped() {
            break;
        }
        let spoken = match synthesize(&chunk) {
            Ok(spoken) => spoken,
            Err(error) => {
                halt.stop();
                drop(tx);
                let _ = player.join();
                return Err(error);
            }
        };
        if tx.send((chunk, spoken)).is_err() {
            break; // the player stopped
        }
    }
    drop(tx);
    player.join().map_err(|_| Error::Internal("playback panicked".into()))?
}

/// Plays `samples`, calling `on_cue` as the output callback's played frames pass each cue (ms); never a timer.
fn play_samples(samples: &[f32], rate: u32, cues_ms: &[u64], halt: &Halt, mut on_cue: impl FnMut(usize)) -> Result<()> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or_else(|| Error::Unavailable("No audio output device".into()))?;
    let config = device.default_output_config().map_err(to_internal)?;
    let channels = usize::from(config.channels());
    let out_rate = config.sample_rate();
    let queue = Arc::new(Mutex::new(VecDeque::from(resample(samples, rate, out_rate)?)));
    let cue_frames: Vec<u64> = cues_ms.iter().map(|ms| ms * u64::from(out_rate) / 1000).collect();

    // Room for every cue and each way it can end, so the audio callback never waits to report.
    let (events, inbox) = mpsc::sync_channel::<Played>(cue_frames.len() + 3);
    let (failed, stopped) = (events.clone(), events.clone());
    let feed = Arc::clone(&queue);
    let (mut played, mut next_cue, mut played_out) = (0_u64, 0, false);
    let stream = device
        .build_output_stream(
            config.config(),
            move |out: &mut [f32], _| {
                let mut queue = feed.lock();
                for frame in out.chunks_mut(channels) {
                    frame.fill(queue.pop_front().unwrap_or(0.0));
                }
                played += (out.len() / channels.max(1)) as u64;
                while cue_frames.get(next_cue).is_some_and(|at| *at <= played) {
                    let _ = events.try_send(Played::Cue(next_cue));
                    next_cue += 1;
                }
                if queue.is_empty() && !played_out {
                    played_out = true;
                    let _ = events.try_send(Played::End(Ok(())));
                }
            },
            move |error: cpal::Error| {
                tracing::warn!("playback error: {error}");
                if !is_glitch(&error) {
                    let _ = failed.try_send(Played::End(Err(to_internal(error))));
                }
            },
            None,
        )
        .map_err(to_internal)?;
    halt.on_stop(move || {
        let _ = stopped.try_send(Played::End(Ok(())));
    });
    stream.play().map_err(to_internal)?;
    loop {
        match inbox.recv() {
            Ok(Played::Cue(index)) => on_cue(index),
            Ok(Played::End(result)) => return result,
            Err(_) => return Ok(()),
        }
    }
}
