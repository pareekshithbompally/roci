//! Voice conversations: one task owns each, and is the only one that changes it (docs/adr/0043).
//! The microphone, the chat's reply and the voice run beside it and send it messages; an old turn's are dropped by number.

mod device_audio;
mod reply;
mod times;

use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use roci_ai::mcp::McpApprovalRequest;
use roci_ai::providers::ReasoningEffort;
use roci_core::conversation::{
    Action, Conversation, ConversationHold, ConversationState, Message, hold_for_conversation,
};
use roci_core::models::registry::sources::ON_DEVICE_PROVIDER;
use roci_core::models::{catalog, llama_server};
use roci_core::recording::permissions::{PermissionKind, PermissionRow, PermissionState, find_missing_permission};
use roci_core::settings::default_models::ReadAloud;
use roci_core::speech::duplex::{DuplexAudio, DuplexListener, Playhead};
use roci_core::speech::sentences::Sentence;
use roci_core::speech::{Backup, ReadingVoice, SpokenChunk};
use roci_core::transcription::adapters::read_speech_choice;
use roci_core::transcription::bands::{BandMeter, WINDOW_SAMPLES};
use roci_core::transcription::dictation_session::DictationLevels;
use roci_core::transcription::ears::Ears;
use roci_core::transcription::pipeline::CancelToken;
use serde::Serialize;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;

use crate::chat::{ChatInput, SpokenTurn};
use crate::chat_parts::ToolState;
use crate::meetings::RunChoices;
use crate::recording::read_permission;
use crate::transcription::DictationLevelsStream;
use crate::{ApiError, ApiResult, Backend, ChatEvent};
use reply::{SpokenReply, choose_work_line};

pub(crate) use device_audio::DEVICE_SILENCE;
pub use device_audio::{DeviceConversation, DevicePiece, DeviceTold, SoundOrder};

/// Tools at work this long with nothing said: Roci says what it is doing.
const QUIET_WORK: Duration = Duration::from_millis(1_500);
/// What Roci says when a reply fails; the chat shows why.
const FAILED_LINE: &str = "Sorry, I couldn't get an answer. The chat shows what went wrong.";
/// What Roci says when a tool waits for the user.
const APPROVAL_LINE: &str = "I need your OK on screen for that.";
/// How long quitting waits for a conversation to save what was heard.
const SHUTDOWN_LIMIT: Duration = Duration::from_secs(5);

/// Where a conversation happens.
#[derive(Debug, Clone, Default)]
pub struct ConversationInput {
    /// The chat it goes on in; None starts a new one with the first question.
    pub session_id: Option<String>,
    /// A new chat's meeting.
    pub meeting_id: Option<String>,
}

/// What starting a conversation came to.
pub enum ConversationStart {
    Started(ConversationStream),
    MissingPermission {
        kind: PermissionKind,
        state: PermissionState,
    },
}

/// What the app hears of a conversation, in order.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ConversationEvent {
    StateChanged {
        state: ConversationState,
    },
    /// The user's words not answered yet, as they are heard; empty once their question is in the chat (`Asked`).
    WordsHeard {
        text: String,
    },
    /// The question is in the chat, and its reply has begun.
    Asked {
        session_id: String,
        question_id: String,
        reply_id: String,
        text: String,
    },
    /// Reply `reply_id` has words, and waits for the voice to say its first.
    VoiceAwaited {
        reply_id: String,
    },
    /// Reply `reply_id` as far as it has been heard, as it is written.
    ReplyHeard {
        reply_id: String,
        text: String,
    },
    /// A connected app's tool asks to run: answered as in any chat.
    ApprovalNeeded {
        request: McpApprovalRequest,
    },
    ApprovalWithdrawn {
        call_id: String,
    },
    /// Reply `reply_id` is over, heard to its end or stopped: nothing more of it is said.
    ReplyEnded {
        reply_id: String,
    },
    /// The chosen voice failed: a system voice speaks from here on.
    VoiceChanged,
    /// It is over and saved; nothing follows. `error`: why, when nobody ended it.
    Ended {
        error: Option<ApiError>,
    },
}

/// An open conversation, read with `next_event`; dropping it ends it.
pub struct ConversationStream {
    id: String,
    events: mpsc::UnboundedReceiver<ConversationEvent>,
    levels: watch::Receiver<Option<DictationLevels>>,
    control: ConversationControl,
}

