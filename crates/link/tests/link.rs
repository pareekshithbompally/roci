//! Both ends over this machine's own network.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use futures::future::BoxFuture;
use futures::{FutureExt, StreamExt, stream};
use parking_lot::Mutex;
use roci_link::*;
use serde_json::{Value, json};
use tokio::sync::{mpsc, watch};
use tokio::time::timeout;

#[derive(Default)]
struct KeptDevices(Mutex<HashMap<PublicKey, String>>);

impl Devices for KeptDevices {
    fn is_paired<'a>(&'a self, key: &'a PublicKey) -> BoxFuture<'a, Result<bool, Refusal>> {
        async { Ok(self.0.lock().contains_key(key)) }.boxed()
    }

    fn add_device(&self, device: PairedDevice) -> BoxFuture<'_, bool> {
        self.0.lock().insert(device.key, device.name);
        async { true }.boxed()
    }
}

/// Devices that can't be read just now.
struct UnreadableDevices;

impl Devices for UnreadableDevices {
    fn is_paired<'a>(&'a self, _: &'a PublicKey) -> BoxFuture<'a, Result<bool, Refusal>> {
        async { Err(Refusal::Failed) }.boxed()
    }

    fn add_device(&self, _: PairedDevice) -> BoxFuture<'_, bool> {
        async { false }.boxed()
    }
}

/// `echo` answers with what it got; `count` counts until it is stopped, then says so; `repeat` gives each piece back.
struct Counting;

impl Service for Counting {
    fn answer(&self, request: Request) -> BoxFuture<'static, Result<Reply, Failure>> {
        let reply = match request.method.as_str() {
            "echo" => Ok(Reply::Answer(request.arguments)),
            "count" => Ok(Reply::Stream(count_until_stopped())),
            "repeat" => Ok(Reply::Stream(repeat_inputs(request.inputs))),
            _ => Err(Failure(json!({ "code": "not_found" }))),
        };
        async { reply }.boxed()
    }
}

