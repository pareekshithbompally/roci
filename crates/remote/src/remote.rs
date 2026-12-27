//! `Remote`: the backend of the computer this device is paired with.

use std::future::pending;
use std::path::Path;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use roci_core::transcription::dictation_session::OutsideStream;
use roci_link::{Client, ClientConfig, DeviceKey, Error, LinkState, Payload, PublicKey, Refusal, Subscription};
use roci_wire::*;
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::sync::{Mutex, watch};
use tokio::time::sleep;

use crate::calls;
use crate::computer_speech::open_computer_speech;
use crate::conversation::{RemoteConversation, RemoteConversationStart};
use crate::delivery::deliver_dictations;
use crate::error::{convert_error, make_error};
use crate::files::{receive_file, send_file};
use crate::saved::{Saved, follow_computer};
use crate::speech::{DeviceSpeech, find_missing_microphone};
use crate::streams::{RemoteChatStream, RemoteEventStream};

/// How long the computer has to answer before a saved item does, while there is no connection.
const SAVED_AFTER: Duration = Duration::from_secs(2);

/// Who this device is and which computer it is paired with.
#[derive(Clone, uniffi::Record)]
pub struct RemoteConfig {
    /// This device's private key, from its secure storage.
    pub device_key: Vec<u8>,
    pub computer_key: String,
    /// Where the computer can be reached, the closest network first.
    pub addresses: Vec<String>,
    /// The folder what is saved for while the computer can't be reached goes in, made and protected by the app.
    pub saved_folder: String,
    /// This device's own dictations, sent to the computer whenever it is connected.
    pub speech: Option<Arc<DeviceSpeech>>,
}

/// How this device stands with the computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum RemoteState {
    Connecting,
    Connected,
    /// It doesn't answer; the device keeps trying.
    Unreachable,
    /// The computer removed this device: pair again.
    Unpaired,
    /// This app must be updated to work with the computer's.
    DeviceOutdated,
    /// The computer's app must be updated.
    ComputerOutdated,
}

impl From<LinkState> for RemoteState {
    fn from(state: LinkState) -> Self {
        match state {
            LinkState::Connecting => Self::Connecting,
            LinkState::Connected => Self::Connected,
            LinkState::Unreachable => Self::Unreachable,
            LinkState::Refused(Refusal::DeviceOutdated) => Self::DeviceOutdated,
            LinkState::Refused(Refusal::HostOutdated) => Self::ComputerOutdated,
            LinkState::Refused(_) => Self::Unpaired,
        }
    }
}

/// How the connection stands, the newest only.
#[derive(uniffi::Object)]
pub struct RemoteStateStream {
    state: Mutex<watch::Receiver<LinkState>>,
}

#[uniffi::export(async_runtime = "tokio")]
impl RemoteStateStream {
    /// The state now, then each change; nil once the connection was let go.
    pub async fn next(&self) -> Option<RemoteState> {
        let mut state = self.state.lock().await;
        state.changed().await.ok()?;
        let now = *state.borrow_and_update();
        Some(now.into())
    }
}

/// The paired computer's backend. Letting go of it disconnects.
#[derive(uniffi::Object)]
pub struct Remote {
    client: Client,
    /// The computer's public key, as text.
    computer: String,
    /// Another computer's turn came: this one is never connected to again.
    is_left: AtomicBool,
    saved: Saved,
    speech: Option<Arc<DeviceSpeech>>,
}

impl Remote {
    /// The computer's answer; a saved one while the computer can't give it.
    async fn call<T: DeserializeOwned>(&self, method: &str, arguments: &impl Serialize) -> Result<T, ApiError> {
        let arguments = write_value(arguments)?;
        let asked = arguments.value.clone();
        let mut answer = pin!(self.client.call(method, arguments));
        let answered = tokio::select! {
            answered = &mut answer => Some(answered),
            () = self.wait_unconnected() => None,
        };
        if answered.as_ref().is_none_or(is_out_of_reach)
            && let Some(saved) = self.saved.find_answer(method, &asked).await
        {
            return read_value(saved.into());
        }
        let answered = match answered {
            Some(answered) => answered,
            None => answer.await,
        };
        read_value(answered.map_err(convert_error)?)
    }

    /// The computer's answer alone.
    pub(crate) async fn ask<T: DeserializeOwned>(
        &self,
        method: &str,
        arguments: &impl Serialize,
    ) -> Result<T, ApiError> {
        let answer = self.client.call(method, write_value(arguments)?).await;
        read_value(answer.map_err(convert_error)?)
    }

    pub(crate) fn speech(&self) -> Option<&DeviceSpeech> {
        self.speech.as_deref()
    }

    pub(crate) fn saved(&self) -> &Saved {
        &self.saved
    }

    pub(crate) fn is_left(&self) -> bool {
        self.is_left.load(Ordering::SeqCst)
    }

