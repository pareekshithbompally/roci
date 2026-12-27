//! This computer as a host for paired devices: `Backend`'s own methods, answered over `link`.

use std::io::Cursor;
use std::net::{Ipv6Addr, SocketAddr};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Weak};

use futures::future::{BoxFuture, ready};
use futures::stream::BoxStream;
use futures::{FutureExt, StreamExt, stream};
use roci_api::{DeviceConversation, DevicePiece};
use roci_core::settings::pairing::{PairedDevice as SavedDevice, PairingChange};
use roci_link::{
    CODE_LIFE, DeviceKey, Devices, Failure, Host, HostConfig, PairedDevice as NewDevice, Payload, PublicKey, Refusal,
    Reply, ReplyStream, Request, Service,
};
use roci_wire::*;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::fs::{self, File, OpenOptions};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeekExt, AsyncWriteExt, SeekFrom};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::{Mutex, watch};

use crate::{Backend, PairingNetwork};

/// Where files sent with a question wait until the chat copies them in, under the app's folder.
const RECEIVED: &str = "cache/received";
/// The only folder whose files a device may fetch.
const KEPT_FILES: &str = "assets";

/// A device paired with this computer.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PairedDevice {
    pub id: String,
    pub name: String,
    pub paired_at: i64,
    pub last_seen_at: i64,
}

/// A pairing link to show as a QR code, and when it stops working (Unix milliseconds).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PairingInvite {
    pub link: String,
    pub expires_at: i64,
}

/// This computer listening for its paired devices. Letting go of it closes every connection.
#[derive(uniffi::Object)]
pub struct PairingHost {
    host: Host,
    backend: Weak<Backend>,
    network: Arc<dyn PairingNetwork>,
    connected: Mutex<watch::Receiver<Vec<PublicKey>>>,
}

#[uniffi::export(async_runtime = "tokio")]
impl PairingHost {
    /// A new invite, for the app's own `scheme`. It works once, while it lasts; the one before it stops working.
    pub fn make_invite(&self, scheme: String) -> Result<PairingInvite, ApiError> {
        let reach = read_reach(&*self.network, self.host.address().port());
        let invite = self.host.make_invite(reach.addresses).map_err(convert_link_error)?;
        Ok(PairingInvite {
            link: invite.write_link(&scheme).map_err(convert_link_error)?,
            expires_at: roci_core::now_ms() + CODE_LIFE.as_millis() as i64,
        })
    }

    /// The code left the screen.
    pub fn cancel_invite(&self) {
        self.host.cancel_invite();
    }

    /// Unpairs a device and ends its connection.
    pub async fn remove_device(&self, id: String) -> Result<(), ApiError> {
        let key = PublicKey::read_text(&id).map_err(convert_link_error)?;
        let backend = self
            .backend
            .upgrade()
            .ok_or_else(|| make_error("internal", "the backend is gone"))?;
        backend.inner.update_pairing(PairingChange::RemoveDevice { id }).await?;
        self.host.disconnect(&key);
        Ok(())
    }

    /// This computer's networks changed: its paired devices ask where it can be reached now.
    pub fn report_reach_changed(&self) {
        if let Some(backend) = self.backend.upgrade() {
            backend.inner.report_reach_changed();
        }
    }

