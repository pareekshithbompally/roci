//! A spoken conversation's rules: what state it is in and what each message does to it, as a plain function; and what it holds.

use std::time::Duration;

use serde::Serialize;

use crate::Result;
use crate::models::reservation::{Reservation, reserve_models};
use crate::recording::{MicHold, MicHolder, shared_mic};
#[cfg(target_os = "ios")]
use crate::transcription::dictation_session::AudioSessionHold;

/// Quiet that ends a turn whose words read as a finished sentence, and one whose words don't.
const FINISHED_QUIET: Duration = Duration::from_millis(600);
const UNFINISHED_QUIET: Duration = Duration::from_millis(1_200);
/// After a sound that paused Roci ends, how long words may still come before Roci goes on.
const FALSE_ALARM: Duration = Duration::from_millis(700);
/// How long the echo canceller needs to settle: in the first reply's start, only words pause Roci.
const SETTLING: Duration = Duration::from_secs(3);
/// With nobody speaking for this long, the conversation ends.
const IDLE: Duration = Duration::from_secs(120);

/// Said while listening, these don't ask for the turn, unless Roci has just asked something.
const LISTENING_SOUNDS: &[&str] = &[
    "ah", "aha", "got", "it", "hm", "hmm", "mhm", "mm", "hmmm", "mmhmm", "oh", "ok", "okay", "right", "sure", "uh",
    "huh", "uhhuh", "yeah", "yep", "yes",
];

/// What a conversation holds while it is open: the microphone, and this device's models.
pub struct ConversationHold {
    _mic: MicHold,
    _models: Reservation,
    #[cfg(target_os = "ios")]
    _audio: AudioSessionHold,
}

/// Takes the microphone and the models for a conversation; refused while anything has either.
pub fn hold_for_conversation() -> Result<ConversationHold> {
    Ok(ConversationHold {
        _mic: shared_mic().claim(MicHolder::Conversation)?,
        _models: reserve_models()?,
        #[cfg(target_os = "ios")]
        _audio: AudioSessionHold::take()?,
    })
}

/// What the app shows a conversation doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationState {
    Starting,
    Listening,
    Thinking,
    Speaking,
    /// A tool waits for an answer on screen; a voice never approves anything.
    NeedsApproval,
    Ended,
}

/// A deadline the rules asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deadline {
    TurnEnd,
    FalseAlarm,
    Settled,
    Idle,
}

/// What a conversation hears of; what is about a reply names its turn, and one from an older turn is dropped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    /// The microphone delivers and the models are loaded.
    Ready,
    SpeechStarted,
    /// The words of the speech under way, so far.
    WordsHeard(String),
    /// It has been quiet for `quiet`; `words` are all this stretch of speech said.
    SpeechEnded {
        words: String,
        quiet: Duration,
    },
    /// The user ended their turn by hand.
    SendNow,
    ReplySounded {
        turn: u64,
    },
    /// The reply has been heard to its end; `asks`: its last sentence is a question.
    ReplyEnded {
        turn: u64,
        asks: bool,
    },
    /// The reply failed, or had nothing to say.
    ReplyFailed {
        turn: u64,
    },
    ApprovalNeeded {
        turn: u64,
    },
    ApprovalSettled {
        turn: u64,
    },
    /// A deadline passed; `id` is the one it was started with.
    DeadlinePassed {
        deadline: Deadline,
        id: u64,
    },
    End,
}

/// What a conversation wants done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Asks the chat model `question`, as turn `turn`.
    Ask {
        turn: u64,
        question: String,
    },
    PausePlayback,
    ResumePlayback,
    /// Stops the reply, keeping what was heard of it.
    CutReply {
        turn: u64,
    },
    /// Stops the reply before it was heard and takes its question back: more of the question is coming.
    WithdrawQuestion {
        turn: u64,
    },
    /// Starts a deadline; only the newest of its kind counts.
    StartDeadline {
        deadline: Deadline,
        id: u64,
        after: Duration,
    },
}

