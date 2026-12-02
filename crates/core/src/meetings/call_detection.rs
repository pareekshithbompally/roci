//! Call detection: Core Audio tells us when an app takes or releases the microphone; a stable call app is offered as
//! `Event::CallDetected` (the Mac app shows the Record / Not now notification) and withdrawn as
//! `Event::CallOfferWithdrawn`. Recording state comes from `RecordingStarted` / `RecordingStopped`; the Notifications
//! switch for detected calls and answered calendar reminders come in through [`set_call_detection_muted`] and
//! [`snooze_calendar_call`].

pub mod detector;
#[cfg(target_os = "macos")]
mod listener;
pub mod microphone;

use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::Instant;

use crate::events::{Event, Events};
use detector::{MeetingCandidate, MeetingDetector, find_best_candidate, find_candidate};
#[cfg(target_os = "macos")]
use listener::{Change, Subscriptions};
use microphone::ActiveMicrophoneApplication;

/// The offer's Record button.
pub const ACTION_RECORD: &str = "record";
/// The offer's Not now button.
pub const ACTION_NOT_NOW: &str = "not_now";

/// Everything that can change what detection decides; the worker sleeps until one arrives or a deadline passes.
#[derive(Debug)]
enum WorkerEvent {
    #[cfg(target_os = "macos")]
    CoreAudio(Change),
    Recording(bool),
    MutedChanged(bool),
    CalendarSnooze(Vec<String>, i64),
}

#[derive(Debug, PartialEq)]
enum Effect {
    Offer(MeetingCandidate),
    /// Remove this offer.
    Withdraw(MeetingCandidate),
}

/// What a button on the offer does.
#[derive(Debug, PartialEq, Eq)]
pub enum CallAnswer {
    /// Record the calendar meeting in progress for this call, else a plain recording.
    Record,
    AlreadyRecording,
}

/// The detector and the offer on screen; pure, as the thread passes in what it read from the OS and clock.
#[derive(Default)]
struct Watch {
    detector: MeetingDetector,
    offer: Option<MeetingCandidate>,
    was_recording: bool,
}

impl Watch {
    /// One decision on what is on the microphone now, after a change or at a deadline.
    fn step(
        &mut self,
        apps: &[ActiveMicrophoneApplication],
        recording: bool,
        muted: bool,
        now: Instant,
        now_ms: i64,
    ) -> Vec<Effect> {
        if muted {
            let offer = std::mem::take(self).offer;
            return offer.map(Effect::Withdraw).into_iter().collect();
        }
        if recording {
            self.while_recording(apps, now);
            return Vec::new();
        }
        if std::mem::take(&mut self.was_recording) {
            self.detector.recording_stopped();
        }
        let found = self.detector.detect_at(find_best_candidate(apps), now, now_ms);
        let mut effects = self.withdraw_if_unsnoozed();
        if let Some(candidate) = found {
            self.offer = Some(candidate.clone());
            effects.push(Effect::Offer(candidate));
        }
        effects
    }

    /// When to step again with nothing changing; none while recording, as nothing is offered then.
    fn next_deadline(&self, recording: bool) -> Option<Instant> {
        (!recording).then(|| self.detector.next_deadline()).flatten()
    }

    /// The offered call's app on the microphone keeps its snooze alive; leaving starts the absence.
    fn while_recording(&mut self, apps: &[ActiveMicrophoneApplication], now: Instant) {
        self.was_recording = true;
        let Some(offered) = self.offer.as_ref().and_then(|offer| offer.application.as_deref()) else {
            return;
        };
        let on = apps.iter().any(|app| app.canonical_bundle_id() == Some(offered));
        self.detector.offered_on_microphone(on, now);
    }

    fn withdraw_if_unsnoozed(&mut self) -> Vec<Effect> {
        let detector = &self.detector;
        self.offer
            .take_if(|offer| !detector.is_application_snoozed(offer.application.as_deref().unwrap_or_default()))
            .map(Effect::Withdraw)
            .into_iter()
            .collect()
    }
}