/// What the user does to an open conversation.
#[derive(Clone)]
pub struct ConversationControl(mpsc::UnboundedSender<Input>);

impl ConversationControl {
    pub fn end(&self) {
        self.send(Input::Rule(Message::End));
    }

    /// Ends the user's turn now.
    pub fn send_now(&self) {
        self.send(Input::Rule(Message::SendNow));
    }

    pub fn set_muted(&self, muted: bool) {
        self.send(Input::Mute(muted));
    }

    fn send(&self, input: Input) {
        // Nobody listens once it has ended.
        let _ = self.0.send(input);
    }
}

impl ConversationStream {
    pub fn id(&self) -> String {
        self.id.clone()
    }

    pub async fn next_event(&mut self) -> Option<ConversationEvent> {
        self.events.recv().await
    }

    /// How loud whoever is speaking is: the user, or Roci.
    pub fn subscribe_levels(&self) -> DictationLevelsStream {
        DictationLevelsStream::new(self.levels.clone())
    }

    pub fn get_control(&self) -> ConversationControl {
        self.control.clone()
    }
}

impl Drop for ConversationStream {
    fn drop(&mut self) {
        self.control.end();
    }
}

/// The open conversation, as quitting or a switch of the microphone ends it.
#[derive(Default)]
pub(crate) struct OpenConversation(Mutex<Option<(ConversationControl, JoinHandle<()>)>>);

impl OpenConversation {
    /// Ends it, and waits until what was heard is saved.
    pub(crate) async fn close(&self) {
        let open = self.0.lock().take();
        if let Some((control, task)) = open {
            control.end();
            if tokio::time::timeout(SHUTDOWN_LIMIT, task).await.is_err() {
                tracing::warn!("a voice conversation didn't end before shutdown");
            }
        }
    }
}

/// Everything the conversation's task is told.
enum Input {
    Rule(Message),
    Mute(bool),
    /// The microphone's newest sound: also the clock playback is followed by.
    Sound(Vec<f32>),
    ClipEnded(u64),
    Posted {
        turn: u64,
        place: Place,
        question: Posted,
    },
    Reply {
        turn: u64,
        event: Box<ChatEvent>,
    },
    Spoken {
        turn: u64,
        sentence: Sentence,
        sound: roci_core::Result<SpokenChunk>,
    },
    /// Tools have been at work for a while in turn `turn`.
    StillWorking {
        turn: u64,
        activity: String,
    },
    /// Something it can't go on without failed.
    Broke(ApiError),
}

/// A question in its chat.
struct Posted {
    question_id: String,
    reply_id: String,
    text: String,
}

/// The chat as the last question left it.
#[derive(Clone, Default)]
struct Place {
    session_id: Option<String>,
    /// A question of this conversation is its last: one that goes on can take its place.
    has_question: bool,
}

/// The audio engine's reports, passed on to who needs them.
struct Listener {
    ears: mpsc::UnboundedSender<Vec<f32>>,
    inputs: mpsc::UnboundedSender<Input>,
}

impl DuplexListener for Listener {
    fn hear(&self, pcm: Vec<f32>) {
        let _ = self.ears.send(pcm.clone());
        let _ = self.inputs.send(Input::Sound(pcm));
    }

    fn end_clip(&self, clip: u64) {
        let _ = self.inputs.send(Input::ClipEnded(clip));
    }

    fn fail(&self, message: String) {
        let error = ApiError::from(roci_core::Error::Unavailable(message));
        let _ = self.inputs.send(Input::Broke(error));
    }
}

impl Backend {
    /// Opens a voice conversation: it listens at once, and answers once its models are loaded.
    pub async fn start_conversation(&self, input: ConversationInput) -> ApiResult<ConversationStart> {
        if let Some(PermissionRow { kind, state }) =
            find_missing_permission(&[PermissionKind::Microphone], read_permission)
        {
            return Ok(ConversationStart::MissingPermission { kind, state });
        }
        let Some(audio) = self.inner.duplex_audio.clone() else {
            return Err(ApiError::unavailable("Voice conversations need the app's audio engine"));
        };
        Ok(ConversationStart::Started(self.open_conversation(input, audio).await?))
    }

    /// Ends the open conversation, a paired device's too, and waits until it is saved and the microphone is free.
    pub async fn end_conversation(&self) {
        self.inner.conversation.close().await;
    }

