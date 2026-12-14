//! The one recording check: nothing heard for the chosen minutes asks "Still recording?"; no answer saves it for later.

use std::collections::HashMap;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use roci_core::events::Event;
use roci_core::integrations::notifications::{Action, Category, Notice, NotificationStatus};
use roci_core::meetings::records::{StopReason, get_meeting};
use roci_core::meetings::{MeetingId, save_stop_reason};
use roci_core::recording::{CaptureState, MeetingSource};
use roci_core::settings::general::{SILENCE_ANSWER_MINUTES, read_general};
use roci_core::settings::{SettingKey, read_settings};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::mpsc;

use crate::events::ApiEvent;
use crate::{Backend, Inner};

/// How long the question waits for an answer before the recording stops and is saved for later.
const ANSWER_WITHIN: Duration = Duration::from_secs(SILENCE_ANSWER_MINUTES as u64 * SECONDS_PER_MINUTE);
const SECONDS_PER_MINUTE: u64 = 60;
const NOTICE_ID: &str = "recording-check";
const CATEGORY: &str = "recording-check";
const ACTION_KEEP: &str = "keep";
const ACTION_STOP: &str = "stop";

/// What the check does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Ask by notification, or on the meeting's page (`in_app`) when notifications aren't allowed.
    Ask { minutes: u8, in_app: bool },
    /// Take the question back.
    Withdraw { in_app: bool },
    /// Stop as the recorder's Stop does.
    Stop,
    /// No answer: stop, save it for later and keep why.
    StopForLater { minutes: u8 },
}

/// The question out: when, after how many minutes, and where.
#[derive(Debug, Clone, Copy)]
struct Asked {
    at: Instant,
    minutes: u8,
    in_app: bool,
}

/// One recording's silence check, fed level frames, pauses, the setting and answers; it only decides.
#[derive(Debug)]
struct SilenceCheck {
    /// The setting: minutes of silence before it asks; None is Off.
    minutes: Option<u8>,
    silent_since: Option<Instant>,
    asked: Option<Asked>,
    /// This silent stretch was asked about already; the next one may ask again.
    spent: bool,
}

impl SilenceCheck {
    /// A check of `minutes` (None: Off) that has heard nothing yet.
    fn new(minutes: Option<u8>) -> Self {
        Self {
            minutes,
            silent_since: None,
            asked: None,
            spent: false,
        }
    }

    /// A level frame at `now`; `authorized` (read only when asking) says whether a notification can be seen.
    fn hear(&mut self, speaking: bool, now: Instant, authorized: impl FnOnce() -> bool) -> Option<Step> {
        if speaking {
            self.silent_since = None;
            self.spent = false;
            return self.withdraw();
        }
        let since = *self.silent_since.get_or_insert(now);
        let minutes = self.minutes?;
        if self.spent || now.duration_since(since) < to_duration(minutes) {
            return None;
        }
        let in_app = !authorized();
        self.spent = true;
        self.asked = Some(Asked {
            at: now,
            minutes,
            in_app,
        });
        Some(Step::Ask { minutes, in_app })
    }

    /// Paused: the silent stretch ends and the question is withdrawn.
    fn pause(&mut self) -> Option<Step> {
        self.silent_since = None;
        self.spent = false;
        self.withdraw()
    }

    /// The setting changed; Off withdraws the question.
    fn set_minutes(&mut self, minutes: Option<u8>) -> Option<Step> {
        self.minutes = minutes;
        minutes.is_none().then(|| self.withdraw()).flatten()
    }

    /// The notification's answer: Stop stops; Keep, a click or a dismissal keeps recording until the next stretch.
    fn answer(&mut self, action: &str) -> Option<Step> {
        self.asked.filter(|asked| !asked.in_app)?;
        self.asked = None;
        Some(if action == ACTION_STOP {
            Step::Stop
        } else {
            Step::Withdraw { in_app: false }
        })
    }

    /// When an unanswered notification stops the recording; a question on the page never does.
    fn deadline(&self) -> Option<Instant> {
        self.asked
            .filter(|asked| !asked.in_app)
            .map(|asked| asked.at + ANSWER_WITHIN)
    }