fn count_until_stopped() -> ReplyStream {
    let (stop, stopped) = watch::channel(false);
    let events = stream::unfold((0, stopped), |(number, stopped)| async move {
        if number < 0 {
            return None;
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
        if *stopped.borrow() {
            return Some((json!("stopped").into(), (-1, stopped)));
        }
        Some((json!(number).into(), (number + 1, stopped)))
    });
    ReplyStream {
        events: events.boxed(),
        cancel: Some(Box::new(move || stop.send_modify(|stop| *stop = true))),
    }
}

fn repeat_inputs(inputs: mpsc::UnboundedReceiver<Payload>) -> ReplyStream {
    let events = stream::unfold(inputs, |mut inputs| async move { Some((inputs.recv().await?, inputs)) });
    ReplyStream {
        events: events.boxed(),
        cancel: None,
    }
}

struct Pair {
    host: Host,
    devices: Arc<KeptDevices>,
    host_key: Vec<u8>,
    phone_key: Vec<u8>,
}

impl Pair {
    async fn make() -> Self {
        let key = DeviceKey::generate().unwrap();
        let (host_key, devices) = (key.bytes().to_vec(), Arc::new(KeptDevices::default()));
        let host = start_host(&host_key, "127.0.0.1:0", &devices).await;
        let phone_key = DeviceKey::generate().unwrap().bytes().to_vec();
        Self {
            host,
            devices,
            host_key,
            phone_key,
        }
    }

    fn phone(&self) -> DeviceKey {
        DeviceKey::read_bytes(&self.phone_key).unwrap()
    }

    fn address(&self) -> String {
        self.host.address().to_string()
    }

    fn connect(&self) -> Client {
        Client::start(ClientConfig {
            key: self.phone(),
            host_key: DeviceKey::read_bytes(&self.host_key).unwrap().public_key().clone(),
            addresses: vec![self.address()],
        })
        .unwrap()
    }

    async fn make_paired() -> Self {
        let pair = Self::make().await;
        let invite = pair.host.make_invite(vec![pair.address()]).unwrap();
        roci_link::pair(&pair.phone(), &invite, "Phone").await.unwrap();
        pair
    }
}

async fn start_host(key: &[u8], listen: &str, devices: &Arc<impl Devices>) -> Host {
    Host::start(HostConfig {
        key: DeviceKey::read_bytes(key).unwrap(),
        name: "Computer".into(),
        listen: listen.parse().unwrap(),
        devices: devices.clone(),
        service: Arc::new(Counting),
    })
    .await
    .unwrap()
}

async fn wait_for(client: &Client, wanted: LinkState) {
    let mut state = client.subscribe_state();
    let reached = timeout(Duration::from_secs(5), state.wait_for(|state| *state == wanted));
    reached.await.unwrap_or_else(|_| panic!("never {wanted:?}")).unwrap();
}

// L2: only a device holding a fresh code gets in, the code once, and only to the host it was shown by.
#[tokio::test]
async fn only_an_invited_device_gets_in() {
    let pair = Pair::make().await;
    let stranger = pair.connect();
    wait_for(&stranger, LinkState::Refused(Refusal::Unpaired)).await;
    assert_eq!(
        stranger.call("echo", json!(1).into()).await,
        Err(Error::Refused(Refusal::Unpaired))
    );

    let invite = pair.host.make_invite(vec![pair.address()]).unwrap();
    let link = invite.write_link("app").unwrap();
    let invite = Invite::read_link(&link, "app").unwrap();
    let mut false_host = invite.clone();
    false_host.host_key = DeviceKey::generate().unwrap().public_key().clone();
    let refused = roci_link::pair(&pair.phone(), &false_host, "Phone").await;
    assert_eq!(refused, Err(Error::Unreachable));

    roci_link::pair(&pair.phone(), &invite, "Phone").await.unwrap();
    assert_eq!(pair.devices.0.lock().get(pair.phone().public_key()).unwrap(), "Phone");
    let other = DeviceKey::generate().unwrap();
    let spent = roci_link::pair(&other, &invite, "Other").await;
    assert_eq!(spent, Err(Error::Refused(Refusal::CodeSpent)));

    let phone = pair.connect();
    let sent = Payload {
        value: json!({ "text": "hello" }),
        bytes: vec![7; 300_000],
    };
    assert_eq!(phone.call("echo", sent.clone()).await, Ok(sent));
    let failed = phone.call("missing", Value::Null.into()).await;
    assert_eq!(failed, Err(Error::Failed(Failure(json!({ "code": "not_found" })))));
}

// L3: events arrive in order beside other calls, and stopping still delivers the last ones.
#[tokio::test]
async fn events_arrive_in_order_and_stop_when_asked() {
    let pair = Pair::make_paired().await;
    let phone = pair.connect();
    let counting = phone.subscribe("count", Value::Null.into()).await.unwrap();
    for number in 0..20 {
        assert_eq!(counting.next_event().await, Ok(Some(json!(number).into())));
    }
    assert_eq!(
        phone.call("echo", json!("beside").into()).await,
        Ok(json!("beside").into())
    );
    counting.cancel();
    let mut last = None;
    while let Some(event) = timeout(Duration::from_secs(5), counting.next_event())
        .await
        .unwrap()
        .unwrap()
    {
        last = Some(event);
    }
    assert_eq!(last, Some(json!("stopped").into()));
}

// L9: what a device sends into a running call arrives in order, to that call alone, and stops with it.
#[tokio::test]
async fn pieces_reach_their_own_call_in_order() {
    let pair = Pair::make_paired().await;
    let phone = pair.connect();
    let first = phone.subscribe("repeat", Value::Null.into()).await.unwrap();
    let second = phone.subscribe("repeat", Value::Null.into()).await.unwrap();
    let make_piece = |number: u8| Payload {
        value: json!(number),
        bytes: vec![number; 640],
    };
    for number in 0..20 {
        first.send_input(make_piece(number)).await.unwrap();
        second.send_input(make_piece(100 + number)).await.unwrap();
    }
    for number in 0..20 {
        assert_eq!(first.next_event().await, Ok(Some(make_piece(number))));
        assert_eq!(second.next_event().await, Ok(Some(make_piece(100 + number))));
    }
    first.cancel();
    let ended = timeout(Duration::from_secs(5), first.next_event()).await.unwrap();
    assert_eq!(ended, Ok(None));
    // One sent after the end is dropped, and the connection stays.
    first.send_input(make_piece(1)).await.unwrap();
    second.send_input(make_piece(2)).await.unwrap();
    assert_eq!(second.next_event().await, Ok(Some(make_piece(2))));
}

// L4: when the computer goes away calls fail at once, and the device finds it again by itself.
#[tokio::test]
async fn a_lost_host_is_found_again() {
    let mut pair = Pair::make_paired().await;
    let phone = pair.connect();
    let counting = phone.subscribe("count", Value::Null.into()).await.unwrap();
    let address = pair.address();
    let elsewhere = start_host(&pair.host_key, "127.0.0.1:0", &pair.devices).await;
    drop(std::mem::replace(&mut pair.host, elsewhere));
    let ended = async {
        loop {
            match counting.next_event().await {
                Ok(Some(_)) => {}
                ended => return ended,
            }
        }
    };
    assert_eq!(
        timeout(Duration::from_secs(5), ended).await.unwrap(),
        Err(Error::Unreachable)
    );
    wait_for(&phone, LinkState::Unreachable).await;
    assert_eq!(phone.call("echo", json!(1).into()).await, Err(Error::Unreachable));

    let _back = start_host(&pair.host_key, &address, &pair.devices).await;
    wait_for(&phone, LinkState::Connected).await;
    assert_eq!(phone.call("echo", json!(2).into()).await, Ok(json!(2).into()));
}

// L8: a device kept running for something else holds no connection until it is woken.
#[tokio::test]
async fn a_resting_device_is_not_connected_until_woken() {
    let pair = Pair::make_paired().await;
    let phone = pair.connect();
    wait_for(&phone, LinkState::Connected).await;
    phone.rest();
    wait_for(&phone, LinkState::Connecting).await;
    phone.wake();
    wait_for(&phone, LinkState::Connected).await;
}

// L5: a removed device is put out at once and told why.
#[tokio::test]
async fn a_removed_device_is_put_out() {
    let pair = Pair::make_paired().await;
    let phone = pair.connect();
    wait_for(&phone, LinkState::Connected).await;
    let key = pair.phone().public_key().clone();
    let mut connected = pair.host.subscribe_connected();
    connected.wait_for(|devices| devices.contains(&key)).await.unwrap();
    pair.devices.0.lock().remove(&key);
    pair.host.disconnect(&key);
    wait_for(&phone, LinkState::Refused(Refusal::Unpaired)).await;
    connected.wait_for(Vec::is_empty).await.unwrap();
}

// L6: a host that moved is found at the address the device learned while connected, and the old one is kept.
#[tokio::test]
async fn a_moved_host_is_found_where_it_said() {
    let mut pair = Pair::make_paired().await;
    let phone = pair.connect();
    wait_for(&phone, LinkState::Connected).await;
    let moved = start_host(&pair.host_key, "127.0.0.1:0", &pair.devices).await;
    let (old, new) = (pair.address(), moved.address().to_string());
    assert_eq!(phone.learn_addresses(vec![new.clone()]), [new, old]);
    let mut connected = moved.subscribe_connected();
    drop(std::mem::replace(&mut pair.host, moved));
    let found = timeout(
        Duration::from_secs(5),
        connected.wait_for(|devices| !devices.is_empty()),
    );
    found.await.unwrap().unwrap();
}

// L7: a host that can't read its devices is tried again, never taken for one that removed this device.
#[tokio::test]
async fn a_host_that_cannot_read_its_devices_is_tried_again() {
    let key = DeviceKey::generate().unwrap();
    let host = start_host(key.bytes(), "127.0.0.1:0", &Arc::new(UnreadableDevices)).await;
    let phone = Client::start(ClientConfig {
        key: DeviceKey::generate().unwrap(),
        host_key: key.public_key().clone(),
        addresses: vec![host.address().to_string()],
    });
    wait_for(&phone.unwrap(), LinkState::Unreachable).await;
}

// L10: the device knows which address it is connected at, and can prove another one works without leaving it.
#[tokio::test]
async fn an_address_is_tried_beside_the_connection() {
    let pair = Pair::make_paired().await;
    let phone = pair.connect();
    wait_for(&phone, LinkState::Connected).await;
    assert_eq!(phone.connected_address(), Some(pair.address()));

    let other = start_host(&pair.host_key, "127.0.0.1:0", &pair.devices).await;
    let stranger = start_host(DeviceKey::generate().unwrap().bytes(), "127.0.0.1:0", &pair.devices).await;
    let (other, stranger) = (other.address().to_string(), stranger.address().to_string());
    assert_eq!(
        phone.try_address(|address| address == other).await,
        Err(Error::Unreachable)
    );
    phone.learn_addresses(vec![other.clone(), stranger.clone()]);
    assert_eq!(phone.try_address(|address| address == pair.address()).await, Ok(()));
    assert!(phone.try_address(|address| address == stranger).await.is_err());
    assert_eq!(phone.connected_address(), Some(pair.address()));
}
