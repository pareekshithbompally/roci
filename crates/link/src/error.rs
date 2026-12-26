//! What can go wrong between the two ends.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A call the host's app answered with an error, passed through as it wrote it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Failure(pub Value);

/// Why the host turned a device away.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// The device was never paired, or was removed.
    Unpaired,
    /// The pairing code was used, replaced or ran out.
    CodeSpent,
    /// The device's app is older than the host's.
    DeviceOutdated,
    /// The host's app is older than the device's.
    HostOutdated,
    /// The host couldn't read or save its paired devices.
    Failed,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Error {
    /// No address answered, or the connection ended before the answer came.
    #[error("the computer can't be reached")]
    Unreachable,
    #[error("refused: {0:?}")]
    Refused(Refusal),
    /// The host's app answered with an error.
    #[error("failed: {0:?}")]
    Failed(Failure),
    #[error("not a pairing link")]
    BadInvite,
    #[error("the device's key can't be read")]
    BadKey,
    #[error("connection: {0}")]
    Connection(String),
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Connection(error.to_string())
    }
}

impl From<rustls::Error> for Error {
    fn from(error: rustls::Error) -> Self {
        Self::Connection(error.to_string())
    }
}