    /// Past the deadline with no answer: stop and save for later.
    fn expire(&mut self, now: Instant) -> Option<Step> {
        if self.deadline().is_none_or(|deadline| now < deadline) {
            return None;
        }
        self.asked
            .take()
            .map(|asked| Step::StopForLater { minutes: asked.minutes })
    }

    /// Takes the question back, if one is out.
    fn withdraw(&mut self) -> Option<Step> {
        self.asked.take().map(|asked| Step::Withdraw { in_app: asked.in_app })
    }
}

/// `minutes` as a duration.
fn to_duration(minutes: u8) -> Duration {
    Duration::from_secs(u64::from(minutes) * SECONDS_PER_MINUTE)
}

/// The recording being checked.
struct Running {
    meeting_id: MeetingId,
    check: SilenceCheck,
    paused: bool,
}

/// What the check's loop takes in.
enum Input {
    Event(Event),
    Answer(String),
    Deadline,
}

/// What a recording's page shows besides its words: the sources that dropped, and the in-app question's minutes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordingNotices {
    pub dropped: Vec<MeetingSource>,
    pub asking: Option<u8>,
}

/// The recording's notices now, and where in-app answers go; kept by the check, read by the page at any time.
#[derive(Default)]
pub(crate) struct NoticeState {
    now: Mutex<Option<(MeetingId, RecordingNotices)>>,
    answers: Mutex<Option<mpsc::UnboundedSender<String>>>,
}

impl NoticeState {
    /// Changes the notices of the recording `meeting_id`, when it is the one recording.
    fn change(&self, meeting_id: &MeetingId, change: impl FnOnce(&mut RecordingNotices)) {
        if let Some((id, notices)) = self.now.lock().as_mut()
            && id == meeting_id
        {
            change(notices);
        }
    }
}

impl Backend {
    /// The notices of meeting `meeting_id` while it records; none for any other.
    pub fn get_recording_notices(&self, meeting_id: &str) -> RecordingNotices {
        match self.inner.recording_notices.now.lock().as_ref() {
            Some((id, notices)) if id.0 == meeting_id => notices.clone(),
            _ => RecordingNotices::default(),
        }
    }

    /// Keep or Stop on the page's question: the same answer as the notification's buttons.
    pub fn answer_recording_check(&self, keep: bool) {
        if let Some(answers) = self.inner.recording_notices.answers.lock().as_ref() {
            let _ = answers.send(if keep { ACTION_KEEP } else { ACTION_STOP }.into());
        }
    }
}

/// Starts the check: one per recording, from its start to its stop; Rust stops the recording itself.
pub(crate) fn follow_recording_check(backend: &Backend) {
    let notifications = &backend.inner.notifications;
    notifications.add_categories(&[Category {
        id: CATEGORY.into(),
        actions: vec![
            Action {
                id: ACTION_KEEP.into(),
                title: "Keep".into(),
            },
            Action {
                id: ACTION_STOP.into(),
                title: "Stop".into(),
            },
        ],
    }]);
    let (answers, mut received) = mpsc::unbounded_channel();
    *backend.inner.recording_notices.answers.lock() = Some(answers.clone());
    notifications.on_response_received(move |response| {
        if response.id == NOTICE_ID {
            let _ = answers.send(response.action.clone());
        }
    });
    let mut events = backend.store().events().subscribe_events();
    let weak: Weak<Inner> = Arc::downgrade(&backend.inner);
    tokio::spawn(async move {
        let mut running: Option<Running> = None;
        loop {
            let deadline = running.as_ref().and_then(|running| running.check.deadline());
            let input = tokio::select! {
                event = events.recv() => match event {
                    Ok(event) => Input::Event(event),
                    Err(RecvError::Lagged(_)) => continue,
                    Err(RecvError::Closed) => return,
                },
                Some(action) = received.recv() => Input::Answer(action),
                () = sleep_until(deadline) => Input::Deadline,
            };
            let Some(backend) = Backend::upgrade(&weak) else {
                return;
            };
            backend.take_check_input(&mut running, input).await;
        }
    });
}

/// Waits until `deadline`; forever without one.
pub(crate) async fn sleep_until(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => tokio::time::sleep_until(deadline.into()).await,
        None => std::future::pending().await,
    }
}

