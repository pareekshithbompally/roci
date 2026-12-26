//! One spoken reply: its text as it is written, the sentences waiting for a voice, and how much of it has been heard.

use std::collections::{HashSet, VecDeque};
use std::time::Instant;

use roci_core::speech::SpokenChunk;
use roci_core::speech::duplex::Playhead;
use roci_core::speech::sentences::{Sentence, SentenceCutter, WordCue, estimate_word_cues};
use roci_core::transcription::audio::{SAMPLE_RATE, resample};
use roci_core::transcription::bands::WINDOW_SAMPLES;
use roci_core::transcription::pipeline::CancelToken;

use super::times::TurnTimes;

/// From the second on, sentences are spoken together up to this length; the first goes as soon as it ends.
const SPOKEN_TOGETHER: usize = 60;
/// Clips with sound at once: the one playing, and one ready behind it.
const READY_CLIPS: usize = 2;

/// A sentence made into sound, or one that is only shown when the voice reaches it.
struct Clip {
    /// The audio engine's number for it; None for one with no sound.
    id: Option<u64>,
    sentence: Sentence,
    cues: Vec<WordCue>,
    /// Its sound at the meter's rate.
    sound: Vec<f32>,
}

impl Clip {
    /// How much of the reply is out once this clip has been heard.
    fn written_end(&self) -> usize {
        self.sentence.start + self.sentence.written.chars().count()
    }
}

pub(super) struct SpokenReply {
    pub(super) turn: u64,
    /// The turn's one stop: its model, its voice and its sound.
    pub(super) cancel: CancelToken,
    /// Its message's id, once its question is in the chat.
    pub(super) id: Option<String>,
    /// Calls waiting for the user's answer.
    pub(super) approvals: HashSet<String>,
    /// Its own words have begun to play: what Roci says about its work doesn't count.
    pub(super) has_sounded: bool,
    pub(super) has_failed: bool,
    /// Characters of it heard so far, as written.
    pub(super) heard: usize,
    shown: usize,
    text: String,
    cutter: SentenceCutter,
    waiting: VecDeque<Sentence>,
    clips: VecDeque<Clip>,
    /// The app knows its words are written and wait for the voice.
    has_told_wait: bool,
    pub(super) times: TurnTimes,
    has_begun: bool,
    is_making: bool,
    is_written: bool,
}

impl SpokenReply {
    pub(super) fn new(turn: u64, cancel: CancelToken, quiet_since: Option<Instant>) -> Self {
        Self {
            turn,
            cancel,
            id: None,
            approvals: HashSet::new(),
            has_sounded: false,
            has_failed: false,
            heard: 0,
            shown: 0,
            text: String::new(),
            cutter: SentenceCutter::default(),
            waiting: VecDeque::new(),
            clips: VecDeque::new(),
            has_told_wait: false,
            times: TurnTimes::start(quiet_since),
            has_begun: false,
            is_making: false,
            is_written: false,
        }
    }

    pub(super) fn add_text(&mut self, text: &str) {
        self.times.written.get_or_insert_with(Instant::now);
        self.text.push_str(text);
        self.waiting.extend(self.cutter.push_text(text));
    }

    /// The model is done: what it wrote last is a sentence, however it ends.
    pub(super) fn end_text(&mut self) {
        self.waiting.extend(self.cutter.finish());
        self.is_written = true;
    }

    /// Something Roci says that isn't part of the reply.
    pub(super) fn add_line(&mut self, line: &str) {
        self.waiting.push_back(Sentence {
            spoken: line.to_string(),
            written: String::new(),
            start: self.text.chars().count(),
        });
    }

    pub(super) fn fail(&mut self, line: &str) {
        self.end_text();
        self.has_failed = true;
        self.add_line(line);
    }

    /// Nothing is being said, or about to be, while the model still works.
    pub(super) fn is_silent(&self) -> bool {
        !self.is_written
            && !self.is_making
            && self.clips.is_empty()
            && self.waiting.is_empty()
            && self.approvals.is_empty()
    }