    /// Opens a conversation that is heard and spoken through `audio`.
    async fn open_conversation(
        &self,
        input: ConversationInput,
        audio: Arc<dyn DuplexAudio>,
    ) -> ApiResult<ConversationStream> {
        // Refused here, before anything opens, when no speech model is chosen or it isn't downloaded.
        read_speech_choice(self.store()).await?;
        let voice = self.read_read_aloud().await?;
        let speaking = Arc::new(ReadingVoice::new(
            voice.engine.as_stored(),
            voice.voice.clone(),
            Backup::Always,
        ));
        self.inner.device_writing.give_way().await;
        let hold = hold_for_conversation()?;
        self.inner.speech.stop_speech();

        let (inputs, inbox) = mpsc::unbounded_channel();
        let (ears, heard) = mpsc::unbounded_channel();
        let listener = Arc::new(Listener {
            ears,
            inputs: inputs.clone(),
        });
        let opening = audio.clone();
        tokio::task::spawn_blocking(move || opening.open(listener))
            .await
            .map_err(roci_core::Error::from)??;

        let id = roci_core::now_ms().to_string();
        let (events, received) = mpsc::unbounded_channel();
        let (levels, shown) = watch::channel(None);
        let control = ConversationControl(inputs.clone());
        let preparing = tokio::spawn(prepare(
            self.clone(),
            input.session_id.clone(),
            voice,
            heard,
            inputs.clone(),
        ));
        let owner = Owner {
            backend: self.clone(),
            id: id.clone(),
            meeting_id: input.meeting_id,
            place: Place {
                session_id: input.session_id,
                has_question: false,
            },
            audio,
            voice: speaking,
            has_told_change: false,
            rules: Conversation::default(),
            shown_state: ConversationState::Starting,
            shown_words: String::new(),
            reply: None,
            writing: None,
            quiet_since: None,
            goes_on: false,
            is_paused: false,
            clips: 0,
            meter: BandMeter::new(),
            mic: Vec::new(),
            error: None,
            inputs,
            events,
            levels,
        };
        let task = tokio::spawn(owner.run(inbox, preparing, hold));
        *self.inner.conversation.0.lock() = Some((control.clone(), task));
        Ok(ConversationStream {
            id,
            events: received,
            levels: shown,
            control,
        })
    }

    /// The chat and voice models a conversation runs on this Mac's server, in the order they are needed.
    async fn list_conversation_models(&self, session_id: Option<String>, voice: &ReadAloud) -> ApiResult<Vec<String>> {
        let chat = self.read_next_reply(session_id).await?.model;
        let chat = chat.filter(|(model, _)| model.provider == ON_DEVICE_PROVIDER);
        let voice = catalog::find_model(voice.engine.as_stored()).ok();
        Ok(chat
            .map(|(model, _)| model.model_id)
            .into_iter()
            .chain(voice.map(|model| model.id.to_string()))
            .collect())
    }

    /// Clears the GPU and loads what the conversation runs; one that doesn't load says so when it is needed.
    async fn load_conversation_models(&self, session_id: Option<String>, voice: &ReadAloud) -> ApiResult<()> {
        let engine = self.inner.models.engine().clone();
        tokio::task::spawn_blocking(move || engine.free_all_models("a voice conversation"))
            .await
            .map_err(roci_core::Error::from)?;
        let kept = self.list_conversation_models(session_id.clone(), voice).await?;
        let paths = self.store().paths();
        if paths.llama_server.is_some() && (!kept.is_empty() || llama_server::get_running_server_url().is_some()) {
            llama_server::keep_only_models(paths, &kept).await?;
        }
        self.read_prompt_ahead(make_spoken_input(session_id, None, String::new(), "", false))
            .await
    }
}

/// Starts the ears on what has been said so far, then loads the rest, and says when all is ready.
async fn prepare(
    backend: Backend,
    session_id: Option<String>,
    voice: ReadAloud,
    heard: mpsc::UnboundedReceiver<Vec<f32>>,
    inputs: mpsc::UnboundedSender<Input>,
) {
    let job = match backend.prepare_speech_job(&RunChoices::default()).await {
        Ok(job) => job,
        Err(error) => {
            let _ = inputs.send(Input::Broke(error.into()));
            return;
        }
    };
    let told = inputs.clone();
    let ears = Ears::new(job, backend.store().clone(), move |message| {
        let _ = told.send(Input::Rule(message));
    });
    let broken = inputs.clone();
    tokio::spawn(async move {
        if let Err(error) = ears.listen(heard).await {
            let _ = broken.send(Input::Broke(error.into()));
        }
    });
    if let Err(error) = backend.load_conversation_models(session_id, &voice).await {
        tracing::warn!("a voice conversation's models didn't all load: {error:?}");
    }
    let _ = inputs.send(Input::Rule(Message::Ready));
}