impl Backend {
    /// One input to the check of the recording running now.
    async fn take_check_input(&self, running: &mut Option<Running>, input: Input) {
        let now = Instant::now();
        let step = match input {
            Input::Event(Event::RecordingStarted { meeting_id }) => {
                *self.inner.recording_notices.now.lock() =
                    Some((MeetingId(meeting_id.clone()), RecordingNotices::default()));
                let minutes = self.read_silence_check().await;
                let previous = running.replace(Running {
                    meeting_id: MeetingId(meeting_id),
                    check: SilenceCheck::new(minutes),
                    paused: false,
                });
                if let Some(mut previous) = previous {
                    let step = previous.check.withdraw();
                    self.run_check_step(&previous.meeting_id, step).await;
                }
                return;
            }
            Input::Event(Event::RecordingStopped { meeting_id }) => {
                let Some(mut stopped) = running.take_if(|running| running.meeting_id.0 == meeting_id) else {
                    return;
                };
                self.inner
                    .recording_notices
                    .now
                    .lock()
                    .take_if(|(id, _)| id.0 == meeting_id);
                let step = stopped.check.withdraw();
                self.run_check_step(&stopped.meeting_id, step).await;
                return;
            }
            input => {
                let Some(current) = running.as_mut() else {
                    return;
                };
                match input {
                    Input::Event(Event::RecordingSourceChanged {
                        meeting_id,
                        source,
                        state,
                    }) => {
                        // A source's state, kept for a page opened later; the check itself doesn't change.
                        self.inner.recording_notices.change(&MeetingId(meeting_id), |notices| {
                            notices.dropped.retain(|dropped| *dropped != source);
                            if state == CaptureState::Dropped {
                                notices.dropped.push(source);
                            }
                        });
                        None
                    }
                    Input::Event(Event::RecordingPauseChanged { paused, .. }) => {
                        current.paused = paused;
                        if paused { current.check.pause() } else { None }
                    }
                    Input::Event(Event::LevelFrameMeasured { speaking, .. }) if !current.paused => {
                        let notifications = &self.inner.notifications;
                        current.check.hear(speaking, now, || {
                            notifications.get_status() == NotificationStatus::Authorized
                        })
                    }
                    Input::Event(Event::SettingChanged {
                        key: SettingKey::SilenceCheckMinutes,
                    }) => {
                        let minutes = self.read_silence_check().await;
                        current.check.set_minutes(minutes)
                    }
                    Input::Answer(action) => current.check.answer(&action),
                    Input::Deadline => current.check.expire(now),
                    Input::Event(_) => None,
                }
            }
        };
        if let Some(current) = running.as_ref() {
            let meeting_id = current.meeting_id.clone();
            self.run_check_step(&meeting_id, step).await;
        }
    }

    /// Does what the check decided for `meeting_id`.
    async fn run_check_step(&self, meeting_id: &MeetingId, step: Option<Step>) {
        let Some(step) = step else {
            return;
        };
        let notifications = &self.inner.notifications;
        let ask_in_app = |asking| {
            self.inner
                .recording_notices
                .change(meeting_id, |notices| notices.asking = asking);
            self.inner.own_events.send_event(ApiEvent::RecordingCheck {
                meeting_id: meeting_id.0.clone(),
                asking,
            });
        };
        let stopped = match step {
            Step::Ask { minutes, in_app: true } => {
                ask_in_app(Some(minutes));
                return;
            }
            Step::Ask { minutes, in_app: false } => {
                notifications.post_notice(&ask(minutes, &self.read_meeting_title(meeting_id).await));
                return;
            }
            Step::Withdraw { in_app: true } => {
                ask_in_app(None);
                return;
            }
            Step::Withdraw { in_app: false } => {
                notifications.remove_notices(&[NOTICE_ID.into()]);
                return;
            }
            Step::Stop => {
                notifications.remove_notices(&[NOTICE_ID.into()]);
                self.stop_recording(false).await
            }
            Step::StopForLater { minutes } => {
                notifications.remove_notices(&[NOTICE_ID.into()]);
                let reason = StopReason::Silence { minutes };
                if let Err(error) = save_stop_reason(self.store(), meeting_id.clone(), reason).await {
                    tracing::error!(%meeting_id, "the recording check's stop reason wasn't saved: {error}");
                }
                self.stop_recording(true).await
            }
        };
        if let Err(error) = stopped {
            tracing::error!(%meeting_id, "the recording check couldn't stop the recording: {error}");
        }
    }

