//! Who holds the microphone: a meeting's recording or a dictation, never both, and one dictation at a time. Both starts
//! ask here; a refusal names the holder, so the app can offer to stop it.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::{Error, Result};

/// What holds the microphone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MicHolder {
    Meeting,
    Dictation,
}

/// Dictations holding the microphone: at most one, but for tests that take holds side by side.
static DICTATIONS: AtomicUsize = AtomicUsize::new(0);

/// Refuses `wanted` while the other holds the microphone, or a dictation while one runs. A new recording still replaces
/// a running one, as Record always has.
pub(crate) fn require_microphone(wanted: MicHolder) -> Result<()> {
    let holder = if super::is_recording() {
        Some(MicHolder::Meeting)
    } else if DICTATIONS.load(Ordering::SeqCst) > 0 {
        Some(MicHolder::Dictation)
    } else {
        None
    };
    match holder {
        Some(MicHolder::Meeting) if wanted == MicHolder::Meeting => Ok(()),
        Some(holder) => Err(Error::MicBusy(holder)),
        None => Ok(()),
    }
}

/// A dictation's hold on the microphone, from its start until it ends; dropping it lets go.
pub(crate) struct DictationHold(());

impl DictationHold {
    /// The hold, when nothing else has the microphone.
    pub(crate) fn claim() -> Result<Self> {
        require_microphone(MicHolder::Dictation)?;
        DICTATIONS
            .compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst)
            .map_err(|_| Error::MicBusy(MicHolder::Dictation))?;
        Ok(Self(()))
    }

    /// A hold taken without asking, so session tests run side by side.
    #[cfg(test)]
    pub(crate) fn take() -> Self {
        DICTATIONS.fetch_add(1, Ordering::SeqCst);
        Self(())
    }
}

impl Drop for DictationHold {
    fn drop(&mut self) {
        DICTATIONS.fetch_sub(1, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recording::{CaptureSource, RecordingOptions, start_recording};
    use crate::search::testing::open_test_store;

    // T1: a dictation and a meeting never take the microphone from each other, and the refusal names who has it (the
    // app's Switch prompt words it).
    #[tokio::test]
    async fn mic_busy_names_the_holder_both_ways() {
        let store = open_test_store();
        let dictating = DictationHold::take();
        let options = RecordingOptions {
            source: CaptureSource::Microphone,
            title: "Standup".into(),
            calendar_event_id: None,
            calendar_meta: None,
            live_streaming: false,
        };
        let refused = start_recording(&store, options, None).await.unwrap_err();
        assert!(matches!(refused, Error::MicBusy(MicHolder::Dictation)), "{refused:?}");
        assert!(matches!(
            DictationHold::claim(),
            Err(Error::MicBusy(MicHolder::Dictation))
        ));
        drop(dictating);

        // A start or stop in progress counts as recording.
        let _recording = super::super::lock_recorder();
        assert!(matches!(
            DictationHold::claim(),
            Err(Error::MicBusy(MicHolder::Meeting))
        ));
    }
}
