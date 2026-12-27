//! The computer's end: it lets paired devices in, pairs new ones, and answers their calls.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::StreamExt;
use futures::future::BoxFuture;
use futures::stream::BoxStream;
use parking_lot::Mutex;
use serde_json::Value;
use tokio::io::{AsyncRead, split};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, watch};
use tokio::task::{AbortHandle, JoinHandle, JoinSet};
use tokio::time::timeout;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::server::TlsStream;

use crate::connection::{OUTGOING, SILENCE, write_frames};
use crate::frame::{Frame, Head, PROTOCOL, Payload, read_frame, write_frame};
use crate::invite::PairingCode;
use crate::tls::make_host_tls;
use crate::{DeviceKey, Error, Failure, Invite, PublicKey, Refusal};

/// How long a new connection has to say who it is.
const HELLO_LIMIT: Duration = Duration::from_secs(10);

/// A device the host lets in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairedDevice {
    pub key: PublicKey,
    pub name: String,
}

/// Where the host's app keeps its paired devices.
pub trait Devices: Send + Sync + 'static {
    /// `Refusal::Failed` when that can't be told, so a device is never taken for removed.
    fn is_paired<'a>(&'a self, key: &'a PublicKey) -> BoxFuture<'a, Result<bool, Refusal>>;
    /// Keeps a device that just paired; false when it couldn't be saved.
    fn add_device(&self, device: PairedDevice) -> BoxFuture<'_, bool>;
}

/// One call from a paired device.
#[derive(Debug)]
pub struct Request {
    pub device: PublicKey,
    pub method: String,
    pub arguments: Payload,
    /// What the device sends while the call runs, in order; it ends with the call or the connection.
    pub inputs: mpsc::UnboundedReceiver<Payload>,
}

/// A call's events, and how to stop them.
pub struct ReplyStream {
    pub events: BoxStream<'static, Payload>,
    /// Asks the work to stop, its last events still sent; without it, stopping drops the stream.
    pub cancel: Option<Box<dyn Fn() + Send + Sync>>,
}

pub enum Reply {
    Answer(Payload),
    Stream(ReplyStream),
}

/// What the host's app does with a call.
pub trait Service: Send + Sync + 'static {
    fn answer(&self, request: Request) -> BoxFuture<'static, Result<Reply, Failure>>;
}

pub struct HostConfig {
    pub key: DeviceKey,
    /// The computer's name, as the device shows it.
    pub name: String,
    /// Where to listen; port 0 takes any free one.
    pub listen: SocketAddr,
    pub devices: Arc<dyn Devices>,
    pub service: Arc<dyn Service>,
}

struct Shared {
    key: PublicKey,
    name: String,
    devices: Arc<dyn Devices>,
    service: Arc<dyn Service>,
    code: Mutex<Option<PairingCode>>,
    /// Each connected device's open connections, by a number of their own.
    open: Mutex<HashMap<u64, (PublicKey, AbortHandle)>>,
    connected: watch::Sender<Vec<PublicKey>>,
}

/// The listening host. Letting go of it closes every connection.
pub struct Host {
    shared: Arc<Shared>,
    address: SocketAddr,
    running: JoinHandle<()>,
}

impl Host {
    pub async fn start(config: HostConfig) -> Result<Self, Error> {
        let tls = TlsAcceptor::from(make_host_tls(&config.key)?);
        let listener = TcpListener::bind(config.listen).await?;
        let address = listener.local_addr()?;
        let shared = Arc::new(Shared {
            key: config.key.public_key().clone(),
            name: config.name,
            devices: config.devices,
            service: config.service,
            code: Mutex::default(),
            open: Mutex::default(),
            connected: watch::channel(Vec::new()).0,
        });
        let running = tokio::spawn(accept_devices(listener, tls, shared.clone()));
        Ok(Self {
            shared,
            address,
            running,
        })
    }

    /// Where it listens, with the port it took.
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// A new pairing code to show; the one before it stops working.
    pub fn make_invite(&self, addresses: Vec<String>) -> Result<Invite, Error> {
        let code = PairingCode::make(Instant::now())?;
        let invite = Invite {
            host_name: self.shared.name.clone(),
            host_key: self.shared.key.clone(),
            addresses,
            code: code.text().to_owned(),
        };
        *self.shared.code.lock() = Some(code);
        Ok(invite)
    }

