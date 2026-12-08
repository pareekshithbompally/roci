//! Who holds the microphone: a meeting's recording or a dictation, never both, and one dictation at a time. Both starts
//! claim it here, in one step under one lock; a refusal names the holder, so the app can offer to stop it. Reading the
//! recorder's state never comes here, so it never claims or refuses.

use std::sync::{Arc, LazyLock};

use parking_lot::Mutex;

use crate::{Error, Result};

/// What holds the microphone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MicHolder {
    Meeting,
    Dictation,
}

/// The microphone's one owner.
#[derive(Default)]
pub(crate) struct Mic {
    owner: Mutex<Owner>,
}

#[derive(Default)]
struct Owner {
    holder: Option<MicHolder>,
    /// Claims granted so far: only the latest claim lets go (a new recording takes over from a running one).
    claims: u64,
}

/// The app's one microphone.
static SHARED_MIC: LazyLock<Arc<Mic>> = LazyLock::new(Arc::default);

pub(crate) fn shared_mic() -> Arc<Mic> {
    Arc::clone(&SHARED_MIC)
}

impl Mic {
    /// The microphone for `wanted`, when nothing else has it. A new recording still replaces a running one, as Record
    /// always has.
    pub(crate) fn claim(self: &Arc<Self>, wanted: MicHolder) -> Result<MicHold> {
        let mut owner = self.owner.lock();
        match owner.holder {
            Some(MicHolder::Meeting) if wanted == MicHolder::Meeting => {}
            Some(holder) => return Err(Error::MicBusy(holder)),
            None => {}
        }
        owner.claims += 1;
        owner.holder = Some(wanted);
        Ok(MicHold {
            mic: Arc::clone(self),
            claim: owner.claims,
        })
    }
}

/// A hold on the microphone, from a start until its audio stops; dropping it lets go.
pub(crate) struct MicHold {
    mic: Arc<Mic>,
    claim: u64,
}

impl Drop for MicHold {
    fn drop(&mut self) {
        let mut owner = self.mic.owner.lock();
        if owner.claims == self.claim {
            owner.holder = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Barrier;

    use super::*;
    use crate::recording::{CaptureSource, RecordingOptions, start_recording};
    use crate::search::testing::open_test_store;

    /// Rounds of two claims at once.
    const ROUNDS: usize = 1_000;

    // T1 (B1): a recording and a dictation claiming at once never both get the microphone; a status read never makes
    // a start fail; and the refusal names who has it (the app's Switch prompt words it).
    #[tokio::test]
    async fn one_claim_wins_and_a_status_read_never_refuses() {
        let mic = Arc::new(Mic::default());
        let barrier = Barrier::new(2);
        let won: Vec<Vec<bool>> = std::thread::scope(|scope| {
            let claimers = [MicHolder::Meeting, MicHolder::Dictation].map(|wanted| {
                let (mic, barrier) = (&mic, &barrier);
                scope.spawn(move || {
                    (0..ROUNDS)
                        .map(|_| {
                            barrier.wait();
                            let claim = mic.claim(wanted);
                            barrier.wait();
                            let won = claim.is_ok();
                            drop(claim);
                            won
                        })
                        .collect()
                })
            });
            claimers.map(|claimer| claimer.join().unwrap()).into()
        });
        for round in 0..ROUNDS {
            assert!(
                won[0][round] ^ won[1][round],
                "round {round}: {} {}",
                won[0][round],
                won[1][round]
            );
        }

        // Reading the recorder's state holds its lock; a dictation still starts.
        let reading = super::super::lock_recorder();
        let dictating = shared_mic().claim(MicHolder::Dictation).unwrap();
        drop(reading);
        let options = RecordingOptions {
            source: CaptureSource::Microphone,
            title: "Standup".into(),
            calendar_event_id: None,
            calendar_meta: None,
            live_streaming: false,
        };
        let refused = start_recording(&open_test_store(), options, None).await.unwrap_err();
        assert!(matches!(refused, Error::MicBusy(MicHolder::Dictation)), "{refused:?}");
        drop(dictating);

        let recording = shared_mic().claim(MicHolder::Meeting).unwrap();
        assert!(matches!(
            shared_mic().claim(MicHolder::Dictation),
            Err(Error::MicBusy(MicHolder::Meeting))
        ));
        drop(recording);
        assert!(shared_mic().claim(MicHolder::Dictation).is_ok());
    }
}
