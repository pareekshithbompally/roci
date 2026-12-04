//! Transcription through the running Hex app (`integrations::hex`): its downloaded models, the one used when none is
//! chosen, and what each of its refusals tells the user.

use std::path::Path;

use crate::integrations::hex::{HexModel, HexStatus, get_hex_status};
use crate::{Error, Recovery, Result};

/// Hex's downloaded models; none when Hex isn't known to run.
pub fn list_installed_hex_models(status: Option<&HexStatus>) -> Vec<&HexModel> {
    status
        .map(|s| s.models.iter().filter(|m| m.installed).collect())
        .unwrap_or_default()
}

/// The model Hex uses when none is chosen: its first downloaded one.
pub async fn find_default_hex_model(hex_data_dir: &Path) -> Result<String> {
    let status = get_hex_status(hex_data_dir).await?;
    list_installed_hex_models(Some(&status))
        .first()
        .map(|m| m.id.clone())
        .ok_or_else(|| {
            Error::setup_required(
                Recovery::Retry,
                "Hex isn't running or has no downloaded model. Open Hex, then retry.",
            )
        })
}

/// A Hex refusal as the user reads it, keeping its kind; anything else passes through. `integrations::hex` names each
/// refusal by a stable code (`hex_not_running`, …).
pub fn describe_hex_error(error: Error, model: &str) -> Error {
    let code = match &error {
        Error::Unavailable(code) | Error::NotFound(code) | Error::InvalidInput(code) | Error::Network(code) => {
            code.as_str()
        }
        _ => return error,
    };
    let copy = match code {
        "hex_not_running" => "Hex isn't running. Open Hex, then retry.".to_string(),
        "hex_not_installed" => "Hex isn't installed in Applications.".to_string(),
        "hex_unauthorized" => "Hex rejected this app's request. Restart Hex, then retry.".to_string(),
        "hex_model_not_ready" => format!("{model} isn't downloaded in Hex. Download it in Hex › Models."),
        "hex_busy" => "Hex is busy. Retry when it's done.".to_string(),
        "hex_incompatible" => "This Hex version isn't supported. Update Hex.".to_string(),
        "hex_too_large" => "Hex couldn't transcribe this audio (too-large).".to_string(),
        other => match other.strip_prefix("hex_rejected: ") {
            Some(detail) => format!("Hex couldn't transcribe this audio ({detail})."),
            None => return error,
        },
    };
    match error {
        Error::NotFound(_) => Error::NotFound(copy),
        Error::InvalidInput(_) => Error::InvalidInput(copy),
        Error::Network(_) => Error::Network(copy),
        _ => Error::Unavailable(copy),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_reads_as_what_to_do() {
        let error = describe_hex_error(Error::NotFound("hex_model_not_ready".into()), "parakeet");
        assert_eq!(
            error.to_string(),
            "not found: parakeet isn't downloaded in Hex. Download it in Hex › Models."
        );
        let error = describe_hex_error(Error::Network("hex_rejected: http-500".into()), "parakeet");
        assert_eq!(
            error.to_string(),
            "network: Hex couldn't transcribe this audio (http-500)."
        );
        let other = describe_hex_error(Error::Cancelled, "parakeet");
        assert!(matches!(other, Error::Cancelled));
    }

    #[test]
    fn only_downloaded_models_count() {
        let status = HexStatus {
            running: true,
            models: vec![
                HexModel {
                    id: "a".into(),
                    name: "A".into(),
                    installed: false,
                },
                HexModel {
                    id: "b".into(),
                    name: "B".into(),
                    installed: true,
                },
            ],
        };
        let installed = list_installed_hex_models(Some(&status));
        assert_eq!(installed.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), vec!["b"]);
        assert!(list_installed_hex_models(None).is_empty());
    }
}
