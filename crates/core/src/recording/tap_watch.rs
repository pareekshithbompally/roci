//! When a system audio tap has stopped working, told apart from nothing playing: pure rules, fed the clock.

use std::time::{Duration, Instant};

use super::capture::STALL_TIMEOUT;

/// Exact zeros this long after sound mean the tap may have lost its output.
const SILENCE_TIMEOUT: Duration = Duration::from_secs(15);

/// Watches for buffers that stop: macOS sends a tap none while nothing plays, so quiet alone is not a stall.
pub(super) struct StallWatch {
    /// When to ask whether something is playing; none while the Mac is known to be quiet.
    check_at: Option<Instant>,
}

impl StallWatch {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            check_at: Some(now + STALL_TIMEOUT),
        }
    }

    /// Buffers arrived or playback changed: the tap gets the full timeout again.
    pub(super) fn rearm(&mut self, now: Instant) {
        self.check_at = Some(now + STALL_TIMEOUT);
    }

    /// Whether the tap stalled; `is_playing` is asked only at the deadline, and a quiet Mac waits for `rearm`.
    pub(super) fn is_stalled(&mut self, now: Instant, is_playing: impl FnOnce() -> bool) -> bool {
        if self.check_at.is_none_or(|at| now < at) {
            return false;
        }
        let playing = is_playing();
        if !playing {
            self.check_at = None;
        }
        playing
    }
}

/// Watches for a tap that carried sound and then delivers only exact zeros.
pub(super) struct SilenceWatch {
    limit: usize,
    heard: bool,
    zeros: usize,
}

impl SilenceWatch {
    pub(super) fn new(sample_rate: u32) -> Self {
        Self {
            limit: SILENCE_TIMEOUT.as_secs() as usize * sample_rate as usize,
            heard: false,
            zeros: 0,
        }
    }

    /// Whether these samples end a silence long enough to replace the tap.
    pub(super) fn is_lost(&mut self, samples: &[f32]) -> bool {
        match samples.iter().rposition(|sample| *sample != 0.0) {
            Some(last) => {
                self.heard = true;
                self.zeros = samples.len() - last - 1;
            }
            None => self.zeros += samples.len(),
        }
        self.heard && self.zeros >= self.limit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // T1: a recording with nothing playing said "System audio stopped" every few seconds.
    #[test]
    fn a_tap_stalls_only_while_something_plays() {
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let mut watch = StallWatch::new(start);
        assert!(!watch.is_stalled(at(2), || panic!("asked before the deadline")));
        assert!(!watch.is_stalled(at(3), || false));
        assert!(!watch.is_stalled(at(600), || panic!("asked again with no change")));

        // Playback starts: buffers get the full timeout to arrive, then their absence is a stall.
        watch.rearm(at(700));
        assert!(!watch.is_stalled(at(702), || true));
        assert!(watch.is_stalled(at(703), || true));
    }

    // T2: a tap whose output went away recorded zeros for the rest of the meeting.
    #[test]
    fn a_tap_is_lost_after_long_zeros_that_follow_sound() {
        let rate = 1_000;
        let second = vec![0.0; rate as usize];
        let mut watch = SilenceWatch::new(rate);
        assert!((0..60).all(|_| !watch.is_lost(&second)), "never heard anything");
        assert!(!watch.is_lost(&[0.5]));
        assert!((0..14).all(|_| !watch.is_lost(&second)));
        assert!(watch.is_lost(&second));
    }
}