fn make_spoken_input(
    session_id: Option<String>,
    meeting_id: Option<String>,
    text: String,
    conversation_id: &str,
    goes_on: bool,
) -> ChatInput {
    ChatInput {
        session_id,
        meeting_id,
        text,
        reasoning_effort: ReasoningEffort::None,
        voice: Some(SpokenTurn {
            conversation_id: conversation_id.to_string(),
            goes_on,
        }),
        ..ChatInput::default()
    }
}

/// The conversation's task: its state, and everything it runs.
struct Owner {
    backend: Backend,
    id: String,
    meeting_id: Option<String>,
    place: Place,
    audio: Arc<dyn DuplexAudio>,
    voice: Arc<ReadingVoice>,
    /// The app knows a system voice took over.
    has_told_change: bool,
    rules: Conversation,
    shown_state: ConversationState,
    shown_words: String,
    /// The reply being thought of or spoken.
    reply: Option<SpokenReply>,
    /// The last question's task: done once its reply is saved as it was heard. The next question waits for it.
    writing: Option<JoinHandle<Place>>,
    /// When the user's voice last went quiet: where a turn's wait begins.
    quiet_since: Option<Instant>,
    /// The next question takes the place of the last one, which wasn't answered yet.
    goes_on: bool,
    is_paused: bool,
    /// Clips played so far: the newest one's number.
    clips: u64,
    meter: BandMeter,
    /// The microphone's newest sound, a meter's window long.
    mic: Vec<f32>,
    error: Option<ApiError>,
    inputs: mpsc::UnboundedSender<Input>,
    events: mpsc::UnboundedSender<ConversationEvent>,
    levels: watch::Sender<Option<DictationLevels>>,
}

impl Owner {
    async fn run(
        mut self,
        mut inbox: mpsc::UnboundedReceiver<Input>,
        preparing: JoinHandle<()>,
        hold: ConversationHold,
    ) {
        while self.rules.state() != ConversationState::Ended {
            let Some(input) = inbox.recv().await else { break };
            self.take(input);
        }
        preparing.abort();
        let (audio, paths) = (self.audio.clone(), self.backend.store().paths().clone());
        let closed = tokio::task::spawn_blocking(move || audio.close()).await;
        if let Err(error) = closed {
            tracing::error!("a voice conversation's audio didn't close: {error}");
        }
        if let Some(writing) = self.writing.take() {
            let _ = writing.await;
        }
        drop(hold);
        let _ = tokio::task::spawn_blocking(move || llama_server::apply_waiting_presets(&paths)).await;
        let error = self.error.take();
        self.show(ConversationEvent::Ended { error });
    }

    fn take(&mut self, input: Input) {
        match input {
            Input::Rule(message) => self.hear(message),
            Input::Mute(muted) => self.audio.set_muted(muted),
            Input::Sound(pcm) => self.follow_sound(&pcm),
            Input::ClipEnded(clip) => self.end_clip(clip),
            Input::Posted { turn, place, question } => self.note_posted(turn, place, question),
            Input::Reply { turn, event } if self.is_current(turn) => self.take_reply(*event),
            Input::Spoken { turn, sentence, sound } if self.is_current(turn) => self.take_sound(sentence, sound),
            Input::StillWorking { turn, activity } if self.is_current(turn) => self.say_work(&activity),
            // From a turn that is over.
            Input::Reply { .. } | Input::Spoken { .. } | Input::StillWorking { .. } => {}
            Input::Broke(error) => {
                tracing::error!("a voice conversation ended: {error:?}");
                self.error = Some(error);
                self.hear(Message::End);
            }
        }
    }

    fn is_current(&self, turn: u64) -> bool {
        self.reply.as_ref().is_some_and(|reply| reply.turn == turn)
    }

