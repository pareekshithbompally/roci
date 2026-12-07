//! Hex app integration: its transcription models over loopback HTTP and one-way meeting sync. Hex keeps its files in
//! `<hex_data_dir>/hex/`, where `hex_data_dir` is the user's Application Support folder (the caller gives it).

mod client;
mod discovery;
mod events;
pub mod import;
mod meetings;

use std::path::Path;

use serde::Serialize;

use crate::{Error, Result};

pub use client::HexModel;
pub use events::{HexWatch, HexWatchState};
pub use meetings::{HexEntry, HexMeeting, HexMeetingDetail, HexNotes};

/// The language a Hex transcription runs in when none is given.
const DEFAULT_LANGUAGE: &str = "en";

/// Why a Hex call failed. Converted to `Error` at this module's edge; each message starts with a stable code the apps
/// key their copy on (`hex_not_running`, `hex_model_not_ready`, …).
#[derive(Debug)]
enum HexError {
    /// No discovery file, or nothing listening on its port.
    NotRunning,
    /// Hex.app isn't in /Applications or ~/Applications.
    NotInstalled,
    /// Hex speaks a local API version this client doesn't.
    Incompatible,
    /// Hex rejected the bearer token (stale discovery file).
    Unauthorized,
    /// The requested model isn't downloaded in Hex.
    ModelNotReady,
    /// Hex is dictating or shutting down.
    Busy,
    /// Hex refused the upload size.
    TooLarge,
    /// Any other refusal, with Hex's code or the transport error.
    Rejected(String),
}

impl From<HexError> for Error {
    fn from(error: HexError) -> Self {
        match error {
            HexError::NotRunning => Error::Unavailable("hex_not_running".into()),
            HexError::NotInstalled => Error::Unavailable("hex_not_installed".into()),
            HexError::Incompatible => Error::Unavailable("hex_incompatible".into()),
            HexError::Unauthorized => Error::Unavailable("hex_unauthorized".into()),
            HexError::ModelNotReady => Error::NotFound("hex_model_not_ready".into()),
            HexError::Busy => Error::Unavailable("hex_busy".into()),
            HexError::TooLarge => Error::InvalidInput("hex_too_large".into()),
            HexError::Rejected(detail) => Error::Network(format!("hex_rejected: {detail}")),
        }
    }
}

/// Whether Hex is running, and its models (installed or not).
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct HexStatus {
    pub running: bool,
    pub models: Vec<HexModel>,
}

/// Whether Hex is running, and its models (installed or not). Hex not running is a normal state. The bearer token
/// never leaves core.
pub async fn get_hex_status(hex_data_dir: &Path) -> Result<HexStatus> {
    let not_running = || HexStatus {
        running: false,
        models: Vec::new(),
    };
    let endpoint = match discovery::read_endpoint(hex_data_dir) {
        Err(HexError::NotRunning) => return Ok(not_running()),
        other => other?,
    };
    match client::list_models(&endpoint).await {
        Ok(models) => Ok(HexStatus { running: true, models }),
        Err(HexError::NotRunning) => Ok(not_running()),
        Err(error) => Err(error.into()),
    }
}

/// Transcribes one WAV with Hex's `model`, in `language` (`en` when None).
pub async fn transcribe_with_hex(
    hex_data_dir: &Path,
    wav: &[u8],
    model: &str,
    language: Option<&str>,
) -> Result<String> {
    if model.is_empty() {
        return Err(HexError::Rejected("missing model".into()).into());
    }
    let endpoint = discovery::read_endpoint(hex_data_dir)?;
    Ok(client::transcribe_wav(&endpoint, wav.to_vec(), model, language.unwrap_or(DEFAULT_LANGUAGE)).await?)
}

/// Every Hex meeting, newest first (Hex's CLI JSON, read-only).
pub async fn list_hex_meetings() -> Result<Vec<HexMeeting>> {
    Ok(meetings::list_all_meetings().await?)
}

/// One Hex meeting with its notes and full transcript.
pub async fn get_hex_meeting(id: &str) -> Result<HexMeetingDetail> {
    Ok(meetings::get_meeting_detail(id).await?)
}