/// Where the turn is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Starting,
    Listening,
    Thinking,
    Speaking,
    NeedsApproval,
    Ended,
}

/// One conversation. Its owner is the only one that changes it, one message at a time.
#[derive(Debug)]
pub struct Conversation {
    phase: Phase,
    turn: u64,
    /// The user's words not answered yet: earlier stretches of speech, then the one under way.
    question: String,
    stretch: String,
    /// Playback waits while a sound is checked for words.
    is_checking: bool,
    /// Sound alone may pause Roci: the first reply has played long enough for its echo to be removed.
    is_settled: bool,
    has_spoken: bool,
    /// The user is speaking now.
    is_talking: bool,
    /// Roci's last words were a question, so "okay" is an answer.
    asked: bool,
    /// Deadlines started so far: each kind's newest id.
    deadlines: [u64; 4],
}

impl Default for Conversation {
    fn default() -> Self {
        Self {
            phase: Phase::Starting,
            turn: 0,
            question: String::new(),
            stretch: String::new(),
            is_checking: false,
            is_settled: false,
            has_spoken: false,
            is_talking: false,
            asked: false,
            deadlines: [0; 4],
        }
    }
}

impl Conversation {
    /// What the app shows: while Roci is checking a sound, the user has the floor.
    pub fn state(&self) -> ConversationState {
        match self.phase {
            Phase::Starting => ConversationState::Starting,
            Phase::Ended => ConversationState::Ended,
            Phase::NeedsApproval => ConversationState::NeedsApproval,
            _ if self.is_checking => ConversationState::Listening,
            Phase::Listening => ConversationState::Listening,
            Phase::Thinking => ConversationState::Thinking,
            Phase::Speaking => ConversationState::Speaking,
        }
    }

    /// The user's words over the row: all that isn't answered yet.
    pub fn words(&self) -> String {
        join_words(&self.question, &self.stretch)
    }

    /// Takes one message, and says what to do about it.
    pub fn hear(&mut self, message: Message) -> Vec<Action> {
        if self.phase == Phase::Ended {
            return Vec::new();
        }
        match message {
            Message::Ready if self.phase == Phase::Starting => self.get_ready(),
            Message::Ready => Vec::new(),
            Message::SpeechStarted => self.start_stretch(),
            Message::WordsHeard(words) => self.take_words(words),
            Message::SpeechEnded { words, quiet } => self.end_stretch(words, quiet),
            Message::SendNow if self.phase == Phase::Listening => self.ask(),
            Message::SendNow => Vec::new(),
            Message::DeadlinePassed { deadline, id } if id == self.deadlines[deadline as usize] => {
                self.pass_deadline(deadline)
            }
            Message::DeadlinePassed { .. } => Vec::new(),
            Message::End => self.end(),
            Message::ReplySounded { turn } if turn == self.turn => self.start_speaking(),
            Message::ReplyEnded { turn, asks } if turn == self.turn => {
                self.asked = asks;
                self.listen()
            }
            Message::ReplyFailed { turn } if turn == self.turn => self.listen(),
            Message::ApprovalNeeded { turn } if turn == self.turn => self.wait_for_approval(),
            Message::ApprovalSettled { turn } if turn == self.turn && self.phase == Phase::NeedsApproval => {
                self.phase = Phase::Thinking;
                Vec::new()
            }
            // From a turn that is over.
            _ => Vec::new(),
        }
    }

    /// Listening for real; what was said while the models loaded is a turn like any other.
    fn get_ready(&mut self) -> Vec<Action> {
        self.phase = Phase::Listening;
        if self.is_talking {
            return Vec::new();
        }
        self.wait_for_turn_end(Duration::ZERO)
    }

    /// The floor is the user's again.
    fn listen(&mut self) -> Vec<Action> {
        self.question.clear();
        self.phase = Phase::Listening;
        self.is_checking = false;
        if self.is_talking {
            return Vec::new();
        }
        vec![self.start_deadline(Deadline::Idle, IDLE)]
    }