    /// The ids of the devices connected now, on each change; nil once it stopped listening.
    pub async fn next_connected(&self) -> Option<Vec<String>> {
        let mut connected = self.connected.lock().await;
        connected.changed().await.ok()?;
        Some(
            connected
                .borrow_and_update()
                .iter()
                .map(PublicKey::write_text)
                .collect(),
        )
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl Backend {
    /// The devices paired with this computer.
    pub async fn list_paired_devices(&self) -> Result<Vec<PairedDevice>, ApiError> {
        let devices = self.inner.get_pairing().await?.devices;
        Ok(devices
            .into_iter()
            .map(|device| PairedDevice {
                id: device.id,
                name: device.name,
                paired_at: device.paired_at,
                last_seen_at: device.last_seen_at,
            })
            .collect())
    }

    /// Whether this computer stays awake for its paired devices while plugged in.
    pub async fn get_keep_awake(&self) -> Result<bool, ApiError> {
        Ok(self.inner.get_pairing().await?.keep_awake)
    }

    pub async fn set_keep_awake(&self, on: bool) -> Result<(), ApiError> {
        Ok(self.inner.update_pairing(PairingChange::SetKeepAwake { on }).await?)
    }

    /// Listens for paired devices, which find this computer through `network`.
    pub async fn start_pairing_host(
        self: Arc<Self>,
        network: Arc<dyn PairingNetwork>,
    ) -> Result<Arc<PairingHost>, ApiError> {
        let key = self.load_pairing_key().await?;
        self.open_host(key, network).await
    }
}

impl Backend {
    /// Listens on the port paired devices know, or a new one when it is taken.
    async fn open_host(
        self: Arc<Self>,
        key: DeviceKey,
        network: Arc<dyn PairingNetwork>,
    ) -> Result<Arc<PairingHost>, ApiError> {
        // What a device sent for a question that never came.
        let _ = fs::remove_dir_all(self.inner.resolve_file(RECEIVED.into())).await;
        let port = self.inner.get_pairing().await?.port;
        let host = match self.listen(&key, &network, port.unwrap_or(0)).await {
            Err(_) if port.is_some() => self.listen(&key, &network, 0).await?,
            started => started?,
        };
        let listening = host.address().port();
        if port != Some(listening) {
            self.inner
                .update_pairing(PairingChange::SetPort { port: listening })
                .await?;
        }
        let mut connected = host.subscribe_connected();
        connected.mark_changed();
        Ok(Arc::new(PairingHost {
            host,
            backend: Arc::downgrade(&self),
            network,
            connected: Mutex::new(connected),
        }))
    }

    async fn listen(
        self: &Arc<Self>,
        key: &DeviceKey,
        network: &Arc<dyn PairingNetwork>,
        port: u16,
    ) -> Result<Host, ApiError> {
        let desk = Arc::new(Desk {
            backend: Arc::downgrade(self),
            network: network.clone(),
        });
        let config = HostConfig {
            key: DeviceKey::read_bytes(key.bytes()).map_err(convert_link_error)?,
            name: network.computer_name(),
            // Every network, IPv4 as well: a dual-stack socket.
            listen: SocketAddr::from((Ipv6Addr::UNSPECIFIED, port)),
            devices: desk.clone(),
            service: desk,
        };
        Host::start(config).await.map_err(convert_link_error)
    }

    /// This computer's key, made the first time.
    async fn load_pairing_key(&self) -> Result<DeviceKey, ApiError> {
        if let Some(text) = self.inner.read_pairing_key().await? {
            return DeviceKey::read_text(&text).map_err(convert_link_error);
        }
        let key = DeviceKey::generate().map_err(convert_link_error)?;
        self.inner.save_pairing_key(&key.write_text()).await?;
        Ok(key)
    }
}

/// Answers paired devices from the backend, for as long as the app holds it.
struct Desk {
    backend: Weak<Backend>,
    network: Arc<dyn PairingNetwork>,
}

/// Where this computer can be reached now, listening on `port`.
fn read_reach(network: &dyn PairingNetwork, port: u16) -> ComputerReach {
    let reach = network.read_reach();
    ComputerReach {
        addresses: reach.addresses.iter().map(|host| format!("{host}:{port}")).collect(),
        ..reach
    }
}

impl Devices for Desk {
    fn is_paired<'a>(&'a self, key: &'a PublicKey) -> BoxFuture<'a, Result<bool, Refusal>> {
        async {
            let backend = self.backend.upgrade().ok_or(Refusal::Failed)?;
            let id = key.write_text();
            let pairing = backend.inner.get_pairing().await.map_err(|_| Refusal::Failed)?;
            let paired = pairing.devices.iter().any(|device| device.id == id);
            if paired {
                let at = roci_core::now_ms();
                let _ = backend.inner.update_pairing(PairingChange::NoteSeen { id, at }).await;
            }
            Ok(paired)
        }
        .boxed()
    }

    fn add_device(&self, device: NewDevice) -> BoxFuture<'_, bool> {
        async move {
            let Some(backend) = self.backend.upgrade() else {
                return false;
            };
            let now = roci_core::now_ms();
            let device = SavedDevice {
                id: device.key.write_text(),
                name: device.name,
                paired_at: now,
                last_seen_at: now,
            };
            backend
                .inner
                .update_pairing(PairingChange::AddDevice { device })
                .await
                .is_ok()
        }
        .boxed()
    }
}

impl Service for Desk {
    fn answer(&self, request: Request) -> BoxFuture<'static, Result<Reply, Failure>> {
        let (backend, network) = (self.backend.upgrade(), self.network.clone());
        async move {
            let backend = backend.ok_or_else(|| make_error("internal", "the backend is gone"));
            let answer = match backend {
                Ok(backend) => backend.answer_request(request, &*network).await,
                Err(error) => Err(error),
            };
            answer.map_err(|error| Failure(serde_json::to_value(error).unwrap_or(Value::Null)))
        }
        .boxed()
    }
}

/// One table row's call on `Backend`, as its kind says.
macro_rules! run_call {
    (asks $call:expr) => {
        $call.await?
    };
    (tells $call:expr) => {
        $call?
    };
    (reads $call:expr) => {
        $call
    };
}

