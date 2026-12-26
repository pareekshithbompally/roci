//! Where a spoken turn's time goes, for the log: never its words.

use std::time::Instant;

/// When each step of one turn was first reached.
pub(super) struct TurnTimes {
    /// The user's voice went quiet; None when the turn was sent while they still spoke.
    quiet: Option<Instant>,
    asked: Instant,
    /// The chat model's first words.
    pub(super) written: Option<Instant>,
    /// The first sentence went to the voice, and came back as sound.
    pub(super) voiced: Option<Instant>,
    pub(super) made: Option<Instant>,
    /// The reply's own first sound was heard.
    pub(super) sounded: Option<Instant>,
}

impl TurnTimes {
    pub(super) fn start(quiet: Option<Instant>) -> Self {
        Self {
            quiet,
            asked: Instant::now(),
            written: None,
            voiced: None,
            made: None,
            sounded: None,
        }
    }

    /// One line a turn: each step's time, `None` for one it never came to.
    pub(super) fn log(&self, turn: u64) {
        let gap = |from: Option<Instant>, to: Option<Instant>| Some(to?.saturating_duration_since(from?).as_millis());
        let asked = Some(self.asked);
        tracing::info!(
            turn,
            hearing_ms = ?gap(self.quiet, asked),
            answering_ms = ?gap(asked, self.written),
            voicing_ms = ?gap(self.voiced, self.made),
            silence_ms = ?gap(self.quiet.or(asked), self.sounded),
            "a spoken turn's times"
        );
    }
}
