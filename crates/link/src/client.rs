//! The device's end: it pairs, finds the host, and stays connected.

use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt;
use futures::stream::FuturesUnordered;
use parking_lot::Mutex;
use rustls::pki_types::ServerName;
use tokio::net::TcpStream;
use tokio::sync::{Notify, watch};
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

use crate::connection::{Connection, Subscription};
use crate::frame::{Head, PROTOCOL, Payload, read_frame, write_frame};
use crate::tls::make_client_tls;
use crate::{DeviceKey, Error, Invite, PublicKey, Refusal};

/// How long one address has to answer.
const CONNECT_LIMIT: Duration = Duration::from_secs(6);
/// The head start each address has over the next, so the closest network wins when it works.
const HEAD_START: Duration = Duration::from_millis(250);
const FIRST_RETRY: Duration = Duration::from_millis(500);
const LAST_RETRY: Duration = Duration::from_secs(15);
/// The most addresses kept for one host.
const KNOWN_ADDRESSES: usize = 6;
/// How long a call waits for a connection being made.
const CALL_WAIT: Duration = Duration::from_secs(8);
/// TLS wants a name; the key is what is checked.
const TLS_NAME: &str = "host";

/// How a device stands with its host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkState {
    Connecting,
    Connected,
    /// No address answers; it keeps trying, and says `Connecting` again only when woken to.
    Unreachable,
    /// The host turned this device away; it waits to be woken.
    Refused(Refusal),
}

pub struct ClientConfig {
    pub key: DeviceKey,
    pub host_key: PublicKey,
    /// `host:port`, the closest network first.
    pub addresses: Vec<String>,
}

type HostStream = TlsStream<TcpStream>;

async fn open_stream(tls: &TlsConnector, address: &str, hello: &Head) -> Result<HostStream, Error> {
    let tcp = TcpStream::connect(address).await?;
    tcp.set_nodelay(true)?;
    let name = ServerName::try_from(TLS_NAME).map_err(|_| Error::BadKey)?;
    let mut stream = tls.connect(name, tcp).await?;
    write_frame(&mut stream, &hello.clone().into()).await?;
    match read_frame(&mut stream).await?.head {
        Head::Welcome { .. } => Ok(stream),
        Head::Refused { refusal } => Err(Error::Refused(refusal)),
        _ => Err(Error::Connection("the host spoke out of turn".into())),
    }
}

/// Tries every address, each a little after the one before; the first welcome wins, and says where it came from.
async fn open_first(tls: &TlsConnector, addresses: &[String], hello: &Head) -> Result<(HostStream, String), Error> {
    let mut attempts: FuturesUnordered<_> = (0u32..)
        .zip(addresses)
        .map(|(place, address)| async move {
            sleep(HEAD_START * place).await;
            (address, timeout(CONNECT_LIMIT, open_stream(tls, address, hello)).await)
        })
        .collect();
    let mut outcome = Error::Unreachable;
    while let Some((address, attempt)) = attempts.next().await {
        match attempt {
            Ok(Ok(stream)) => return Ok((stream, address.clone())),
            Ok(Err(Error::Refused(refusal))) => outcome = Error::Refused(refusal),
            Ok(Err(error)) => tracing::debug!("link: an address failed: {error}"),
            Err(_) => {}
        }
    }
    Err(outcome)
}

/// Pairs this device with the host that showed `invite`; from then on its key is its way in.
pub async fn pair(key: &DeviceKey, invite: &Invite, device_name: &str) -> Result<(), Error> {
    let tls = TlsConnector::from(make_client_tls(key, &invite.host_key)?);
    let hello = Head::Pair {
        protocol: PROTOCOL,
        code: invite.code.clone(),
        name: device_name.to_owned(),
    };
    open_first(&tls, &invite.addresses, &hello).await.map(drop)
}

struct Shared {
    tls: TlsConnector,
    addresses: Mutex<Vec<String>>,
    state: watch::Sender<LinkState>,
    connection: Mutex<Option<Arc<Connection>>>,
    /// The address of the connection there is, or of the last one.
    reached: Mutex<Option<String>>,
    wake: Notify,
    /// The app is in the background: nothing is connected until it is woken.
    is_resting: watch::Sender<bool>,
}

impl Shared {
    /// Stays connected, except while it rests.
    async fn run(&self) {
        let mut is_resting = self.is_resting.subscribe();
        loop {
            let _ = is_resting.wait_for(|is_resting| !is_resting).await;
            tokio::select! {
                () = self.stay_connected() => {}
                _ = is_resting.wait_for(|is_resting| *is_resting) => {}
            }
            self.disconnect();
            self.state.send_replace(LinkState::Connecting);
        }
    }

    fn disconnect(&self) {
        if let Some(connection) = self.connection.lock().take() {
            connection.close();
        }
    }