    /// The code on screen went away.
    pub fn cancel_invite(&self) {
        *self.shared.code.lock() = None;
    }

    /// Ends a removed device's connections.
    pub fn disconnect(&self, device: &PublicKey) {
        for (key, connection) in self.shared.open.lock().values() {
            if key == device {
                connection.abort();
            }
        }
    }

    /// The devices connected now.
    pub fn subscribe_connected(&self) -> watch::Receiver<Vec<PublicKey>> {
        self.shared.connected.subscribe()
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.running.abort();
    }
}

async fn accept_devices(listener: TcpListener, tls: TlsAcceptor, shared: Arc<Shared>) {
    let mut connections = JoinSet::new();
    let mut next_id = 0;
    loop {
        tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((tcp, _)) => {
                    next_id += 1;
                    connections.spawn(serve_connection(next_id, tcp, tls.clone(), shared.clone()));
                }
                // Out of file handles, for one: wait instead of spinning.
                Err(error) => {
                    tracing::warn!("link: accepting failed: {error}");
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            },
            Some(_) = connections.join_next() => {}
        }
    }
}

async fn serve_connection(id: u64, tcp: TcpStream, tls: TlsAcceptor, shared: Arc<Shared>) {
    let greeted = timeout(HELLO_LIMIT, shared.greet(tcp, tls)).await;
    let (stream, device) = match greeted {
        Ok(Ok(greeted)) => greeted,
        Ok(Err(error)) => return tracing::debug!("link: turned a connection away: {error}"),
        Err(_) => return,
    };
    let serving = tokio::spawn(answer_calls(stream, device.clone(), shared.service.clone()));
    let _listed = Listed::add(id, device.clone(), serving.abort_handle(), shared.clone());
    // Asked again once listed: a device removed during its greeting wasn't there to disconnect.
    if shared.devices.is_paired(&device).await == Ok(true) {
        let _ = serving.await;
    }
}

/// Keeps a connection on the list while it is open.
struct Listed {
    id: u64,
    shared: Arc<Shared>,
}

impl Listed {
    fn add(id: u64, device: PublicKey, connection: AbortHandle, shared: Arc<Shared>) -> Self {
        shared.open.lock().insert(id, (device, connection));
        shared.report_connected();
        Self { id, shared }
    }
}

impl Drop for Listed {
    fn drop(&mut self) {
        if let Some((_, connection)) = self.shared.open.lock().remove(&self.id) {
            connection.abort();
        }
        self.shared.report_connected();
    }
}

impl Shared {
    fn report_connected(&self) {
        let mut devices: Vec<PublicKey> = Vec::new();
        for (device, _) in self.open.lock().values() {
            if !devices.contains(device) {
                devices.push(device.clone());
            }
        }
        self.connected.send_replace(devices);
    }

    /// Learns who connected, and welcomes them or says why not.
    async fn greet(&self, tcp: TcpStream, tls: TlsAcceptor) -> Result<(TlsStream<TcpStream>, PublicKey), Error> {
        tcp.set_nodelay(true)?;
        let mut stream = tls.accept(tcp).await?;
        let shown = stream.get_ref().1.peer_certificates().and_then(<[_]>::first);
        let device = PublicKey(shown.ok_or(Error::BadKey)?.to_vec());
        let hello = read_frame(&mut stream).await?.head;
        if let Err(refusal) = self.admit(&device, hello).await {
            write_frame(&mut stream, &Head::Refused { refusal }.into()).await?;
            return Err(Error::Refused(refusal));
        }
        let host_name = self.name.clone();
        write_frame(&mut stream, &Head::Welcome { host_name }.into()).await?;
        Ok((stream, device))
    }

    async fn admit(&self, device: &PublicKey, hello: Head) -> Result<(), Refusal> {
        match hello {
            Head::Connect { protocol } => {
                let paired = self.devices.is_paired(device).await?;
                if !paired {
                    return Err(Refusal::Unpaired);
                }
                check_protocol(protocol)
            }
            Head::Pair { protocol, code, name } => {
                check_protocol(protocol)?;
                self.pair_device(device, &code, name).await
            }
            _ => Err(Refusal::Unpaired),
        }
    }

    async fn pair_device(&self, device: &PublicKey, code: &str, name: String) -> Result<(), Refusal> {
        if !PairingCode::spend(&mut self.code.lock(), code, Instant::now()) {
            return Err(Refusal::CodeSpent);
        }
        let device = PairedDevice {
            key: device.clone(),
            name,
        };
        let saved = self.devices.add_device(device).await;
        if saved { Ok(()) } else { Err(Refusal::Failed) }
    }
}