    /// The next words to make into sound, when it is time; sentences only shown go straight behind the voice.
    pub(super) fn take_next(&mut self) -> Option<Sentence> {
        while !self.is_making && self.clips.iter().filter(|clip| clip.id.is_some()).count() < READY_CLIPS {
            let mut sentence = self.waiting.pop_front()?;
            if !sentence.is_spoken() {
                self.show_only(sentence);
                continue;
            }
            while self.has_begun && sentence.spoken.chars().count() < SPOKEN_TOGETHER {
                let Some(next) = self
                    .waiting
                    .pop_front_if(|next| next.is_spoken() && !next.written.is_empty())
                else {
                    break;
                };
                sentence.join(&next);
            }
            self.has_begun = true;
            self.times.voiced.get_or_insert_with(Instant::now);
            self.is_making = true;
            return Some(sentence);
        }
        None
    }

    /// Its id, the first time its own words go to the voice; None for what Roci says about its work, and after.
    pub(super) fn take_first_wait(&mut self, sentence: &Sentence) -> Option<String> {
        let id = self
            .id
            .clone()
            .filter(|_| !sentence.written.is_empty() && !self.has_told_wait)?;
        self.has_told_wait = true;
        Some(id)
    }

    pub(super) fn add_clip(&mut self, id: u64, sentence: Sentence, sound: &SpokenChunk) {
        self.times.made.get_or_insert_with(Instant::now);
        self.is_making = false;
        self.clips.push_back(Clip {
            id: Some(id),
            cues: estimate_word_cues(&sentence, sound.duration_ms()),
            // Without it the form rests while this clip plays; the clip is heard all the same.
            sound: resample(&sound.samples, sound.rate, SAMPLE_RATE).unwrap_or_default(),
            sentence,
        });
    }

    /// `sentence` appears when the voice reaches it.
    pub(super) fn show_only(&mut self, sentence: Sentence) {
        self.is_making = false;
        self.clips.push_back(Clip {
            id: None,
            sentence,
            cues: Vec::new(),
            sound: Vec::new(),
        });
        self.pass_silent_clips();
    }

    /// `clip` has been heard to its end; false for one of an older turn.
    pub(super) fn end_clip(&mut self, clip: u64) -> bool {
        let Some(at) = self.clips.iter().position(|c| c.id == Some(clip)) else {
            return false;
        };
        for done in self.clips.drain(..=at) {
            self.heard = self.heard.max(done.written_end());
        }
        self.pass_silent_clips();
        true
    }

    fn pass_silent_clips(&mut self) {
        while let Some(clip) = self.clips.pop_front_if(|clip| clip.id.is_none()) {
            self.heard = self.heard.max(clip.written_end());
        }
    }

    /// Brings `heard` up to where the voice is; false when `playhead` isn't in this reply.
    pub(super) fn follow(&mut self, playhead: Playhead) -> bool {
        let Some(clip) = self.clips.iter().find(|clip| clip.id == Some(playhead.clip)) else {
            return false;
        };
        let said = clip.cues.iter().take_while(|cue| cue.at_ms <= playhead.at_ms).last();
        self.heard = self.heard.max(said.map_or(0, |cue| cue.written_end));
        true
    }

    /// Whether some of the reply itself, or why it failed, has been heard.
    pub(super) fn is_sounding(&self) -> bool {
        self.heard > 0 || self.has_failed
    }

    /// The clip's sound around `playhead`, a meter's window long.
    pub(super) fn find_sound(&self, playhead: Playhead) -> Option<&[f32]> {
        let clip = self.clips.iter().find(|clip| clip.id == Some(playhead.clip))?;
        let at = usize::try_from(playhead.at_ms * u64::from(SAMPLE_RATE) / 1000).ok()?;
        let end = at.min(clip.sound.len());
        Some(&clip.sound[end.saturating_sub(WINDOW_SAMPLES)..end])
    }