    fn start_stretch(&mut self) -> Vec<Action> {
        self.is_talking = true;
        self.cancel_deadline(Deadline::TurnEnd);
        self.cancel_deadline(Deadline::FalseAlarm);
        self.cancel_deadline(Deadline::Idle);
        match self.phase {
            Phase::Starting | Phase::Listening => {
                self.question = self.words();
                self.stretch.clear();
                Vec::new()
            }
            Phase::Thinking => self.check(),
            Phase::Speaking if self.is_settled => self.check(),
            _ => Vec::new(),
        }
    }

    /// Roci waits, nothing lost, until the sound turns out to be words or not.
    fn check(&mut self) -> Vec<Action> {
        if self.is_checking {
            return Vec::new();
        }
        self.is_checking = true;
        vec![Action::PausePlayback]
    }

    fn take_words(&mut self, words: String) -> Vec<Action> {
        match self.phase {
            Phase::Starting | Phase::Listening => {
                self.stretch = words;
                Vec::new()
            }
            Phase::Thinking | Phase::Speaking if takes_turn(&words, self.asked) => self.give_floor(words),
            _ => Vec::new(),
        }
    }

    /// The user has taken the turn from Roci: before its first sound their question goes on, after it a new one starts.
    fn give_floor(&mut self, words: String) -> Vec<Action> {
        let turn = self.turn;
        let action = if self.phase == Phase::Thinking {
            Action::WithdrawQuestion { turn }
        } else {
            self.question.clear();
            Action::CutReply { turn }
        };
        // Whatever still comes of the old turn is dropped by its number.
        self.turn += 1;
        self.phase = Phase::Listening;
        self.is_checking = false;
        self.asked = false;
        self.stretch = words;
        vec![action]
    }

    fn end_stretch(&mut self, words: String, quiet: Duration) -> Vec<Action> {
        self.is_talking = false;
        let mut actions = self.take_words(words);
        match self.phase {
            Phase::Listening => actions.extend(self.wait_for_turn_end(quiet)),
            _ if self.is_checking => {
                actions.push(self.start_deadline(Deadline::FalseAlarm, FALSE_ALARM));
            }
            _ => {}
        }
        actions
    }

    /// After `quiet`, how much longer the user's turn waits for more; with nothing said, how long the conversation does.
    fn wait_for_turn_end(&mut self, quiet: Duration) -> Vec<Action> {
        let words = self.words();
        if words.is_empty() {
            return vec![self.start_deadline(Deadline::Idle, IDLE)];
        }
        let needed = if reads_finished(&words) {
            FINISHED_QUIET
        } else {
            UNFINISHED_QUIET
        };
        vec![self.start_deadline(Deadline::TurnEnd, needed.saturating_sub(quiet))]
    }

    fn ask(&mut self) -> Vec<Action> {
        let question = self.words();
        if question.is_empty() {
            return Vec::new();
        }
        self.cancel_deadline(Deadline::TurnEnd);
        self.cancel_deadline(Deadline::Idle);
        self.question.clone_from(&question);
        self.stretch.clear();
        self.turn += 1;
        self.phase = Phase::Thinking;
        self.asked = false;
        vec![Action::Ask {
            turn: self.turn,
            question,
        }]
    }

    fn start_speaking(&mut self) -> Vec<Action> {
        if self.phase != Phase::Thinking {
            return Vec::new();
        }
        self.phase = Phase::Speaking;
        if std::mem::replace(&mut self.has_spoken, true) {
            return Vec::new();
        }
        vec![self.start_deadline(Deadline::Settled, SETTLING)]
    }

    /// The card is on screen; a sound being checked no longer holds anything up.
    fn wait_for_approval(&mut self) -> Vec<Action> {
        self.phase = Phase::NeedsApproval;
        if std::mem::take(&mut self.is_checking) {
            return vec![Action::ResumePlayback];
        }
        Vec::new()
    }