/// What a button (`ACTION_RECORD`, `ACTION_NOT_NOW`) on the offer does, given whether a recording runs.
pub fn decide_call_answer(action: &str, recording: bool) -> Option<CallAnswer> {
    match action {
        ACTION_RECORD if recording => Some(CallAnswer::AlreadyRecording),
        ACTION_RECORD => Some(CallAnswer::Record),
        _ => None,
    }
}

/// The offer's headline for a `CallDetected` (its `bundle_id` and `app_name`), as the old notification titled it:
/// "Zoom call detected", "Call in Safari"…; `None` for an app detection never offers.
pub fn get_offer_title(bundle_id: &str, app_name: &str) -> Option<String> {
    let application = ActiveMicrophoneApplication {
        pid: 0,
        bundle_id: bundle_id.into(),
        name: app_name.into(),
    };
    find_candidate(&application).map(|candidate| candidate.offer_title())
}

static EVENTS: OnceLock<Sender<WorkerEvent>> = OnceLock::new();

/// Hands an event to the worker; called from Core Audio, the event bridge and the api.
fn send_worker_event(event: WorkerEvent) {
    let Some(events) = EVENTS.get() else { return };
    if let Err(error) = events.send(event) {
        tracing::warn!(dropped = ?error.0, "call detection worker gone");
    }
}

// ── Lifecycle ──

/// Starts the worker and subscribes it to Core Audio and to the recording events. Detection idles until
/// [`set_call_detection_muted`] says whether the Notifications switch for detected calls is on. A second call does
/// nothing.
#[cfg(target_os = "macos")]
pub fn start_call_detection(store: &crate::store::Store) -> crate::Result<()> {
    let (sender, receiver) = std::sync::mpsc::channel();
    if EVENTS.set(sender).is_err() {
        return Ok(());
    }
    // Listening first: a process that starts before the worker's first sync still arrives as an event.
    if let Err(error) = listener::start_listeners(|change| send_worker_event(WorkerEvent::CoreAudio(change))) {
        tracing::error!(%error, "Core Audio listeners not started");
    }
    follow_recording(store.events());
    let events = store.events().clone();
    std::thread::Builder::new()
        .name("call-detection".into())
        .spawn(move || Worker::new(events).run(&receiver))
        .map_err(|error| crate::Error::Internal(format!("call detection thread failed to start: {error}")))?;
    Ok(())
}

/// Call detection reads which apps hold the microphone through Core Audio, which only the Mac has.
#[cfg(not(target_os = "macos"))]
pub fn start_call_detection(_store: &crate::store::Store) -> crate::Result<()> {
    Err(crate::Error::Unavailable("call detection needs macOS".into()))
}

/// Passes `RecordingStarted` / `RecordingStopped` to the worker, as the menu bar's state reached it before.
#[cfg(target_os = "macos")]
fn follow_recording(events: &Events) {
    use tokio::sync::broadcast::error::RecvError;

    let mut receiver = events.subscribe_events();
    let spawned = std::thread::Builder::new()
        .name("call-detection-recording".into())
        .spawn(move || {
            loop {
                match receiver.blocking_recv() {
                    Ok(Event::RecordingStarted { .. }) => send_worker_event(WorkerEvent::Recording(true)),
                    Ok(Event::RecordingStopped { .. }) => send_worker_event(WorkerEvent::Recording(false)),
                    Ok(_) => {}
                    // Missed events may include a start or stop: read the recorder instead.
                    Err(RecvError::Lagged(_)) => {
                        send_worker_event(WorkerEvent::Recording(crate::recording::is_recording()));
                    }
                    Err(RecvError::Closed) => return,
                }
            }
        });
    if let Err(error) = spawned {
        tracing::error!(%error, "call detection could not follow recordings");
    }
}

/// A calendar reminder was answered: its call (one of `keys`, the service's bundle ids and hosts) is not offered again
/// before `until_ms`; with no keys, only the next call is covered.
pub fn snooze_calendar_call(keys: Vec<String>, until_ms: i64) {
    send_worker_event(WorkerEvent::CalendarSnooze(keys, until_ms));
}