macro_rules! make_answers {
    ($($(#[$doc:meta])* $kind:ident $name:ident($($argument:ident: $type:ty),*) -> $answer:ty;)*) => {
        impl Backend {
            /// Runs the table's call named `method`.
            #[allow(clippy::let_unit_value, reason = "some of the table's calls answer with nothing")]
            async fn answer_call(&self, method: &str, value: Value) -> Result<Value, ApiError> {
                match method {
                    $(
                        stringify!($name) => {
                            #[derive(serde::Deserialize)]
                            struct Arguments {
                                $($argument: $type),*
                            }
                            let Arguments { $($argument),* } = read_value(value)?;
                            let answer: $answer = run_call!($kind self.$name($($argument),*));
                            write_value(&answer)
                        }
                    )*
                    // A newer app asked for something this one doesn't have.
                    _ => Err(make_error("computer_outdated", format!("no call named {method}"))),
                }
            }
        }
    };
}

roci_wire::with_calls!(make_answers);

impl Backend {
    async fn answer_request(&self, request: Request, network: &dyn PairingNetwork) -> Result<Reply, ApiError> {
        let Request {
            method,
            arguments: Payload { value, bytes },
            inputs,
            ..
        } = request;
        match method.as_str() {
            stream_calls::STREAM_CHAT => {
                let input: ChatInput = read_value(value)?;
                self.check_question(&input)?;
                Ok(Reply::Stream(send_reply(self.inner.stream_chat(input.into()).await?)))
            }
            stream_calls::RETRY_REPLY => {
                let input: RetryInput = read_value(value)?;
                let reply = self.inner.retry_reply(input.session_id, input.reasoning_effort.into());
                Ok(Reply::Stream(send_reply(reply.await?)))
            }
            stream_calls::JOIN_REPLY => {
                let session_id: String = read_value(value)?;
                Ok(Reply::Stream(send_joined_reply(self.inner.join_reply(&session_id))))
            }
            stream_calls::CONVERSE => {
                let input: ConversationInput = read_value(value)?;
                let opened = self.inner.start_device_conversation(input.into(), read_pieces(inputs));
                let conversation = opened.await.map_err(|error| tell_busy(error.into()))?;
                Ok(Reply::Stream(send_conversation(conversation)))
            }
            stream_calls::TRANSCRIBE_SPEECH => {
                let words = self.inner.transcribe_device_speech(read_sound(inputs)).await;
                let words = words.map_err(|error| tell_busy(error.into()))?;
                Ok(Reply::Stream(ReplyStream {
                    events: words.map(|words| make_payload(&WritingMessage::from(words))).boxed(),
                    cancel: None,
                }))
            }
            stream_calls::SUBSCRIBE_EVENTS => Ok(Reply::Stream(self.send_events())),
            stream_calls::FETCH_FILE => self.send_file(read_value(value)?).await,
            stream_calls::FETCH_RUNTIME_FILE => {
                let file = self.inner.get_artifact_runtime_file(read_value(value)?);
                let file = file.ok_or_else(|| make_error("not_found", "no artifact loads that file"))?;
                Ok(Reply::Stream(send_pieces(Cursor::new(file))))
            }
            stream_calls::SEND_FILE_PIECE => self.keep_piece(read_value(value)?, &bytes).await.map(Reply::from),
            stream_calls::GET_REACH => self.get_reach(network).await.map(Reply::from),
            method => self.answer_call(method, value).await.map(Reply::from),
        }
    }

    /// Where a paired device finds this computer from now on.
    async fn get_reach(&self, network: &dyn PairingNetwork) -> Result<Value, ApiError> {
        let port = self.inner.get_pairing().await?.port;
        let port = port.ok_or_else(|| make_error("internal", "nothing is listening"))?;
        write_value(&read_reach(network, port))
    }

    /// A device's question carries only files that device sent, and never a model file from this computer.
    fn check_question(&self, input: &ChatInput) -> Result<(), ApiError> {
        let received = PathBuf::from(self.inner.resolve_file(RECEIVED.into()));
        let sent = input.attachments.iter().all(|attachment| {
            Path::new(&attachment.path)
                .strip_prefix(&received)
                .is_ok_and(is_plain_path)
        });
        if sent && input.model_file.is_none() {
            return Ok(());
        }
        Err(make_error(
            "invalid_input",
            "a question may only carry files its device sent",
        ))
    }

    fn send_events(&self) -> ReplyStream {
        let events = stream::unfold(self.inner.subscribe_events(), |mut events| async move {
            let event = ApiEvent::from(events.next_event().await?);
            Some((make_payload(&event), events))
        });
        ReplyStream {
            // First that it is listening, so the device knows no later event is missed.
            events: stream::iter([Payload::default()]).chain(events).boxed(),
            cancel: None,
        }
    }

    async fn send_file(&self, request: FileRequest) -> Result<Reply, ApiError> {
        let path = Path::new(&request.path);
        if !is_plain_path(path) || !path.starts_with(KEPT_FILES) {
            return Err(make_error("invalid_input", "only a kept file can be fetched"));
        }
        let file = File::open(self.inner.resolve_file(request.path))
            .await
            .map_err(convert_io)?;
        Ok(Reply::Stream(send_pieces(file)))
    }

    /// Writes part of a file a device is sending; answers with where it is.
    async fn keep_piece(&self, piece: FilePiece, bytes: &[u8]) -> Result<Value, ApiError> {
        let name = Path::new(&piece.filename).file_name();
        let relative = Path::new(&piece.upload).join(name.unwrap_or("file".as_ref()));
        if !is_plain_path(&relative) || relative.components().count() != 2 {
            return Err(make_error("invalid_input", "that file name can't be used"));
        }
        let path = Path::new(&self.inner.resolve_file(RECEIVED.into())).join(relative);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).await.map_err(convert_io)?;
        }
        let opened = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .await;
        let mut file = opened.map_err(convert_io)?;
        file.seek(SeekFrom::Start(piece.offset)).await.map_err(convert_io)?;
        file.write_all(bytes).await.map_err(convert_io)?;
        file.flush().await.map_err(convert_io)?;
        Ok(Value::String(path.display().to_string()))
    }
}