    fn show(&self, event: ConversationEvent) {
        // The app may have stopped reading: the conversation still ends in order.
        let _ = self.events.send(event);
    }

    /// Passes `message` to the rules, does what they say, and shows what changed.
    fn hear(&mut self, message: Message) {
        match &message {
            Message::SpeechStarted => self.quiet_since = None,
            Message::SpeechEnded { quiet, .. } => self.quiet_since = Instant::now().checked_sub(*quiet),
            _ => {}
        }
        for action in self.rules.hear(message) {
            self.act(action);
        }
        self.show_words();
        let state = self.rules.state();
        if state != self.shown_state {
            self.shown_state = state;
            self.show(ConversationEvent::StateChanged { state });
        }
    }

    /// The user's words, until their question is in the chat: they never leave the screen on the way.
    fn show_words(&mut self) {
        let is_in_chat = self.reply.as_ref().is_some_and(|reply| reply.id.is_some());
        let words = if is_in_chat { String::new() } else { self.rules.words() };
        if words != self.shown_words {
            self.shown_words.clone_from(&words);
            self.show(ConversationEvent::WordsHeard { text: words });
        }
    }

    fn act(&mut self, action: Action) {
        match action {
            Action::Ask { turn, question } => self.ask(turn, question),
            Action::PausePlayback => {
                self.is_paused = true;
                self.audio.pause();
            }
            Action::ResumePlayback => {
                self.resume();
                self.speak_next();
            }
            Action::CutReply { .. } => self.cut_reply(),
            Action::WithdrawQuestion { .. } => {
                self.goes_on = true;
                self.drop_reply();
            }
            Action::StartDeadline { deadline, id, after } => {
                self.send_later(after, Input::Rule(Message::DeadlinePassed { deadline, id }));
            }
        }
    }

    /// One timer for one deadline.
    fn send_later(&self, after: Duration, input: Input) {
        let inputs = self.inputs.clone();
        tokio::spawn(async move {
            tokio::time::sleep(after).await;
            let _ = inputs.send(input);
        });
    }

    fn resume(&mut self) {
        self.is_paused = false;
        self.audio.resume();
    }

    // ── The reply ──

    fn ask(&mut self, turn: u64, question: String) {
        let cancel = CancelToken::new();
        self.reply = Some(SpokenReply::new(turn, cancel.clone(), self.quiet_since.take()));
        let question = Question {
            backend: self.backend.clone(),
            place: self.place.clone(),
            input: make_spoken_input(
                None,
                self.meeting_id.clone(),
                question,
                &self.id,
                std::mem::take(&mut self.goes_on),
            ),
            turn,
            cancel,
            inputs: self.inputs.clone(),
        };
        self.writing = Some(tokio::spawn(question.ask_after(self.writing.take())));
    }

    fn note_posted(&mut self, turn: u64, place: Place, question: Posted) {
        self.place = place;
        let reply_id = question.reply_id.clone();
        if let Some(reply) = self.reply.as_mut().filter(|reply| reply.turn == turn) {
            reply.id = Some(question.reply_id.clone());
        }
        self.show(ConversationEvent::Asked {
            session_id: self.place.session_id.clone().unwrap_or_default(),
            question_id: question.question_id,
            reply_id: question.reply_id,
            text: question.text,
        });
        self.show_words();
        // Stopped before its question was in the chat.
        if !self.is_current(turn) {
            self.show(ConversationEvent::ReplyEnded { reply_id });
        }
    }

    fn take_reply(&mut self, event: ChatEvent) {
        let Some(reply) = &mut self.reply else { return };
        match event {
            ChatEvent::TextDelta { text } => reply.add_text(&text),
            ChatEvent::ToolCall { call } if call.state == ToolState::Running => {
                let (turn, activity) = (reply.turn, call.activity.key);
                self.send_later(QUIET_WORK, Input::StillWorking { turn, activity });
            }
            ChatEvent::ToolCall { call } => self.settle_approval(&call.id),
            ChatEvent::ApprovalNeeded { request } => {
                reply.approvals.insert(request.call_id.clone());
                reply.add_line(APPROVAL_LINE);
                let turn = reply.turn;
                self.show(ConversationEvent::ApprovalNeeded { request });
                self.hear(Message::ApprovalNeeded { turn });
            }
            ChatEvent::ApprovalWithdrawn { call_id } => {
                self.settle_approval(&call_id);
                self.show(ConversationEvent::ApprovalWithdrawn { call_id });
            }
            ChatEvent::Finished { .. } | ChatEvent::Stopped { .. } => reply.end_text(),
            ChatEvent::Failed { error, .. } => {
                tracing::warn!("a spoken reply failed: {error:?}");
                reply.fail(FAILED_LINE);
            }
            _ => {}
        }
        self.speak_next();
    }