/// The Notifications switch for detected calls: muted, the detector withdraws its offer and idles.
pub fn set_call_detection_muted(muted: bool) {
    send_worker_event(WorkerEvent::MutedChanged(muted));
}

/// Owns detection on one thread: applies each event, then decides; sleeps until the next event or deadline.
struct Worker {
    events: Events,
    watch: Watch,
    #[cfg(target_os = "macos")]
    subscriptions: Subscriptions,
    /// The last microphone read; a failed read keeps it.
    apps: Vec<ActiveMicrophoneApplication>,
    recording: bool,
    /// `None` until the Notifications switch is known (detection idles until then).
    muted: Option<bool>,
    /// The microphone changed since the last read.
    stale: bool,
}

impl Worker {
    fn new(events: Events) -> Self {
        Self {
            events,
            watch: Watch::default(),
            #[cfg(target_os = "macos")]
            subscriptions: Subscriptions::default(),
            apps: Vec::new(),
            recording: crate::recording::is_recording(),
            muted: None,
            stale: true,
        }
    }

    fn run(mut self, events: &Receiver<WorkerEvent>) {
        #[cfg(target_os = "macos")]
        self.subscriptions.sync();
        // A call already on the microphone at launch is seen without waiting for a change.
        self.decide();
        loop {
            let event = match self.find_deadline() {
                Some(at) => match events.recv_timeout(at.saturating_duration_since(Instant::now())) {
                    Ok(event) => Some(event),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                },
                None => match events.recv() {
                    Ok(event) => Some(event),
                    Err(_) => return,
                },
            };
            if let Some(event) = event {
                self.apply_event(event);
            }
            self.decide();
        }
    }

    fn apply_event(&mut self, event: WorkerEvent) {
        match event {
            #[cfg(target_os = "macos")]
            WorkerEvent::CoreAudio(change) => {
                // Microphone use may differ after any Core Audio change.
                self.stale = true;
                match change {
                    Change::Processes => self.subscriptions.sync(),
                    Change::ServiceRestarted => self.subscriptions.reset(),
                    Change::Microphone => {}
                }
            }
            WorkerEvent::MutedChanged(muted) => {
                // Microphone use may differ after an unmute.
                self.stale = true;
                self.muted = Some(muted);
            }
            WorkerEvent::Recording(active) => self.recording = active,
            WorkerEvent::CalendarSnooze(keys, until_ms) => {
                self.watch.detector.snooze_calendar_call(keys, until_ms);
            }
        }
    }

    fn find_deadline(&self) -> Option<Instant> {
        match self.muted {
            Some(false) => self.watch.next_deadline(self.recording),
            _ => None,
        }
    }

    fn decide(&mut self) {
        let Some(muted) = self.muted else { return };
        if !muted && std::mem::take(&mut self.stale) {
            self.read_microphone();
        }
        let effects = self
            .watch
            .step(&self.apps, self.recording, muted, Instant::now(), crate::now_ms());
        for effect in effects {
            self.apply_effect(effect);
        }
    }

    #[cfg(target_os = "macos")]
    fn read_microphone(&mut self) {
        match microphone::list_microphone_applications() {
            Ok(apps) => self.apps = apps,
            Err(error) => tracing::warn!(%error, "could not inspect microphone activity"),
        }
    }

    #[cfg(not(target_os = "macos"))]
    fn read_microphone(&mut self) {}