/// A file's bytes, a piece at a time.
fn send_pieces(file: impl AsyncRead + Unpin + Send + 'static) -> ReplyStream {
    let pieces = stream::unfold(file, |mut file| async move {
        let mut bytes = Vec::with_capacity(FILE_PIECE);
        let read = (&mut file).take(FILE_PIECE as u64).read_to_end(&mut bytes).await.ok()?;
        (read > 0).then(|| {
            let value = Value::Null;
            (Payload { value, bytes }, file)
        })
    });
    ReplyStream {
        events: pieces.boxed(),
        cancel: None,
    }
}

/// A path of plain names only: nothing absolute, no `..`.
fn is_plain_path(path: &Path) -> bool {
    path.components().count() > 0 && path.components().all(|part| matches!(part, Component::Normal(_)))
}

/// A reply's ids, then its events. Dropped with the connection, it lets the reply go on and be saved.
fn send_reply(reply: roci_api::ChatStream) -> ReplyStream {
    let cancel = reply.get_cancel_token();
    ReplyStream {
        events: list_reply_events(reply),
        cancel: Some(Box::new(move || cancel.cancel())),
    }
}

/// A reply another window or device asked for; null when none is being written. Leaving it never stops it (`stop_reply`).
fn send_joined_reply(reply: Option<roci_api::ChatStream>) -> ReplyStream {
    ReplyStream {
        events: reply.map_or_else(|| stream::iter([Payload::default()]).boxed(), list_reply_events),
        cancel: None,
    }
}

fn list_reply_events(mut reply: roci_api::ChatStream) -> BoxStream<'static, Payload> {
    let start = make_payload(&ReplyStart {
        session_id: reply.session_id(),
        question_id: reply.question_id(),
        reply_id: reply.reply_id(),
        written: reply.take_written().into_iter().map(ChatEvent::from).collect(),
    });
    let events = stream::unfold(reply, |mut reply| async move {
        let event = ChatEvent::from(reply.next_event().await?);
        Some((make_payload(&event), reply))
    });
    stream::iter([start]).chain(events).boxed()
}

/// What a device sends into its call, until it has finished or gone.
fn read_pieces(inputs: UnboundedReceiver<Payload>) -> BoxStream<'static, DevicePiece> {
    let pieces = stream::unfold(inputs, |mut inputs| async move {
        let Payload { value, bytes } = inputs.recv().await?;
        let message: DeviceMessage = serde_json::from_value(value).ok()?;
        Some((read_piece(message, &bytes)?, inputs))
    });
    pieces.boxed()
}

/// A dictating device's sound alone.
fn read_sound(inputs: UnboundedReceiver<Payload>) -> BoxStream<'static, Vec<f32>> {
    let heard = |piece| match piece {
        DevicePiece::Heard { pcm, .. } => Some(pcm),
        _ => None,
    };
    read_pieces(inputs).filter_map(move |piece| ready(heard(piece))).boxed()
}

/// A conversation's id, then all the device is told. Dropped with the connection, the conversation ends and is saved.
fn send_conversation(conversation: DeviceConversation) -> ReplyStream {
    let control = conversation.get_control();
    let start = make_payload(&ConversationMessage::Started { id: conversation.id() });
    let told = stream::unfold(conversation, |mut conversation| async move {
        let messages = write_told(conversation.next_told().await?);
        let payloads = messages.into_iter().map(|(message, bytes)| Payload {
            bytes,
            ..make_payload(&message)
        });
        Some((stream::iter(payloads.collect::<Vec<_>>()), conversation))
    });
    ReplyStream {
        events: stream::iter([start]).chain(told.flatten()).boxed(),
        cancel: Some(Box::new(move || control.end())),
    }
}

/// A device can't take the computer's microphone back: whatever holds it, the computer is busy.
fn tell_busy(error: ApiError) -> ApiError {
    let ApiError::Failed { code, message, .. } = &error;
    if code.starts_with("mic_busy") {
        return make_error("computer_busy", message);
    }
    error
}