fn check_protocol(theirs: u32) -> Result<(), Refusal> {
    match theirs.cmp(&PROTOCOL) {
        std::cmp::Ordering::Less => Err(Refusal::DeviceOutdated),
        std::cmp::Ordering::Equal => Ok(()),
        std::cmp::Ordering::Greater => Err(Refusal::HostOutdated),
    }
}

/// How a call under way is reached.
struct RunningCall {
    /// Sent once, when the device cancels it.
    stop: watch::Sender<bool>,
    inputs: mpsc::UnboundedSender<Payload>,
}

type RunningCalls = Arc<Mutex<HashMap<u64, RunningCall>>>;

async fn answer_calls(stream: TlsStream<TcpStream>, device: PublicKey, service: Arc<dyn Service>) {
    let (reader, writer) = split(stream);
    let (outgoing, frames) = mpsc::channel(OUTGOING);
    tokio::select! {
        () = read_calls(reader, device, service, outgoing) => {}
        () = write_frames(writer, frames) => {}
    }
}

async fn read_calls(
    mut reader: impl AsyncRead + Unpin,
    device: PublicKey,
    service: Arc<dyn Service>,
    outgoing: mpsc::Sender<Frame>,
) {
    let running = RunningCalls::default();
    while let Ok(Ok(Frame { head, bytes })) = timeout(SILENCE, read_frame(&mut reader)).await {
        match head {
            Head::Ping => {
                if outgoing.send(Head::Pong.into()).await.is_err() {
                    return;
                }
            }
            Head::Cancel { id } => {
                if let Some(call) = running.lock().get(&id) {
                    call.stop.send_replace(true);
                }
            }
            Head::Input { id, value } => {
                // One for a call that has just ended is dropped.
                if let Some(call) = running.lock().get(&id) {
                    let _ = call.inputs.send(Payload { value, bytes });
                }
            }
            Head::Call { id, method, value } => {
                let (stop, stopped) = watch::channel(false);
                let (inputs, received) = mpsc::unbounded_channel();
                running.lock().insert(id, RunningCall { stop, inputs });
                let request = Request {
                    device: device.clone(),
                    method,
                    arguments: Payload { value, bytes },
                    inputs: received,
                };
                let (reply, outgoing, running) = (service.answer(request), outgoing.clone(), running.clone());
                // On its own, so a save finishes even when the device drops off.
                tokio::spawn(async move {
                    let last = send_reply(id, reply, stopped, &outgoing).await;
                    let _ = outgoing.send(last).await;
                    running.lock().remove(&id);
                });
            }
            _ => return,
        }
    }
}

/// Runs one call, sends its events, and returns the frame that ends it.
async fn send_reply(
    id: u64,
    reply: BoxFuture<'static, Result<Reply, Failure>>,
    stopped: watch::Receiver<bool>,
    outgoing: &mpsc::Sender<Frame>,
) -> Frame {
    match reply.await {
        Ok(Reply::Answer(Payload { value, bytes })) => Frame {
            head: Head::Answer { id, value },
            bytes,
        },
        Ok(Reply::Stream(stream)) => {
            send_events(id, stream, stopped, outgoing).await;
            Head::End { id }.into()
        }
        Err(failure) => Head::Failed { id, failure }.into(),
    }
}

async fn send_events(
    id: u64,
    ReplyStream { mut events, cancel }: ReplyStream,
    mut stopped: watch::Receiver<bool>,
    outgoing: &mpsc::Sender<Frame>,
) {
    let mut stopping = false;
    loop {
        let event = tokio::select! {
            event = events.next() => event,
            () = outgoing.closed() => return,
            _ = stopped.wait_for(|stopped| *stopped), if !stopping => {
                stopping = true;
                match &cancel {
                    Some(cancel) => cancel(),
                    None => return,
                }
                continue;
            }
        };
        let Some(Payload { value, bytes }) = event else { return };
        let frame = Frame {
            head: Head::Event { id, value },
            bytes,
        };
        if outgoing.send(frame).await.is_err() {
            return;
        }
    }
}

impl From<Value> for Reply {
    fn from(value: Value) -> Self {
        Self::Answer(value.into())
    }
}