    /// The reply up to what was heard, when more has been since the last time.
    pub(super) fn take_newly_heard(&mut self) -> Option<String> {
        (std::mem::replace(&mut self.shown, self.heard) < self.heard)
            .then(|| self.text.chars().take(self.heard).collect())
    }

    /// All of it is written and heard.
    pub(super) fn is_heard(&self) -> bool {
        self.is_written && !self.is_making && self.waiting.is_empty() && self.clips.is_empty()
    }

    /// Whether it ends by asking the user something.
    pub(super) fn asks(&self) -> bool {
        self.text.trim_end().ends_with(['?', '？'])
    }
}

/// What Roci says it is doing, by the tool's activity (`ToolActivity::key`).
pub(super) fn choose_work_line(activity: &str) -> &'static str {
    let tool = activity.split('.').next().unwrap_or_default();
    match tool {
        "roci_knowledge" => "Let me look through your meetings and notes.",
        "roci_todo" => "Let me look at your to-dos.",
        "apple_calendar" => "Let me check your calendar.",
        "apple_notes" => "Let me check your notes.",
        "web_search" => "Let me look that up.",
        _ => "One moment.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Makes the next sentence a one-second clip; what it says.
    fn speak(reply: &mut SpokenReply, id: u64) -> String {
        let sentence = reply.take_next().unwrap();
        let spoken = sentence.spoken.clone();
        let sound = SpokenChunk {
            samples: vec![0.1; 16_000],
            rate: 16_000,
            marks: Vec::new(),
        };
        reply.add_clip(id, sentence, &sound);
        spoken
    }

    // The screen blames the chat model for the voice's wait, or a line about tool work ends the chat model's.
    #[test]
    fn the_wait_is_the_voices_once_the_replys_own_words_go_to_it() {
        let mut reply = SpokenReply::new(1, CancelToken::new(), None);
        reply.id = Some("r".into());
        reply.add_line("One moment.");
        let line = reply.take_next().unwrap();
        assert_eq!(reply.take_first_wait(&line), None);
        reply.show_only(line);
        reply.add_text("It moved to Friday. Maya asked. ");
        let first = reply.take_next().unwrap();
        assert_eq!(reply.take_first_wait(&first), Some("r".into()));
        assert_eq!(reply.take_first_wait(&first), None);
    }

    // T1: Roci waits for the whole answer, gets sentences ahead, or an interruption keeps words nobody heard.
    #[test]
    fn a_reply_is_spoken_as_it_comes_and_knows_what_was_heard() {
        let mut reply = SpokenReply::new(1, CancelToken::new(), None);
        reply.add_text("It moved to Friday. Maya");
        assert_eq!(speak(&mut reply, 1), "It moved to Friday.");
        assert!(reply.take_next().is_none(), "the next sentence isn't written yet");
        reply.add_text(" asked for it. So did Sam.\n```\ncode\n```\nAnything else?");
        assert_eq!(speak(&mut reply, 2), "Maya asked for it. So did Sam.");
        reply.end_text();
        assert!(
            reply.take_next().is_none(),
            "one plays and one is ready: no more is made"
        );

        assert!(reply.follow(Playhead { clip: 1, at_ms: 400 }));
        let heard = reply.take_newly_heard().unwrap();
        assert!(
            "It moved to Friday. ".starts_with(&heard) && heard.len() < 20,
            "{heard}"
        );
        assert!(reply.end_clip(1) && !reply.end_clip(1));
        assert_eq!(speak(&mut reply, 3), "Anything else?");
        assert!(reply.end_clip(2));
        assert!(
            reply.take_newly_heard().unwrap().ends_with("```\n"),
            "code shows when the voice reaches it"
        );
        assert!(!reply.is_heard() && reply.end_clip(3) && reply.is_heard() && reply.asks());
    }
}