    fn pass_deadline(&mut self, deadline: Deadline) -> Vec<Action> {
        match deadline {
            Deadline::TurnEnd if self.phase == Phase::Listening => self.ask(),
            Deadline::FalseAlarm if self.is_checking => {
                self.is_checking = false;
                vec![Action::ResumePlayback]
            }
            Deadline::Settled => {
                self.is_settled = true;
                Vec::new()
            }
            Deadline::Idle if self.phase == Phase::Listening => self.end(),
            _ => Vec::new(),
        }
    }

    /// A reply under way keeps what was heard; one not heard yet is stopped, its question kept.
    fn end(&mut self) -> Vec<Action> {
        let has_reply = matches!(self.phase, Phase::Thinking | Phase::Speaking | Phase::NeedsApproval);
        self.phase = Phase::Ended;
        if has_reply {
            vec![Action::CutReply { turn: self.turn }]
        } else {
            Vec::new()
        }
    }

    fn start_deadline(&mut self, deadline: Deadline, after: Duration) -> Action {
        self.cancel_deadline(deadline);
        Action::StartDeadline {
            deadline,
            id: self.deadlines[deadline as usize],
            after,
        }
    }

    /// The one running, if any, no longer counts.
    fn cancel_deadline(&mut self, deadline: Deadline) {
        self.deadlines[deadline as usize] += 1;
    }
}

/// Whether `words` ask for the turn: anything but a sound of listening, and even that when Roci has `asked` something.
fn takes_turn(words: &str, asked: bool) -> bool {
    let mut spoken = words
        .split_whitespace()
        .map(|word| {
            word.chars()
                .filter(|c| c.is_alphanumeric())
                .collect::<String>()
                .to_lowercase()
        })
        .filter(|word| !word.is_empty())
        .peekable();
    spoken.peek().is_some() && (asked || spoken.any(|word| !LISTENING_SOUNDS.contains(&word.as_str())))
}

/// Whether the words end as a sentence does, in any script the speech models write.
fn reads_finished(words: &str) -> bool {
    words.trim_end().ends_with(['.', '!', '?', '。', '！', '？', '।'])
}