    /// The approval `call_id`, answered or withdrawn; once none waits, the reply goes on.
    fn settle_approval(&mut self, call_id: &str) {
        let Some(reply) = &mut self.reply else { return };
        if reply.approvals.remove(call_id) && reply.approvals.is_empty() {
            reply.has_sounded = false;
            let turn = reply.turn;
            self.hear(Message::ApprovalSettled { turn });
        }
    }

    fn say_work(&mut self, activity: &str) {
        if let Some(reply) = &mut self.reply
            && reply.is_silent()
        {
            reply.add_line(choose_work_line(activity));
            self.speak_next();
        }
    }

    /// Stops the reply; what was heard of it is all the chat keeps.
    fn cut_reply(&mut self) {
        let Some(reply) = self.drop_reply() else { return };
        // A reply that failed says so in the chat, whole.
        let Some(id) = reply.id.filter(|_| !reply.has_failed) else {
            return;
        };
        let (backend, writing, place) = (self.backend.clone(), self.writing.take(), self.place.clone());
        self.writing = Some(tokio::spawn(async move {
            let place = wait_for_place(writing, place).await;
            if let Some(chat) = &place.session_id
                && let Err(error) = backend.cut_reply(chat, &id, reply.heard).await
            {
                tracing::error!("an interrupted reply kept its unheard end: {error:?}");
            }
            place
        }));
    }

    /// Nothing more of `reply` is said: the chat is told, and its times are logged.
    fn close_reply(&self, reply: &SpokenReply) {
        reply.times.log(reply.turn);
        if let Some(reply_id) = reply.id.clone() {
            self.show(ConversationEvent::ReplyEnded { reply_id });
        }
    }

    /// Stops the reply, its voice and its sound at once.
    fn drop_reply(&mut self) -> Option<SpokenReply> {
        let reply = self.reply.take()?;
        self.close_reply(&reply);
        reply.cancel.cancel();
        self.audio.clear();
        self.resume();
        Some(reply)
    }

    // ── The voice ──

    /// Has the next sentence spoken: one plays, one is ready behind it, and none is made while a sound is checked.
    fn speak_next(&mut self) {
        if self.is_paused {
            return;
        }
        let Some(reply) = &mut self.reply else { return };
        let Some(sentence) = reply.take_next() else {
            self.show_heard();
            return self.end_reply_if_heard();
        };
        let turn = reply.turn;
        let (cancel, inputs) = (reply.cancel.clone(), self.inputs.clone());
        if let Some(reply_id) = reply.take_first_wait(&sentence) {
            self.show(ConversationEvent::VoiceAwaited { reply_id });
        }
        let (speech, voice) = (self.backend.inner.speech.clone(), Arc::clone(&self.voice));
        tokio::spawn(async move {
            let speaking = speech.speak_sentence(&voice, &sentence.spoken);
            // Dropping the request is what stops a voice model.
            let sound = tokio::select! {
                sound = speaking => sound,
                () = cancel.cancelled() => return,
            };
            let _ = inputs.send(Input::Spoken { turn, sentence, sound });
        });
    }

    fn take_sound(&mut self, sentence: Sentence, sound: roci_core::Result<SpokenChunk>) {
        if sound.is_ok() && self.voice.has_changed() && !std::mem::replace(&mut self.has_told_change, true) {
            self.show(ConversationEvent::VoiceChanged);
        }
        let clip = self.clips + 1;
        let played = sound.and_then(|sound| {
            self.audio.play(clip, sound.samples.clone(), sound.rate)?;
            Ok(sound)
        });
        let Some(reply) = &mut self.reply else { return };
        match played {
            Ok(sound) => {
                self.clips = clip;
                reply.add_clip(clip, sentence, &sound);
            }
            Err(error) => {
                tracing::error!("a sentence wasn't spoken, only shown: {error}");
                reply.show_only(sentence);
            }
        }
        self.speak_next();
    }