fn make_payload(value: &impl Serialize) -> Payload {
    serde_json::to_value(value).unwrap_or(Value::Null).into()
}

fn write_value(value: &impl Serialize) -> Result<Value, ApiError> {
    serde_json::to_value(value).map_err(|error| make_error("internal", error))
}

fn read_value<T: DeserializeOwned>(value: Value) -> Result<T, ApiError> {
    serde_json::from_value(value).map_err(|error| make_error("invalid_input", error))
}

fn make_error(code: &str, message: impl ToString) -> ApiError {
    ApiError::Failed {
        code: code.to_owned(),
        message: message.to_string(),
        recovery: None,
    }
}

fn convert_io(error: std::io::Error) -> ApiError {
    make_error("io", error)
}

fn convert_link_error(error: roci_link::Error) -> ApiError {
    make_error("pairing_failed", error)
}

#[cfg(test)]
mod tests {
    use roci_remote::{
        DeviceSpeech, DeviceSpeechConfig, Remote, RemoteConfig, RemoteState, make_device_key, pair_device, read_invite,
    };

    use super::*;
    use crate::BackendConfig;

    /// A computer on this machine's own network, and on one that works from anywhere.
    struct TestNetwork;

    impl PairingNetwork for TestNetwork {
        fn computer_name(&self) -> String {
            "Computer".into()
        }

        fn read_reach(&self) -> ComputerReach {
            ComputerReach {
                addresses: vec!["127.0.0.1".into(), "away.test".into()],
                works_away: true,
            }
        }
    }

    async fn start_backend(dir: &Path) -> Arc<Backend> {
        let at = |name: &str| dir.join(name).display().to_string();
        std::fs::create_dir_all(dir.join("app/assets")).unwrap();
        // A fresh models.dev catalog on disk, so starting fetches nothing.
        let catalog = serde_json::json!({
            "fetchedAt": roci_core::now_ms(),
            "data": { "test": { "id": "test", "name": "Test", "models": {} } },
        });
        std::fs::write(dir.join("app/models-dev.json"), catalog.to_string()).unwrap();
        let config = BackendConfig {
            app_data: at("app"),
            database: at("app/test.db"),
            resources: at("resources"),
            logs: at("logs"),
            downloads: at("downloads"),
            llama_server: None,
            keychain_service: "ffi-tests".into(),
            keychain_account: "ffi-tests".into(),
            app_name: "TestApp".into(),
            app_version: "0.0.0".into(),
            home_dir: at("home"),
            hex_data_dir: at("hex"),
            mcp_command: None,
        };
        Backend::start(config, None, None, None, None, None, None, None)
            .await
            .unwrap()
    }

    /// Where the phone app keeps what is saved, made as it makes it.
    fn make_saved_folder(dir: &Path) -> String {
        let folder = dir.join("saved");
        std::fs::create_dir_all(&folder).unwrap();
        folder.display().to_string()
    }

    fn make_chat() -> ChatsUpsertInput {
        ChatsUpsertInput {
            id: "c1".into(),
            title: "First".into(),
            meeting_id: None,
            last_message_at: 1,
            // Lists leave out a chat with no messages.
            messages: vec![ChatMessageInput {
                id: "q1".into(),
                role: "user".into(),
                text: "Hello".into(),
                provider: None,
                model: None,
                data: None,
                created_at: 1,
            }],
            created_at: Some(1),
            asset_paths: Vec::new(),
        }
    }

    fn make_dictation(id: &str, at: i64) -> SpokenDictation {
        SpokenDictation {
            id: id.into(),
            text: format!("said {id}"),
            created_at: at,
            duration_ms: Some(900),
            model: None,
        }
    }

    async fn open_speech(dir: &Path) -> Arc<DeviceSpeech> {
        let config = DeviceSpeechConfig {
            folder: dir.join("speech").display().to_string(),
            resources: dir.display().to_string(),
        };
        DeviceSpeech::open(config, None).await.unwrap()
    }

    /// One of several computers a phone is paired with, and what the phone keeps of it.
    struct PairedComputer {
        backend: Arc<Backend>,
        _host: Arc<PairingHost>,
        config: RemoteConfig,
    }

    async fn pair_computer(dir: &Path, name: &str, speech: &Arc<DeviceSpeech>) -> PairedComputer {
        let dir = dir.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        let backend = start_backend(&dir).await;
        let host = backend
            .clone()
            .open_host(DeviceKey::generate().unwrap(), Arc::new(TestNetwork));
        let host = host.await.unwrap();
        let invite = read_invite(host.make_invite("app".into()).unwrap().link, "app".into()).unwrap();
        let key = make_device_key().unwrap();
        pair_device(key.clone(), invite.clone(), "Phone".into()).await.unwrap();
        let config = RemoteConfig {
            device_key: key,
            computer_key: invite.computer_key,
            addresses: invite.addresses[..1].to_vec(),
            saved_folder: make_saved_folder(&dir),
            speech: Some(speech.clone()),
        };
        PairedComputer {
            backend,
            _host: host,
            config,
        }
    }

