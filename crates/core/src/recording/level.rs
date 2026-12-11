//! The level frame (`Event::LevelFrameMeasured`): a level-meter frame the apps also use as the capture's heartbeat.

use std::time::{Duration, Instant};

use super::tracks::AudioPacket;
use crate::events::{Event, Events};

const LEVEL_BARS: usize = 48;
/// A frame this loud (RMS) is speech; quieter is silence (the recording check, the live mic mark).
pub const SPEECH_LEVEL: f32 = 0.01;
const SEND_INTERVAL: Duration = Duration::from_millis(80);

/// Collects written packets and sends one level frame per interval.
pub(super) struct LevelMeter {
    events: Events,
    samples: Vec<f32>,
    last_sent: Instant,
}

impl LevelMeter {
    pub(super) fn new(events: Events) -> Self {
        Self {
            events,
            samples: Vec::new(),
            last_sent: Instant::now(),
        }
    }

    pub(super) fn offer(&mut self, packet: &AudioPacket) {
        self.samples.extend_from_slice(&packet.samples);
        if self.last_sent.elapsed() < SEND_INTERVAL {
            return;
        }
        self.last_sent = Instant::now();
        let event = measure_level(&self.samples);
        self.samples.clear();
        self.events.send_event(event);
    }
}

fn measure_level(samples: &[f32]) -> Event {
    let peak = samples.iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
    let sum_squares: f32 = samples.iter().map(|sample| sample * sample).sum();
    let level = (sum_squares / samples.len().max(1) as f32).sqrt();
    let bucket = (samples.len() / LEVEL_BARS).max(1);
    let mut levels: Vec<u8> = samples
        .chunks(bucket)
        .take(LEVEL_BARS)
        .map(|chunk| {
            let average = chunk.iter().map(|sample| sample.abs()).sum::<f32>() / chunk.len() as f32;
            (average.powf(0.6).min(1.0) * 255.0) as u8
        })
        .collect();
    levels.resize(LEVEL_BARS, 0);
    Event::LevelFrameMeasured {
        levels,
        level,
        peak,
        speaking: level >= SPEECH_LEVEL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(samples: &[f32]) -> (Vec<u8>, f32, f32) {
        match measure_level(samples) {
            Event::LevelFrameMeasured {
                levels, level, peak, ..
            } => (levels, level, peak),
            other => panic!("not a level frame: {other:?}"),
        }
    }

    #[test]
    fn a_frame_always_has_every_bar() {
        assert_eq!(frame(&[]).0.len(), LEVEL_BARS);
        assert_eq!(frame(&[0.5; 10]).0.len(), LEVEL_BARS);
        assert_eq!(frame(&[0.5; 1_000]).0.len(), LEVEL_BARS);
    }

    #[test]
    fn level_and_peak_follow_the_samples() {
        let (_, level, peak) = frame(&[0.5, -1.0, 0.5, -1.0]);
        assert_eq!(peak, 1.0);
        assert!((level - (0.625_f32).sqrt()).abs() < 1e-6);
    }
}
