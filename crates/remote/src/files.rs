//! Files between this device and the computer, a piece at a time.

use std::path::Path;

use roci_link::Subscription;
use roci_wire::{ApiError, FILE_PIECE, FilePiece};
use tokio::fs::{self, File};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use uuid::Uuid;

use crate::error::{convert_error, make_error};
use crate::remote::Remote;

fn convert_io(error: std::io::Error) -> ApiError {
    make_error("io", error)
}

/// Sends the file at `path`; returns where the computer keeps it.
pub(crate) async fn send_file(remote: &Remote, path: &Path, filename: &str) -> Result<String, ApiError> {
    let mut file = File::open(path).await.map_err(convert_io)?;
    let mut piece = FilePiece {
        upload: Uuid::new_v4().to_string(),
        filename: filename.to_owned(),
        offset: 0,
    };
    let mut kept_at = None;
    loop {
        let mut bytes = Vec::with_capacity(FILE_PIECE);
        let mut next = (&mut file).take(FILE_PIECE as u64);
        let read = next.read_to_end(&mut bytes).await.map_err(convert_io)?;
        if let (0, Some(kept_at)) = (read, kept_at) {
            return Ok(kept_at);
        }
        kept_at = Some(remote.send_piece(&piece, bytes).await?);
        piece.offset += read as u64;
    }
}

/// Writes the arriving pieces beside `destination`, and puts the file there once it is whole.
pub(crate) async fn receive_file(pieces: &Subscription, destination: &Path) -> Result<(), ApiError> {
    if let Some(folder) = destination.parent() {
        fs::create_dir_all(folder).await.map_err(convert_io)?;
    }
    let partial = destination.with_extension(format!("{}.partial", Uuid::new_v4()));
    let written = write_pieces(pieces, &partial).await;
    if written.is_err() {
        let _ = fs::remove_file(&partial).await;
        return written;
    }
    fs::rename(&partial, destination).await.map_err(convert_io)
}

async fn write_pieces(pieces: &Subscription, partial: &Path) -> Result<(), ApiError> {
    let mut file = File::create(partial).await.map_err(convert_io)?;
    while let Some(piece) = pieces.next_event().await.map_err(convert_error)? {
        file.write_all(&piece.bytes).await.map_err(convert_io)?;
    }
    file.flush().await.map_err(convert_io)
}