    impl PairedComputer {
        async fn list_dictated(&self) -> Vec<String> {
            let kept = self.backend.list_dictations(None, 60).await.unwrap().items;
            kept.into_iter().map(|row| row.id).collect()
        }
    }

    fn get_code(error: ApiError) -> String {
        let ApiError::Failed { code, .. } = error;
        code
    }

    fn make_question(path: &str) -> ChatInput {
        ChatInput {
            session_id: None,
            text: "What does it say?".into(),
            meeting_id: None,
            references: Vec::new(),
            reasoning_effort: ReasoningEffort::ProviderDefault,
            model_file: None,
            attachments: vec![ChatAttachment {
                path: path.into(),
                media_type: "text/plain".into(),
                filename: "../note.txt".into(),
                send_whole: true,
                keep: false,
                pictures: false,
            }],
        }
    }

    // P1: a paired phone reads and changes chats, hears of it, gets kept files and nothing else, and is put out when removed.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_paired_phone_works_through_the_backend() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_backend(dir.path()).await;
        backend.save_chat(make_chat()).await.unwrap();
        std::fs::write(dir.path().join("app/assets/a.bin"), vec![9; FILE_PIECE * 2 + 5]).unwrap();
        std::fs::write(dir.path().join("private.txt"), "private").unwrap();

        // The key is given, not kept: keeping one would make an item in this Mac's Keychain.
        let host = backend
            .clone()
            .open_host(DeviceKey::generate().unwrap(), Arc::new(TestNetwork))
            .await
            .unwrap();
        let link = host.make_invite("app".into()).unwrap().link;
        let invite = read_invite(link, "app".into()).unwrap();
        assert_eq!(invite.computer_name, "Computer");
        let key = make_device_key().unwrap();
        pair_device(key.clone(), invite.clone(), "Phone".into()).await.unwrap();
        let paired = backend.list_paired_devices().await.unwrap();
        assert_eq!(paired.len(), 1);
        assert_eq!(paired[0].name, "Phone");

        let phone = Remote::connect(RemoteConfig {
            device_key: key,
            computer_key: invite.computer_key,
            // As paired before the computer had its second address.
            addresses: invite.addresses[..1].to_vec(),
            saved_folder: make_saved_folder(dir.path()),
            speech: None,
        });
        let phone = phone.await.unwrap();
        let state = phone.subscribe_state();
        while state.next().await != Some(RemoteState::Connected) {}
        let reach = phone.refresh_reach().await.unwrap();
        assert_eq!((reach.addresses, reach.works_away), (invite.addresses, true));
        assert_eq!(phone.capabilities().await.unwrap(), backend.capabilities());
        assert_eq!(phone.get_chat("c1".into()).await.unwrap().title, "First");
        let missing = phone.get_chat("none".into()).await.unwrap_err();
        assert_eq!(missing, backend.get_chat("none".into()).await.unwrap_err());

        let events = phone.subscribe_events().await.unwrap();
        phone.rename_chat("c1".into(), "Renamed".into()).await.unwrap();
        let saved = ApiEvent::Core {
            event: Event::ChatSaved {
                session_id: "c1".into(),
            },
        };
        while events.next().await.unwrap() != saved {}
        assert_eq!(backend.get_chat("c1".into()).await.unwrap().title, "Renamed");