    fn end_clip(&mut self, clip: u64) {
        let Some(reply) = &mut self.reply else { return };
        if reply.end_clip(clip) {
            self.note_sounded();
            self.show_heard();
            self.speak_next();
        }
    }

    /// The whole reply has been heard, or had nothing to say.
    fn end_reply_if_heard(&mut self) {
        if let Some(reply) = self.reply.take_if(|reply| reply.is_heard()) {
            self.close_reply(&reply);
            self.hear(Message::ReplyEnded {
                turn: reply.turn,
                asks: reply.asks(),
            });
        }
    }

    // ── The clock ──

    /// Each stretch of microphone sound: how far the voice has come, and how loud whoever speaks is.
    fn follow_sound(&mut self, pcm: &[f32]) {
        self.mic.extend_from_slice(pcm);
        let extra = self.mic.len().saturating_sub(WINDOW_SAMPLES);
        self.mic.drain(..extra);
        let playhead = self.audio.get_playhead().filter(|_| !self.is_paused);
        if let (Some(reply), Some(playhead)) = (&mut self.reply, playhead)
            && reply.follow(playhead)
        {
            self.note_sounded();
            self.show_heard();
        }
        self.show_levels(playhead);
    }

    fn show_levels(&mut self, playhead: Option<Playhead>) {
        let played = self
            .reply
            .as_ref()
            .zip(playhead)
            .and_then(|(reply, at)| reply.find_sound(at));
        let [low, middle, high] = self.meter.measure_bands(played.unwrap_or(&self.mic));
        self.levels.send_replace(Some(DictationLevels {
            id: self.id.clone(),
            low,
            middle,
            high,
        }));
    }

    /// The reply's own first sound: from here the question is closed.
    fn note_sounded(&mut self) {
        let Some(reply) = &mut self.reply else { return };
        if reply.is_sounding() && !std::mem::replace(&mut reply.has_sounded, true) {
            reply.times.sounded.get_or_insert_with(Instant::now);
            let turn = reply.turn;
            self.hear(Message::ReplySounded { turn });
        }
    }

    fn show_heard(&mut self) {
        let Some(reply) = &mut self.reply else { return };
        if let (Some(text), Some(reply_id)) = (reply.take_newly_heard(), reply.id.clone()) {
            self.show(ConversationEvent::ReplyHeard { reply_id, text });
        }
    }
}

/// One question on its way to the chat model.
struct Question {
    backend: Backend,
    place: Place,
    input: ChatInput,
    turn: u64,
    cancel: CancelToken,
    inputs: mpsc::UnboundedSender<Input>,
}

impl Question {
    /// Asks once the turn before is saved, and passes the reply on until it is saved too. Always asked, so no words are lost.
    async fn ask_after(mut self, before: Option<JoinHandle<Place>>) -> Place {
        let mut place = wait_for_place(before, self.place.clone()).await;
        self.input.session_id.clone_from(&place.session_id);
        if let Some(turn) = &mut self.input.voice {
            turn.goes_on &= place.has_question;
        }
        let text = self.input.text.clone();
        let mut stream = match self.backend.stream_chat(self.input).await {
            Ok(stream) => stream,
            Err(error) => {
                let event = Box::new(ChatEvent::Failed { error, message: None });
                let _ = self.inputs.send(Input::Reply { turn: self.turn, event });
                return place;
            }
        };
        place = Place {
            session_id: Some(stream.session_id()),
            has_question: true,
        };
        let question = Posted {
            question_id: stream.question_id(),
            reply_id: stream.reply_id(),
            text,
        };
        let _ = self.inputs.send(Input::Posted {
            turn: self.turn,
            place: place.clone(),
            question,
        });
        let stopping = {
            let (cancel, reply) = (self.cancel.clone(), stream.get_cancel_token());
            tokio::spawn(async move {
                cancel.cancelled().await;
                reply.cancel();
            })
        };
        while let Some(event) = stream.next_event().await {
            let event = Box::new(event);
            let _ = self.inputs.send(Input::Reply { turn: self.turn, event });
        }
        stopping.abort();
        place
    }
}

/// Where the chat stands once the task before is done; `known` when it never told.
async fn wait_for_place(before: Option<JoinHandle<Place>>, known: Place) -> Place {
    match before {
        Some(before) => before.await.unwrap_or(known),
        None => known,
    }
}