    /// Removes what was saved, for a computer that removed this device.
    pub(crate) async fn erase_saved(&self) {
        self.saved.erase(self.speech()).await;
    }

    /// Asks the computer to write a dictation; refused at once while there is no connection.
    async fn open_writing(&self) -> roci_core::Result<OutsideStream> {
        if *self.client.subscribe_state().borrow() != LinkState::Connected {
            return Err(roci_core::Error::Unavailable("the computer can't be reached".into()));
        }
        let computer = self.subscribe(stream_calls::TRANSCRIBE_SPEECH, &()).await;
        let computer = computer.map_err(|error| roci_core::Error::Unavailable(error.to_string()))?;
        open_computer_speech(computer).await
    }

    /// Ends when a call has waited long enough and there is still no connection.
    async fn wait_unconnected(&self) {
        sleep(SAVED_AFTER).await;
        if *self.client.subscribe_state().borrow() == LinkState::Connected {
            pending::<()>().await;
        }
    }

    pub(crate) async fn send_piece(&self, piece: &FilePiece, bytes: Vec<u8>) -> Result<String, ApiError> {
        let value = write_value(piece)?.value;
        let answer = self
            .client
            .call(stream_calls::SEND_FILE_PIECE, Payload { value, bytes })
            .await;
        read_value(answer.map_err(convert_error)?)
    }

    async fn subscribe(&self, method: &str, arguments: &impl Serialize) -> Result<Subscription, ApiError> {
        let subscription = self.client.subscribe(method, write_value(arguments)?).await;
        subscription.map_err(convert_error)
    }
}

/// The computer couldn't be asked. One that unpaired this device could: nothing saved is shown for it.
fn is_out_of_reach(answer: &Result<Payload, Error>) -> bool {
    match answer {
        Err(Error::Unreachable | Error::Connection(_)) => true,
        Err(Error::Refused(refusal)) => matches!(refusal, Refusal::DeviceOutdated | Refusal::HostOutdated),
        _ => false,
    }
}

pub(crate) fn write_value(value: &impl Serialize) -> Result<Payload, ApiError> {
    let value = serde_json::to_value(value).map_err(|error| make_error("internal", error))?;
    Ok(value.into())
}

/// An answer this app can't read comes from a computer with another version.
pub(crate) fn read_value<T: DeserializeOwned>(payload: Payload) -> Result<T, ApiError> {
    serde_json::from_value(payload.value).map_err(|error| make_error("unreadable_answer", error))
}

#[uniffi::export(async_runtime = "tokio")]
impl Remote {
    /// Starts connecting, and stays connected while it is held.
    #[uniffi::constructor]
    pub async fn connect(config: RemoteConfig) -> Result<Arc<Self>, ApiError> {
        let link = ClientConfig {
            key: DeviceKey::read_bytes(&config.device_key).map_err(convert_error)?,
            host_key: PublicKey::read_text(&config.computer_key).map_err(convert_error)?,
            addresses: config.addresses,
        };
        let client = Client::start(link).map_err(convert_error)?;
        let state = client.subscribe_state();
        let remote = Arc::new(Self {
            client,
            computer: config.computer_key.clone(),
            is_left: AtomicBool::new(false),
            saved: Saved::new(config.saved_folder.into()),
            speech: config.speech.clone(),
        });
        if let Some(speech) = config.speech {
            remote.saved.restore_vocabulary(&speech).await;
            let delivery = deliver_dictations(Arc::downgrade(&remote), config.computer_key, speech, state.clone());
            tokio::spawn(delivery);
        }
        tokio::spawn(follow_computer(Arc::downgrade(&remote), state));
        Ok(remote)
    }

    /// Ends this computer's turn, before another is connected to: nothing more is sent to it, saved from it or shared
    /// with it, and what still waits for it stays its own. What is saved stays.
    pub async fn leave(&self) -> Result<(), ApiError> {
        self.is_left.store(true, Ordering::SeqCst);
        self.client.rest();
        self.saved.close(self.speech()).await;
        match &self.speech {
            Some(speech) => speech.mark_waiting(self.computer.clone()).await,
            None => Ok(()),
        }
    }

    /// Asks the computer where it can be reached now; the next connection looks there first. Returns all to keep.
    pub async fn refresh_reach(&self) -> Result<ComputerReach, ApiError> {
        let reach: ComputerReach = self.ask(stream_calls::GET_REACH, &()).await?;
        Ok(ComputerReach {
            addresses: self.client.learn_addresses(reach.addresses),
            ..reach
        })
    }

    /// The connection there is goes through Tailscale, not over the computer's own network.
    pub fn is_connected_away(&self) -> bool {
        self.client.connected_address().is_some_and(is_tailscale_address)
    }