    fn apply_effect(&self, effect: Effect) {
        match effect {
            Effect::Offer(candidate) => {
                tracing::info!(service = candidate.source.label(), "offering to record");
                self.events.send_event(Event::CallDetected {
                    app_name: candidate
                        .application_name
                        .unwrap_or_else(|| candidate.source.label().into()),
                    bundle_id: candidate.application.unwrap_or_default(),
                });
            }
            Effect::Withdraw(candidate) => self.events.send_event(Event::CallOfferWithdrawn {
                bundle_id: candidate.application.unwrap_or_default(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    struct Clock {
        base: Instant,
        elapsed_ms: u64,
    }

    impl Clock {
        fn new() -> Self {
            Self {
                base: Instant::now(),
                elapsed_ms: 0,
            }
        }

        fn now(&self) -> Instant {
            self.base + Duration::from_millis(self.elapsed_ms)
        }
    }

    fn zoom() -> ActiveMicrophoneApplication {
        ActiveMicrophoneApplication {
            pid: 1,
            bundle_id: "us.zoom.xos".into(),
            name: "zoom.us".into(),
        }
    }

    /// `apps` hold the microphone for `ms`: one step for the change, then one per deadline, as the worker does.
    fn run(
        watch: &mut Watch,
        clock: &mut Clock,
        apps: &[ActiveMicrophoneApplication],
        recording: bool,
        muted: bool,
        ms: u64,
    ) -> Vec<Effect> {
        let end = clock.elapsed_ms + ms;
        let mut effects = watch.step(apps, recording, muted, clock.now(), 0);
        while let Some(at) = watch.next_deadline(recording).filter(|_| !muted) {
            let at_ms = at.saturating_duration_since(clock.base).as_millis() as u64;
            if at_ms >= end {
                break;
            }
            clock.elapsed_ms = at_ms.max(clock.elapsed_ms);
            effects.extend(watch.step(apps, recording, muted, clock.now(), 0));
        }
        clock.elapsed_ms = end;
        effects
    }

    /// Zoom on the microphone until it is offered.
    fn offered(watch: &mut Watch, clock: &mut Clock) -> MeetingCandidate {
        let effects = run(watch, clock, &[zoom()], false, false, 2_500);
        let [Effect::Offer(candidate)] = effects.as_slice() else {
            panic!("expected one offer, got {effects:?}");
        };
        assert_eq!(watch.offer.as_ref(), Some(candidate));
        candidate.clone()
    }

    #[test]
    fn muted_resets_and_idles() {
        let (mut watch, mut clock) = (Watch::default(), Clock::new());
        let offer = offered(&mut watch, &mut clock);
        assert_eq!(
            run(&mut watch, &mut clock, &[zoom()], false, true, 5_000),
            [Effect::Withdraw(offer)]
        );
        assert!(watch.offer.is_none());
        // Back on: the same call is a fresh one, offered again.
        offered(&mut watch, &mut clock);
    }

    #[test]
    fn no_offer_and_no_deadline_while_recording() {
        let (mut watch, mut clock) = (Watch::default(), Clock::new());
        assert!(run(&mut watch, &mut clock, &[zoom()], true, false, 10_000).is_empty());
        assert_eq!(watch.next_deadline(true), None);
    }

    #[test]
    fn recording_end_marks_stopped() {
        let (mut watch, mut clock) = (Watch::default(), Clock::new());
        let offer = offered(&mut watch, &mut clock);
        assert!(run(&mut watch, &mut clock, &[zoom()], true, false, 120_000).is_empty());
        // Stopped: three seconds off the microphone end the call, not a minute.
        assert_eq!(
            run(&mut watch, &mut clock, &[], false, false, 3_500),
            [Effect::Withdraw(offer)]
        );
        offered(&mut watch, &mut clock);
    }

    #[test]
    fn withdraws_offer_when_snooze_ends() {
        let (mut watch, mut clock) = (Watch::default(), Clock::new());
        let offer = offered(&mut watch, &mut clock);
        assert!(run(&mut watch, &mut clock, &[], false, false, 59_000).is_empty());
        assert_eq!(
            run(&mut watch, &mut clock, &[], false, false, 2_000),
            [Effect::Withdraw(offer)]
        );
        assert!(watch.offer.is_none());
    }

    #[test]
    fn record_ignored_while_recording() {
        assert_eq!(decide_call_answer("record", true), Some(CallAnswer::AlreadyRecording));
        assert_eq!(decide_call_answer("record", false), Some(CallAnswer::Record));
        assert_eq!(decide_call_answer("not_now", false), None);
        assert_eq!(decide_call_answer("open", false), None);
    }
}
