//! What crosses the wire: a small JSON head and, for files, its bytes.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::{Error, Failure, Refusal};

/// The wire's version: raised only when an older app could misread the new one.
pub const PROTOCOL: u32 = 1;

/// The longest JSON head either end reads.
const MAX_HEAD: usize = 32 * 1024 * 1024;
/// The longest run of bytes beside it: files cross in pieces, so nothing else waits long.
const MAX_BODY: usize = 1024 * 1024;

/// A call's arguments, its answer, or one event: JSON, and bytes when it carries part of a file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Payload {
    pub value: Value,
    pub bytes: Vec<u8>,
}

impl From<Value> for Payload {
    fn from(value: Value) -> Self {
        Self {
            value,
            bytes: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Head {
    /// A paired device's first words.
    Connect {
        protocol: u32,
    },
    /// A new device's first words.
    Pair {
        protocol: u32,
        code: String,
        name: String,
    },
    /// The host's answer to either.
    Welcome {
        host_name: String,
    },
    Refused {
        refusal: Refusal,
    },
    Call {
        id: u64,
        method: String,
        value: Value,
    },
    /// The device's next piece for call `id`, in the order sent. An older host would hang up on it.
    Input {
        id: u64,
        value: Value,
    },
    /// Stops call `id`'s stream.
    Cancel {
        id: u64,
    },
    /// Call `id`'s one answer.
    Answer {
        id: u64,
        value: Value,
    },
    /// Call `id`'s next event.
    Event {
        id: u64,
        value: Value,
    },
    /// Call `id`'s stream is over.
    End {
        id: u64,
    },
    Failed {
        id: u64,
        failure: Failure,
    },
    Ping,
    Pong,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Frame {
    pub head: Head,
    pub bytes: Vec<u8>,
}

impl From<Head> for Frame {
    fn from(head: Head) -> Self {
        Self {
            head,
            bytes: Vec::new(),
        }
    }
}

fn check_length(length: usize, most: usize) -> Result<(), Error> {
    if length > most {
        return Err(Error::Connection(format!("a frame of {length} bytes is over {most}")));
    }
    Ok(())
}

pub(crate) async fn read_frame(reader: &mut (impl AsyncRead + Unpin)) -> Result<Frame, Error> {
    let head_length = reader.read_u32().await? as usize;
    let body_length = reader.read_u32().await? as usize;
    check_length(head_length, MAX_HEAD)?;
    check_length(body_length, MAX_BODY)?;
    let mut head = vec![0; head_length];
    reader.read_exact(&mut head).await?;
    let mut bytes = vec![0; body_length];
    reader.read_exact(&mut bytes).await?;
    let head = serde_json::from_slice(&head).map_err(|error| Error::Connection(error.to_string()))?;
    Ok(Frame { head, bytes })
}

pub(crate) async fn write_frame(writer: &mut (impl AsyncWrite + Unpin), frame: &Frame) -> Result<(), Error> {
    let head = serde_json::to_vec(&frame.head).map_err(|error| Error::Connection(error.to_string()))?;
    check_length(head.len(), MAX_HEAD)?;
    check_length(frame.bytes.len(), MAX_BODY)?;
    let mut packet = Vec::with_capacity(8 + head.len() + frame.bytes.len());
    packet.extend_from_slice(&(head.len() as u32).to_be_bytes());
    packet.extend_from_slice(&(frame.bytes.len() as u32).to_be_bytes());
    packet.extend_from_slice(&head);
    packet.extend_from_slice(&frame.bytes);
    writer.write_all(&packet).await?;
    writer.flush().await?;
    Ok(())
}