    /// Connects, and connects again whenever the connection ends.
    async fn stay_connected(&self) {
        let mut delay = FIRST_RETRY;
        loop {
            let addresses = self.addresses.lock().clone();
            let hello = Head::Connect { protocol: PROTOCOL };
            let is_retrying = *self.state.borrow() == LinkState::Unreachable;
            let opened = tokio::select! {
                opened = open_first(&self.tls, &addresses, &hello) => opened,
                () = self.wake.notified(), if is_retrying => {
                    self.state.send_replace(LinkState::Connecting);
                    continue;
                }
            };
            match opened {
                Ok((stream, address)) => {
                    delay = FIRST_RETRY;
                    *self.reached.lock() = Some(address);
                    self.run_connection(stream).await;
                }
                Err(Error::Refused(refusal)) if refusal != Refusal::Failed => {
                    self.state.send_replace(LinkState::Refused(refusal));
                    self.wake.notified().await;
                }
                Err(_) => {
                    self.state.send_replace(LinkState::Unreachable);
                    if timeout(delay, self.wake.notified()).await.is_ok() {
                        self.state.send_replace(LinkState::Connecting);
                    }
                    delay = (delay * 2).min(LAST_RETRY);
                }
            }
        }
    }

    async fn run_connection(&self, stream: HostStream) {
        let connection = Connection::start(stream);
        *self.connection.lock() = Some(connection.clone());
        self.state.send_replace(LinkState::Connected);
        loop {
            tokio::select! {
                () = connection.wait_closed() => break,
                () = self.wake.notified() => connection.check().await,
            }
        }
        *self.connection.lock() = None;
        self.state.send_replace(LinkState::Connecting);
    }

    /// The open connection, waiting for one that is being made.
    async fn get_connection(&self) -> Result<Arc<Connection>, Error> {
        let mut state = self.state.subscribe();
        let settled = timeout(CALL_WAIT, state.wait_for(|state| *state != LinkState::Connecting)).await;
        let state = match settled {
            Ok(Ok(state)) => *state,
            _ => return Err(Error::Unreachable),
        };
        match state {
            LinkState::Refused(refusal) => Err(Error::Refused(refusal)),
            _ => self.connection.lock().clone().ok_or(Error::Unreachable),
        }
    }
}

/// A paired device's line to its host. Letting go of it disconnects.
pub struct Client {
    shared: Arc<Shared>,
    running: JoinHandle<()>,
}

impl Client {
    /// Starts connecting; needs a tokio runtime.
    pub fn start(config: ClientConfig) -> Result<Self, Error> {
        let shared = Arc::new(Shared {
            tls: TlsConnector::from(make_client_tls(&config.key, &config.host_key)?),
            addresses: Mutex::new(config.addresses),
            state: watch::channel(LinkState::Connecting).0,
            connection: Mutex::default(),
            reached: Mutex::default(),
            wake: Notify::new(),
            is_resting: watch::Sender::new(false),
        });
        let run = shared.clone();
        let running = tokio::spawn(async move { run.run().await });
        Ok(Self { shared, running })
    }

    /// Tries `found` first from the next connection on; returns every address kept, the older ones after it.
    pub fn learn_addresses(&self, found: Vec<String>) -> Vec<String> {
        let mut known = self.shared.addresses.lock();
        let older: Vec<String> = known.drain(..).filter(|address| !found.contains(address)).collect();
        known.extend(found.into_iter().chain(older).take(KNOWN_ADDRESSES));
        known.clone()
    }

    /// The address the host is connected at; none while it isn't.
    pub fn connected_address(&self) -> Option<String> {
        let is_connected = *self.shared.state.borrow() == LinkState::Connected;
        is_connected.then(|| self.shared.reached.lock().clone()).flatten()
    }

    /// Reaches the host at the first address that is `wanted`, beside the connection there is, then lets go.
    pub async fn try_address(&self, wanted: impl Fn(&str) -> bool) -> Result<(), Error> {
        let known = self.shared.addresses.lock().clone();
        let address = known.iter().find(|address| wanted(address)).ok_or(Error::Unreachable)?;
        let hello = Head::Connect { protocol: PROTOCOL };
        let opened = timeout(CONNECT_LIMIT, open_stream(&self.shared.tls, address, &hello)).await;
        opened.map_err(|_| Error::Unreachable)?.map(drop)
    }

    /// The app came back or the network changed: check the connection, or try again now.
    pub fn wake(&self) {
        self.shared.is_resting.send_replace(false);
        self.shared.wake.notify_one();
    }

    /// The app stays running in the background for something else: disconnects, with nothing tried until `wake`.
    pub fn rest(&self) {
        self.shared.is_resting.send_replace(true);
    }

    pub fn subscribe_state(&self) -> watch::Receiver<LinkState> {
        self.shared.state.subscribe()
    }

    pub async fn call(&self, method: &str, arguments: Payload) -> Result<Payload, Error> {
        self.shared.get_connection().await?.call(method, arguments).await
    }

    /// A call answered by events.
    pub async fn subscribe(&self, method: &str, arguments: Payload) -> Result<Subscription, Error> {
        self.shared.get_connection().await?.subscribe(method, arguments).await
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.running.abort();
        self.shared.disconnect();
    }
}