fn join_words(first: &str, second: &str) -> String {
    [first.trim(), second.trim()]
        .into_iter()
        .filter(|words| !words.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUIET: Duration = Duration::from_millis(300);

    /// The deadline of `kind` an action list starts.
    fn find_deadline(actions: &[Action], kind: Deadline) -> Option<(u64, Duration)> {
        actions.iter().find_map(|action| match action {
            Action::StartDeadline { deadline, id, after } if *deadline == kind => Some((*id, *after)),
            _ => None,
        })
    }

    fn say(conversation: &mut Conversation, words: &str) -> Vec<Action> {
        let mut actions = conversation.hear(Message::SpeechStarted);
        actions.extend(conversation.hear(Message::SpeechEnded {
            words: words.into(),
            quiet: QUIET,
        }));
        actions
    }

    fn pass(conversation: &mut Conversation, actions: &[Action], deadline: Deadline) -> Vec<Action> {
        let (id, _) = find_deadline(actions, deadline).unwrap();
        conversation.hear(Message::DeadlinePassed { deadline, id })
    }

    /// A conversation whose first question is asked, as turn 1.
    fn asked() -> Conversation {
        let mut conversation = Conversation::default();
        conversation.hear(Message::Ready);
        let said = say(&mut conversation, "What moved?");
        let asked = pass(&mut conversation, &said, Deadline::TurnEnd);
        assert!(matches!(&asked[..], [Action::Ask { turn: 1, question }] if question == "What moved?"));
        conversation
    }

    /// One whose reply is playing and whose echo has settled.
    fn speaking() -> Conversation {
        let mut conversation = asked();
        let sounded = conversation.hear(Message::ReplySounded { turn: 1 });
        pass(&mut conversation, &sounded, Deadline::Settled);
        assert_eq!(conversation.state(), ConversationState::Speaking);
        conversation
    }

    // T1: a pause mid-thought sends half a question, or a finished one waits too long.
    #[test]
    fn a_turn_ends_sooner_when_its_words_read_as_finished() {
        let mut conversation = Conversation::default();
        conversation.hear(Message::Ready);
        let paused = say(&mut conversation, "Tell Maya that");
        let (old, wait) = find_deadline(&paused, Deadline::TurnEnd).unwrap();
        assert_eq!(wait, UNFINISHED_QUIET - QUIET);
        let went_on = say(&mut conversation, "the launch moved.");
        assert_eq!(
            find_deadline(&went_on, Deadline::TurnEnd).unwrap().1,
            FINISHED_QUIET - QUIET
        );
        let late = Message::DeadlinePassed {
            deadline: Deadline::TurnEnd,
            id: old,
        };
        assert!(conversation.hear(late).is_empty(), "the first pause no longer counts");
        let sent = pass(&mut conversation, &went_on, Deadline::TurnEnd);
        assert!(matches!(&sent[..], [Action::Ask { question, .. }] if question == "Tell Maya that the launch moved."));
    }

    // T2: a cough or "mm-hmm" ends Roci's answer, or real words don't.
    #[test]
    fn only_words_that_ask_for_the_turn_take_it() {
        for sound in ["", "Mm-hmm.", "Okay, right."] {
            let mut conversation = speaking();
            let heard = say(&mut conversation, sound);
            assert_eq!(heard[0], Action::PausePlayback, "{sound}");
            assert_eq!(
                pass(&mut conversation, &heard, Deadline::FalseAlarm),
                [Action::ResumePlayback]
            );
            assert_eq!(conversation.state(), ConversationState::Speaking);
        }
        let mut conversation = speaking();
        let heard = say(&mut conversation, "Stop.");
        assert!(heard.contains(&Action::CutReply { turn: 1 }));
        assert_eq!(conversation.words(), "Stop.");
        assert!(takes_turn("Okay.", true), "an answer to what Roci asked");
    }

    // T3: Roci pauses for its own echo before the canceller has settled.
    #[test]
    fn at_the_start_sound_alone_does_not_pause_the_reply() {
        let mut conversation = asked();
        conversation.hear(Message::ReplySounded { turn: 1 });
        assert!(conversation.hear(Message::SpeechStarted).is_empty());
        let taken = conversation.hear(Message::WordsHeard("Wait, no".into()));
        assert_eq!(taken, [Action::CutReply { turn: 1 }]);
    }

    // T4: going on before the first sound leaves half a question in the chat, or its late reply speaks over the new turn.
    #[test]
    fn a_question_stays_open_until_the_reply_is_heard() {
        let mut conversation = asked();
        let more = say(&mut conversation, "And who asked for it?");
        assert!(more.contains(&Action::WithdrawQuestion { turn: 1 }));
        assert!(
            conversation.hear(Message::ReplySounded { turn: 1 }).is_empty(),
            "the old reply is dropped"
        );
        assert_eq!(conversation.state(), ConversationState::Listening);
        let sent = pass(&mut conversation, &more, Deadline::TurnEnd);
        assert!(matches!(&sent[..], [Action::Ask { question, .. }] if question == "What moved? And who asked for it?"));
    }

    // T6: words said while the models load are shown and never answered.
    #[test]
    fn what_was_said_while_loading_is_asked_once_ready() {
        let mut conversation = Conversation::default();
        assert!(say(&mut conversation, "What moved?").is_empty());
        let ready = conversation.hear(Message::Ready);
        let sent = pass(&mut conversation, &ready, Deadline::TurnEnd);
        assert!(matches!(&sent[..], [Action::Ask { question, .. }] if question == "What moved?"));
    }

    // T5: a voice in the room answers an approval card.
    #[test]
    fn a_voice_never_answers_an_approval() {
        let mut conversation = asked();
        conversation.hear(Message::ApprovalNeeded { turn: 1 });
        say(&mut conversation, "Yes, do it.");
        assert_eq!(conversation.state(), ConversationState::NeedsApproval);
        conversation.hear(Message::ApprovalSettled { turn: 1 });
        assert_eq!(conversation.state(), ConversationState::Thinking);
    }
}