    /// Reaches the computer through Tailscale once, beside the connection there is: proof that it works away from home.
    pub async fn check_away(&self) -> Result<(), ApiError> {
        let reached = self
            .client
            .try_address(|address| is_tailscale_address(address.to_owned()))
            .await;
        reached.map_err(convert_error)
    }

    /// The app came back or the network changed: check the connection now.
    pub fn wake(&self) {
        if !self.is_left() {
            self.client.wake();
        }
    }

    /// The app stays running in the background, for the microphone: no connection is held until `wake`.
    pub fn rest(&self) {
        self.client.rest();
    }

    pub fn subscribe_state(&self) -> Arc<RemoteStateStream> {
        let mut state = self.client.subscribe_state();
        state.mark_changed();
        Arc::new(RemoteStateStream {
            state: Mutex::new(state),
        })
    }

    /// Every event of the computer's backend from now on; it ends with the connection.
    pub async fn subscribe_events(&self) -> Result<Arc<RemoteEventStream>, ApiError> {
        let events = self.subscribe(stream_calls::SUBSCRIBE_EVENTS, &()).await?;
        // The computer says first that it is listening.
        events.next_event().await.map_err(convert_error)?;
        Ok(Arc::new(RemoteEventStream::new(events)))
    }

    /// Sends a question, its files first, and streams the reply.
    pub async fn stream_chat(&self, mut input: ChatInput) -> Result<Arc<RemoteChatStream>, ApiError> {
        for attachment in &mut input.attachments {
            attachment.path = send_file(self, Path::new(&attachment.path), &attachment.filename).await?;
        }
        RemoteChatStream::open(self.subscribe(stream_calls::STREAM_CHAT, &input).await?).await
    }

    /// Answers the chat's last question again in place, and streams the reply.
    pub async fn retry_reply(
        &self,
        session_id: String,
        reasoning_effort: ReasoningEffort,
    ) -> Result<Arc<RemoteChatStream>, ApiError> {
        let input = RetryInput {
            session_id,
            reasoning_effort,
        };
        RemoteChatStream::open(self.subscribe(stream_calls::RETRY_REPLY, &input).await?).await
    }

    /// The reply being written in a chat, from here on, with what it has so far; nil when there is none.
    pub async fn join_reply(&self, session_id: String) -> Result<Option<Arc<RemoteChatStream>>, ApiError> {
        RemoteChatStream::join(self.subscribe(stream_calls::JOIN_REPLY, &session_id).await?).await
    }

    /// Opens a voice conversation the computer runs, once the microphone may be used: `audio` is its ears and voice.
    pub async fn start_conversation(
        &self,
        input: ConversationInput,
        audio: Arc<dyn DuplexAudio>,
    ) -> Result<RemoteConversationStart, ApiError> {
        if let Some((kind, state)) = find_missing_microphone() {
            return Ok(RemoteConversationStart::MissingPermission { kind, state });
        }
        let computer = self.subscribe(stream_calls::CONVERSE, &input).await?;
        let conversation = RemoteConversation::open(computer, audio, self.speech.as_deref()).await?;
        Ok(RemoteConversationStart::Started { conversation })
    }

    /// Starts a dictation the computer writes; this device's own model does whenever the computer can't.
    pub async fn start_dictation(self: Arc<Self>) -> Result<DictationStart, ApiError> {
        let speech = self.speech.clone();
        let speech = speech.ok_or_else(|| make_error("unavailable", "this device doesn't dictate"))?;
        let writing = async move { self.open_writing().await };
        speech.start_written(Some(Box::pin(writing))).await
    }

    /// Copies the kept file at app path `path` to `destination` on this device.
    pub async fn fetch_file(&self, path: String, destination: String) -> Result<(), ApiError> {
        let pieces = self.subscribe(stream_calls::FETCH_FILE, &FileRequest { path }).await?;
        receive_file(&pieces, Path::new(&destination)).await
    }

    /// A file an artifact's page loads, by its name.
    pub async fn fetch_runtime_file(&self, name: String) -> Result<Vec<u8>, ApiError> {
        let pieces = self.subscribe(stream_calls::FETCH_RUNTIME_FILE, &name).await?;
        let mut file = Vec::new();
        while let Some(piece) = pieces.next_event().await.map_err(convert_error)? {
            file.extend(piece.bytes);
        }
        Ok(file)
    }
}

macro_rules! make_calls {
    ($($(#[$doc:meta])* $kind:ident $name:ident($($argument:ident: $type:ty),*) -> $answer:ty;)*) => {
        #[uniffi::export(async_runtime = "tokio")]
        impl Remote {
            $(
                $(#[$doc])*
                pub async fn $name(&self, $($argument: $type),*) -> Result<$answer, ApiError> {
                    self.call(calls::$name::NAME, &calls::$name::Arguments { $($argument),* }).await
                }
            )*
        }
    };
}

roci_wire::with_calls!(make_calls);
