//! A paired device's connection to the computer it works through: keys, pairing, frames, and both ends (docs/adr/0044).

mod client;
mod connection;
mod error;
mod frame;
mod host;
mod invite;
mod key;
mod tls;

pub use client::{Client, ClientConfig, LinkState, pair};
pub use connection::Subscription;
pub use error::{Error, Failure, Refusal};
pub use frame::{PROTOCOL, Payload};
pub use host::{Devices, Host, HostConfig, PairedDevice, Reply, ReplyStream, Request, Service};
pub use invite::{CODE_LIFE, Invite};
pub use key::{DeviceKey, PublicKey};