        let copy = dir.path().join("phone/a.bin");
        phone
            .fetch_file("assets/a.bin".into(), copy.display().to_string())
            .await
            .unwrap();
        assert_eq!(std::fs::read(&copy).unwrap(), vec![9; FILE_PIECE * 2 + 5]);
        for path in ["test.db", "../private.txt", "assets/../test.db", "/etc/hosts"] {
            let refused = phone
                .fetch_file(path.into(), dir.path().join("phone/no").display().to_string())
                .await;
            assert_eq!(get_code(refused.unwrap_err()), "invalid_input", "{path}");
        }
        assert!(phone.join_reply("c1".into()).await.unwrap().is_none());
        let style = phone.fetch_runtime_file("roci.css".into()).await.unwrap();
        assert_eq!(Some(style), backend.get_artifact_runtime_file("roci.css".into()));
        assert!(phone.fetch_runtime_file("none.css".into()).await.is_err());
        // No model is chosen here, so the reply says so; the question's file was taken in under a plain name.
        let reply = phone
            .stream_chat(make_question(&copy.display().to_string()))
            .await
            .unwrap();
        let mut last = None;
        while let Some(event) = reply.next().await.unwrap() {
            last = Some(event);
        }
        assert!(matches!(last, Some(ChatEvent::Failed { .. })), "{last:?}");
        let received = std::fs::read_dir(dir.path().join("app/cache/received"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        assert!(received.path().join("note.txt").exists());
        let outside = backend.check_question(&make_question(&dir.path().join("private.txt").display().to_string()));
        assert_eq!(get_code(outside.unwrap_err()), "invalid_input");

        host.remove_device(paired[0].id.clone()).await.unwrap();
        while state.next().await != Some(RemoteState::Unpaired) {}
        assert_eq!(get_code(phone.get_chat("c1".into()).await.unwrap_err()), "unpaired");
        backend.shutdown().await;
    }

    // P3: with the computer gone the phone still shows its chats; once it is unpaired nothing of them is left on it.
    #[tokio::test(flavor = "multi_thread")]
    async fn saved_chats_stand_in_until_the_phone_is_unpaired() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_backend(dir.path()).await;
        backend.save_chat(make_chat()).await.unwrap();
        let computer = DeviceKey::generate().unwrap();
        let open_host = || {
            let key = DeviceKey::read_bytes(computer.bytes()).unwrap();
            backend.clone().open_host(key, Arc::new(TestNetwork))
        };
        let host = open_host().await.unwrap();
        let link = host.make_invite("app".into()).unwrap().link;
        let invite = read_invite(link, "app".into()).unwrap();
        let key = make_device_key().unwrap();
        pair_device(key.clone(), invite.clone(), "Phone".into()).await.unwrap();
        let folder = make_saved_folder(dir.path());
        let phone = Remote::connect(RemoteConfig {
            device_key: key,
            computer_key: invite.computer_key,
            addresses: invite.addresses[..1].to_vec(),
            saved_folder: folder.clone(),
            speech: None,
        });
        let phone = phone.await.unwrap();
        // The dictations are saved last.
        while !Path::new(&folder).join("dictations.json").exists() {
            tokio::task::yield_now().await;
        }

        drop(host);
        let state = phone.subscribe_state();
        while state.next().await != Some(RemoteState::Unreachable) {}
        let chats = ItemFilter {
            kind: Some(ItemKind::Chat),
            ..ItemFilter::default()
        };
        let listed = phone.list_items(None, 60, chats).await.unwrap();
        assert_eq!(listed[0].chat.as_ref().unwrap().id, "c1");
        assert_eq!(phone.get_chat("c1".into()).await.unwrap().title, "First");
        assert!(!phone.get_chat_messages("c1".into(), None, 30).await.unwrap().has_older);
        assert!(phone.list_dictations(None, 60).await.unwrap().items.is_empty());
        let unsaved = phone.get_chat("none".into()).await.unwrap_err();
        assert_eq!(get_code(unsaved), "computer_unreachable");

        let id = backend.list_paired_devices().await.unwrap().remove(0).id;
        let removed = backend.inner.update_pairing(PairingChange::RemoveDevice { id }).await;
        removed.unwrap();
        let _host = open_host().await.unwrap();
        phone.wake();
        while state.next().await != Some(RemoteState::Unpaired) {}
        assert_eq!(get_code(phone.get_chat("c1".into()).await.unwrap_err()), "unpaired");
        while std::fs::read_dir(&folder).unwrap().next().is_some() {
            tokio::task::yield_now().await;
        }
        backend.shutdown().await;
    }

    // P4: what was dictated without the computer reaches it once, then leaves the phone; one it has already isn't kept twice.
    #[tokio::test(flavor = "multi_thread")]
    async fn dictations_made_away_reach_the_computer_once() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_backend(dir.path()).await;
        let speech = open_speech(dir.path()).await;
        // The answer to "a" was lost, so the phone still holds what the computer has.
        backend.save_dictation(make_dictation("a", 1)).await.unwrap();
        for dictation in [make_dictation("a", 1), make_dictation("b", 2)] {
            speech.keep_dictation(dictation).await.unwrap();
        }

