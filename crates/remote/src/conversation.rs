//! A voice conversation the computer runs, heard and spoken through this device (docs/adr/0048).

use std::sync::Arc;
use std::time::Duration;

use roci_core::conversation::{ConversationHold, hold_for_conversation};
use roci_core::speech::duplex::{DuplexAudio as _, DuplexListener};
use roci_core::transcription::dictation_session;
use roci_link::{Error, Payload, Subscription};
use roci_wire::*;
use tokio::sync::{Mutex, mpsc, watch};
use tokio::task::spawn_blocking;
use tokio::time::timeout;

use crate::error::{convert_core_error, convert_error, make_error};
use crate::remote::{read_value, write_value};
use crate::speech::{DeviceLevelsStream, DeviceSpeech};

/// How long the computer has to save what was heard and say that it is over.
const ENDING_LIMIT: Duration = Duration::from_secs(5);

/// What starting a conversation came to.
#[derive(uniffi::Enum)]
pub enum RemoteConversationStart {
    Started {
        conversation: Arc<RemoteConversation>,
    },
    MissingPermission {
        kind: PermissionKind,
        state: PermissionState,
    },
}

/// An open conversation. Letting go of it ends it.
#[derive(uniffi::Object)]
pub struct RemoteConversation {
    id: String,
    audio: Arc<DuplexAudioAdapter>,
    events: Mutex<mpsc::UnboundedReceiver<ConversationEvent>>,
    levels: Arc<DeviceLevelsStream>,
    reports: mpsc::UnboundedSender<Report>,
}

/// What this device tells the task that owns the conversation.
enum Report {
    Heard(Vec<f32>),
    ClipEnded(u64),
    Failed(String),
    /// The user has ended it.
    End,
}

struct Listener(mpsc::UnboundedSender<Report>);

impl DuplexListener for Listener {
    fn hear(&self, pcm: Vec<f32>) {
        let _ = self.0.send(Report::Heard(pcm));
    }

    fn end_clip(&self, clip: u64) {
        let _ = self.0.send(Report::ClipEnded(clip));
    }

    fn fail(&self, message: String) {
        let _ = self.0.send(Report::Failed(message));
    }
}

impl RemoteConversation {
    /// Opens this device's microphone and speaker once the computer took the conversation.
    pub(crate) async fn open(
        computer: Subscription,
        audio: Arc<dyn DuplexAudio>,
        speech: Option<&DeviceSpeech>,
    ) -> Result<Arc<Self>, ApiError> {
        let first = computer.next_event().await.map_err(convert_error)?;
        let first = first.ok_or_else(|| make_error("internal", "the conversation never started"))?;
        let ConversationMessage::Started { id } = read_value(first)? else {
            return Err(make_error(
                "unreadable_answer",
                "the conversation didn't say it started",
            ));
        };
        if let Some(speech) = speech {
            speech.make_way();
        }
        let hold = hold_for_conversation().map_err(convert_core_error)?;
        let audio = Arc::new(DuplexAudioAdapter(audio));
        let (reports, reported) = mpsc::unbounded_channel();
        let (opening, listener) = (audio.clone(), Arc::new(Listener(reports.clone())));
        let opened = spawn_blocking(move || opening.open(listener)).await;
        opened
            .map_err(roci_core::Error::from)
            .and_then(|opened| opened)
            .map_err(convert_core_error)?;

        let (events, received) = mpsc::unbounded_channel();
        let (levels, shown) = watch::channel(None);
        let call = Call {
            computer,
            audio: audio.clone(),
            reports: reported,
            events,
            levels,
            clip: Vec::new(),
        };
        tokio::spawn(call.run(hold));
        Ok(Arc::new(Self {
            id,
            audio,
            events: Mutex::new(received),
            levels: Arc::new(DeviceLevelsStream::new(shown)),
            reports,
        }))
    }
}