    /// The recording check's minutes from Settings › General; None is Off (and when they can't be read).
    async fn read_silence_check(&self) -> Option<u8> {
        match read_settings(self.store()).await {
            Ok(settings) => read_general(&settings).silence_check_minutes,
            Err(error) => {
                tracing::error!("the recording check's setting wasn't read: {error}");
                None
            }
        }
    }

    /// The meeting's title for the question; empty when it can't be read.
    async fn read_meeting_title(&self, meeting_id: &MeetingId) -> String {
        let id = meeting_id.clone();
        self.store()
            .read_blocking(move |conn| get_meeting(conn, &id))
            .await
            .map(|meeting| meeting.title)
            .unwrap_or_default()
    }
}

/// The question, shown even with the app in front and never muted (it guards the recording).
fn ask(minutes: u8, title: &str) -> Notice {
    let heard = if minutes == 1 {
        "Nothing heard for 1 minute".to_string()
    } else {
        format!("Nothing heard for {minutes} minutes")
    };
    let body = if title.is_empty() {
        format!("{heard}.")
    } else {
        format!("{heard} in “{title}”.")
    };
    Notice {
        id: NOTICE_ID.into(),
        title: "Still recording?".into(),
        body,
        category: Some(CATEGORY.into()),
        user_info: HashMap::new(),
        kind: None,
        quiet_in_front: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUIET: bool = false;
    const MINUTES: u8 = 5;

    /// A check that has heard silence from `start` until the chosen minutes have passed.
    fn silent_for_the_minutes(check: &mut SilenceCheck, start: Instant, authorized: bool) -> Option<Step> {
        assert_eq!(check.hear(QUIET, start, || authorized), None);
        check.hear(QUIET, start + to_duration(MINUTES), || authorized)
    }

    #[test]
    fn silence_for_the_chosen_minutes_asks_once() {
        let start = Instant::now();
        let mut check = SilenceCheck::new(Some(MINUTES));
        assert_eq!(check.hear(QUIET, start, || true), None);
        assert_eq!(check.hear(QUIET, start + to_duration(MINUTES - 1), || true), None);
        assert_eq!(
            check.hear(QUIET, start + to_duration(MINUTES), || true),
            Some(Step::Ask {
                minutes: MINUTES,
                in_app: false
            })
        );
        let later = start + to_duration(MINUTES) * 2;
        assert_eq!(check.hear(QUIET, later, || true), None, "once per silent stretch");
    }

    #[test]
    fn sound_returning_withdraws_the_question() {
        let start = Instant::now();
        let mut check = SilenceCheck::new(Some(MINUTES));
        silent_for_the_minutes(&mut check, start, true);
        let now = start + to_duration(MINUTES) + Duration::from_secs(1);
        assert_eq!(check.hear(true, now, || true), Some(Step::Withdraw { in_app: false }));
        assert_eq!(check.deadline(), None, "nothing is stopped");
    }

    #[test]
    fn no_answer_stops_and_saves_for_later() {
        let start = Instant::now();
        let mut check = SilenceCheck::new(Some(MINUTES));
        silent_for_the_minutes(&mut check, start, true);
        let asked_at = start + to_duration(MINUTES);
        assert_eq!(check.expire(asked_at + ANSWER_WITHIN - Duration::from_secs(1)), None);
        assert_eq!(
            check.expire(asked_at + ANSWER_WITHIN),
            Some(Step::StopForLater { minutes: MINUTES })
        );
    }

    #[test]
    fn with_notifications_off_it_asks_on_the_page_and_never_stops() {
        let start = Instant::now();
        let mut check = SilenceCheck::new(Some(MINUTES));
        assert_eq!(
            silent_for_the_minutes(&mut check, start, false),
            Some(Step::Ask {
                minutes: MINUTES,
                in_app: true
            })
        );
        assert_eq!(check.deadline(), None);
        assert_eq!(check.expire(start + to_duration(MINUTES) + ANSWER_WITHIN * 10), None);
    }

    #[test]
    fn off_never_asks() {
        let start = Instant::now();
        let mut check = SilenceCheck::new(None);
        assert_eq!(silent_for_the_minutes(&mut check, start, true), None);
        assert_eq!(check.hear(QUIET, start + to_duration(u8::MAX), || true), None);
    }
}
