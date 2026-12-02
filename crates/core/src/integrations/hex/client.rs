//! Loopback HTTP calls to Hex: list models, transcribe one WAV.

use std::sync::OnceLock;
use std::time::Duration;

use reqwest::{Client, Response, StatusCode, Url};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::HexError;
use super::discovery::Endpoint;

/// Loopback connects either succeed at once or nothing is listening.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
/// Model listing is a metadata read; anything slower means Hex is stuck.
const STATUS_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct HexModel {
    pub id: String,
    pub name: String,
    pub installed: bool,
}

#[derive(Deserialize)]
struct Transcription {
    transcript: String,
}

#[derive(Deserialize)]
struct ErrorBody {
    code: String,
}

/// The one client for Hex, with only a connect timeout (an upload may take long). A builder that fails falls back to
/// the default client.
pub(super) fn get_client() -> &'static Client {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .build()
            .unwrap_or_else(|error| {
                tracing::warn!("Hex client without its connect timeout: {error}");
                Client::new()
            })
    })
}

/// Maps a refused response to the error the app shows. Codes verified against Hex 3.4.0 (API 2).
fn classify_refusal(status: StatusCode, code: Option<String>) -> HexError {
    match (status.as_u16(), code.as_deref()) {
        (401, _) => HexError::Unauthorized,
        (409, Some("model-not-ready")) => HexError::ModelNotReady,
        (413, _) => HexError::TooLarge,
        (503, _) => HexError::Busy,
        (_, Some(code)) => HexError::Rejected(code.to_string()),
        (status, None) => HexError::Rejected(format!("http-{status}")),
    }
}

fn to_transport_error(error: reqwest::Error) -> HexError {
    if error.is_connect() {
        HexError::NotRunning
    } else {
        HexError::Rejected(error.to_string())
    }
}

/// Decodes a success body as `T`, or classifies a refusal by its status and `{"code"}` body.
async fn read_json<T: DeserializeOwned>(response: Response) -> Result<T, HexError> {
    let status = response.status();
    let bytes = response.bytes().await.map_err(to_transport_error)?;
    if !status.is_success() {
        let code = serde_json::from_slice::<ErrorBody>(&bytes).ok().map(|body| body.code);
        return Err(classify_refusal(status, code));
    }
    serde_json::from_slice(&bytes).map_err(|error| HexError::Rejected(format!("invalid-response: {error}")))
}

pub(super) async fn list_models(endpoint: &Endpoint) -> Result<Vec<HexModel>, HexError> {
    let response = get_client()
        .get(format!("{}/models", endpoint.base_url))
        .bearer_auth(&endpoint.token)
        .timeout(STATUS_TIMEOUT)
        .send()
        .await
        .map_err(to_transport_error)?;
    read_json(response).await
}

/// Sends one WAV with `Content-Length` (Hex refuses chunked uploads) and no overall timeout.
pub(super) async fn transcribe_wav(
    endpoint: &Endpoint,
    wav: Vec<u8>,
    model: &str,
    language: &str,
) -> Result<String, HexError> {
    let mut url = Url::parse(&format!("{}/transcriptions", endpoint.base_url))
        .map_err(|error| HexError::Rejected(error.to_string()))?;
    url.query_pairs_mut()
        .append_pair("model", model)
        .append_pair("language", language);
    let response = get_client()
        .post(url)
        .bearer_auth(&endpoint.token)
        .header(reqwest::header::CONTENT_TYPE, "audio/wav")
        .body(wav)
        .send()
        .await
        .map_err(to_transport_error)?;
    let body: Transcription = read_json(response).await?;
    Ok(body.transcript)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(s: &str) -> Option<String> {
        Some(s.to_string())
    }

    #[test]
    fn maps_hex_refusals() {
        assert!(matches!(
            classify_refusal(StatusCode::UNAUTHORIZED, None),
            HexError::Unauthorized
        ));
        assert!(matches!(
            classify_refusal(StatusCode::CONFLICT, code("model-not-ready")),
            HexError::ModelNotReady
        ));
        assert!(matches!(
            classify_refusal(StatusCode::PAYLOAD_TOO_LARGE, code("resource-exhausted")),
            HexError::TooLarge
        ));
        assert!(matches!(
            classify_refusal(StatusCode::SERVICE_UNAVAILABLE, code("shutting-down")),
            HexError::Busy
        ));
    }

    /// Live check against the running Hex (opt-in): `HEX_LIVE_WAV=<16 kHz WAV> cargo test hex_live -- --ignored`.
    #[tokio::test]
    #[ignore = "needs the Hex app running"]
    async fn hex_live_models_and_transcribe() {
        let data_dir = std::path::PathBuf::from(std::env::var("HOME").unwrap()).join("Library/Application Support");
        let endpoint = super::super::discovery::read_endpoint(&data_dir).expect("Hex running");
        let installed: Vec<String> = list_models(&endpoint)
            .await
            .unwrap()
            .into_iter()
            .filter(|m| m.installed)
            .map(|m| m.id)
            .collect();
        println!("installed models: {installed:?}");
        let wav = std::fs::read(std::env::var("HEX_LIVE_WAV").unwrap()).unwrap();
        let text = transcribe_wav(&endpoint, wav.clone(), &installed[0], "en")
            .await
            .unwrap();
        println!("transcript: {text}");
        assert!(!text.is_empty());
        let missing = transcribe_wav(&endpoint, wav, "parakeet_v3", "en").await;
        println!("uninstalled model -> {missing:?}");
        assert!(matches!(missing, Err(HexError::ModelNotReady)));
    }

    #[test]
    fn keeps_unknown_codes() {
        match classify_refusal(StatusCode::CONFLICT, code("subscriber-busy")) {
            HexError::Rejected(c) => assert_eq!(c, "subscriber-busy"),
            other => panic!("unexpected {other:?}"),
        }
        match classify_refusal(StatusCode::INTERNAL_SERVER_ERROR, None) {
            HexError::Rejected(c) => assert_eq!(c, "http-500"),
            other => panic!("unexpected {other:?}"),
        }
    }
}