        let host = backend
            .clone()
            .open_host(DeviceKey::generate().unwrap(), Arc::new(TestNetwork));
        let host = host.await.unwrap();
        let link = host.make_invite("app".into()).unwrap().link;
        let invite = read_invite(link, "app".into()).unwrap();
        let key = make_device_key().unwrap();
        pair_device(key.clone(), invite.clone(), "Phone".into()).await.unwrap();
        let _phone = Remote::connect(RemoteConfig {
            device_key: key,
            computer_key: invite.computer_key,
            addresses: invite.addresses[..1].to_vec(),
            saved_folder: make_saved_folder(dir.path()),
            speech: Some(speech.clone()),
        })
        .await
        .unwrap();
        while !speech.list_waiting_dictations().await.unwrap().is_empty() {
            tokio::task::yield_now().await;
        }
        let kept = backend.list_dictations(None, 60).await.unwrap().items;
        let ids: Vec<&str> = kept.iter().map(|row| row.id.as_str()).collect();
        assert_eq!(ids, ["b", "a"]);
        backend.shutdown().await;
    }

    // P6: what was said for one computer never goes to another, and reaches its own when that one's turn comes again.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_dictation_goes_only_to_its_own_computer() {
        let dir = tempfile::tempdir().unwrap();
        let speech = open_speech(dir.path()).await;
        let work = pair_computer(dir.path(), "work", &speech).await;
        let home = pair_computer(dir.path(), "home", &speech).await;

        let out_of_reach = RemoteConfig {
            addresses: vec!["127.0.0.1:1".into()],
            ..work.config.clone()
        };
        let phone = Remote::connect(out_of_reach).await.unwrap();
        speech.keep_dictation(make_dictation("a", 1)).await.unwrap();
        phone.leave().await.unwrap();

        speech.keep_dictation(make_dictation("b", 2)).await.unwrap();
        let phone = Remote::connect(home.config.clone()).await.unwrap();
        while speech.list_waiting_dictations().await.unwrap().len() > 1 {
            tokio::task::yield_now().await;
        }
        assert_eq!(home.list_dictated().await, ["b"]);
        let waiting = speech.list_waiting_dictations().await.unwrap().remove(0);
        assert_eq!(waiting.dictation.id, "a");
        assert_eq!(waiting.computer.as_ref(), Some(&work.config.computer_key));
        phone.leave().await.unwrap();

        let _phone = Remote::connect(work.config.clone()).await.unwrap();
        while !speech.list_waiting_dictations().await.unwrap().is_empty() {
            tokio::task::yield_now().await;
        }
        assert_eq!(work.list_dictated().await, ["a"]);
        assert_eq!(home.list_dictated().await, ["b"]);
        work.backend.shutdown().await;
        home.backend.shutdown().await;
    }

    // P7: a computer that was left is never connected to again, even while it is still held; what it saved stays.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_left_computer_gets_nothing_more() {
        let dir = tempfile::tempdir().unwrap();
        let speech = open_speech(dir.path()).await;
        let work = pair_computer(dir.path(), "work", &speech).await;
        work.backend.save_chat(make_chat()).await.unwrap();
        let saved = Path::new(&work.config.saved_folder).join("personalization.json");
        let left = Remote::connect(work.config.clone()).await.unwrap();
        // The personalization is saved last.
        while !saved.exists() {
            tokio::task::yield_now().await;
        }
        left.leave().await.unwrap();
        left.wake();

        speech.keep_dictation(make_dictation("late", 1)).await.unwrap();
        let home = pair_computer(dir.path(), "home", &speech).await;
        let _phone = Remote::connect(home.config.clone()).await.unwrap();
        while !speech.list_waiting_dictations().await.unwrap().is_empty() {
            tokio::task::yield_now().await;
        }
        assert_eq!(home.list_dictated().await, ["late"]);
        assert!(work.list_dictated().await.is_empty());
        assert_eq!(
            get_code(left.refresh_reach().await.unwrap_err()),
            "computer_unreachable"
        );
        assert!(saved.exists() && saved.with_file_name("chats.json").exists());
        work.backend.shutdown().await;
        home.backend.shutdown().await;
    }

    // P5: a computer that can't hear yet says why to a device that wants to talk or dictate, and the connection goes on.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_devices_sound_is_refused_with_its_reason() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_backend(dir.path()).await;
        let host = backend
            .clone()
            .open_host(DeviceKey::generate().unwrap(), Arc::new(TestNetwork));
        let host = host.await.unwrap();
        let link = host.make_invite("app".into()).unwrap().link;
        let invite = read_invite(link, "app".into()).unwrap();
        let key = make_device_key().unwrap();
        pair_device(key.clone(), invite.clone(), "Phone".into()).await.unwrap();
        let client = roci_link::Client::start(roci_link::ClientConfig {
            key: DeviceKey::read_bytes(&key).unwrap(),
            host_key: roci_link::PublicKey::read_text(&invite.computer_key).unwrap(),
            addresses: invite.addresses[..1].to_vec(),
        });
        let client = client.unwrap();
        let mut state = client.subscribe_state();
        state
            .wait_for(|state| *state == roci_link::LinkState::Connected)
            .await
            .unwrap();
        let input = serde_json::json!({ "session_id": null, "meeting_id": null });
        for (method, arguments) in [
            (stream_calls::CONVERSE, input),
            (stream_calls::TRANSCRIBE_SPEECH, Value::Null),
        ] {
            let call = client.subscribe(method, arguments.into()).await.unwrap();
            let Err(roci_link::Error::Failed(failure)) = call.next_event().await else {
                panic!("{method} was taken");
            };
            let error: ApiError = serde_json::from_value(failure.0).unwrap();
            assert_eq!(get_code(error), "setup_required", "{method}");
        }
        assert_eq!(*client.subscribe_state().borrow(), roci_link::LinkState::Connected);
        backend.shutdown().await;
    }
}