impl Drop for RemoteConversation {
    fn drop(&mut self) {
        self.end();
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl RemoteConversation {
    /// What its messages are marked with in the chat.
    pub fn id(&self) -> String {
        self.id.clone()
    }

    /// The next event; nil after `Ended`.
    pub async fn next(&self) -> Option<ConversationEvent> {
        self.events.lock().await.recv().await
    }

    /// How loud whoever is speaking is, newest only.
    pub fn levels(&self) -> Arc<DeviceLevelsStream> {
        self.levels.clone()
    }

    /// Acts here at once: the computer hears silence.
    pub fn set_muted(&self, muted: bool) {
        self.audio.set_muted(muted);
    }

    /// Closes the microphone and the speaker; once the computer has saved what was heard, `Ended` arrives.
    pub fn end(&self) {
        // Nobody listens once it has ended.
        let _ = self.reports.send(Report::End);
    }
}

/// Why a conversation is over.
enum Ending {
    /// The computer ended it.
    Told(Option<ApiError>),
    /// This device does: its user left, or its sound failed.
    Leaving(Option<ApiError>),
    Lost,
}

/// The conversation as its one task holds it.
struct Call {
    computer: Subscription,
    audio: Arc<DuplexAudioAdapter>,
    reports: mpsc::UnboundedReceiver<Report>,
    events: mpsc::UnboundedSender<ConversationEvent>,
    levels: watch::Sender<Option<dictation_session::DictationLevels>>,
    /// The parts of the clip still arriving.
    clip: Vec<f32>,
}

impl Call {
    async fn run(mut self, hold: ConversationHold) {
        let ending = self.follow().await;
        let audio = self.audio.clone();
        if let Err(error) = spawn_blocking(move || audio.close()).await {
            tracing::error!("the conversation's sound didn't close: {error}");
        }
        drop(hold);
        let error = match ending {
            Ending::Told(error) => error,
            Ending::Leaving(error) => {
                self.computer.cancel();
                let told = timeout(ENDING_LIMIT, self.wait_saved()).await;
                error.or(told.ok().flatten())
            }
            Ending::Lost => Some(make_error("voice_ended", "the connection was lost")),
        };
        let _ = self.events.send(ConversationEvent::Ended { error });
    }

    /// Passes everything on, both ways, until it is over.
    async fn follow(&mut self) -> Ending {
        loop {
            let ending = tokio::select! {
                told = self.computer.next_event() => self.take_told(told),
                Some(report) = self.reports.recv() => self.pass_on(report).await,
            };
            if let Some(ending) = ending {
                return ending;
            }
        }
    }

    fn take_told(&mut self, told: Result<Option<Payload>, Error>) -> Option<Ending> {
        let Ok(Some(Payload { value, bytes })) = told else {
            return Some(Ending::Lost);
        };
        // One this app doesn't know comes from a newer computer.
        match serde_json::from_value(value).ok()? {
            ConversationMessage::Event {
                event: ConversationEvent::Ended { error },
            } => return Some(Ending::Told(error)),
            ConversationMessage::Event { event } => drop(self.events.send(event)),
            ConversationMessage::Levels { levels } => drop(self.levels.send_replace(Some(levels.into()))),
            ConversationMessage::Play { clip, rate, is_last } => return self.play_part(clip, rate, is_last, &bytes),
            ConversationMessage::Pause => self.audio.pause(),
            ConversationMessage::Resume => self.audio.resume(),
            ConversationMessage::Clear => {
                self.clip.clear();
                self.audio.clear();
            }
            ConversationMessage::Started { .. } => {}
        }
        None
    }

    fn play_part(&mut self, clip: u64, rate: u32, is_last: bool, sound: &[u8]) -> Option<Ending> {
        self.clip.extend(decode_pcm(sound));
        if !is_last {
            return None;
        }
        let samples = std::mem::take(&mut self.clip);
        let failed = self.audio.play(clip, samples, rate).err()?;
        Some(Ending::Leaving(Some(convert_core_error(failed))))
    }

    async fn pass_on(&mut self, report: Report) -> Option<Ending> {
        let (message, bytes) = match report {
            Report::Heard(pcm) => {
                let playhead = self.audio.get_playhead().map(Into::into);
                (DeviceMessage::Heard { playhead }, encode_pcm(&pcm))
            }
            Report::ClipEnded(clip) => (DeviceMessage::ClipEnded { clip }, Vec::new()),
            Report::Failed(message) => return Some(Ending::Leaving(Some(make_error("voice_ended", message)))),
            Report::End => return Some(Ending::Leaving(None)),
        };
        let Payload { value, .. } = write_value(&message).ok()?;
        let sent = self.computer.send_input(Payload { value, bytes }).await;
        sent.is_err().then_some(Ending::Lost)
    }

    /// Passes on the last events, up to the computer's own end; why it ended, when it says.
    async fn wait_saved(&self) -> Option<ApiError> {
        while let Ok(Some(told)) = self.computer.next_event().await {
            match read_value(told) {
                Ok(ConversationMessage::Event {
                    event: ConversationEvent::Ended { error },
                }) => return error,
                Ok(ConversationMessage::Event { event }) => drop(self.events.send(event)),
                _ => {}
            }
        }
        None
    }
}
