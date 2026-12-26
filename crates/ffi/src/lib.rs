//! UniFFI exports of the API for the Swift apps.

mod backend;
mod error;
mod pairing;
mod platform;
mod streams;
mod types;

use std::path::Path;
use std::sync::Arc;

pub use backend::{Backend, BackendConfig};
pub use error::{AppleModelError, AppleSpeechError, PlatformError};
pub use pairing::{PairedDevice, PairingHost, PairingInvite};
pub use platform::{
    AppLauncher, AppleOnDeviceModel, AppleSpeech, AppleTextSink, AudioListener, CalendarSource, DocumentReader,
    DuplexAudio, Notifier, PairingNetwork,
};
pub use streams::{ChatStream, ConversationStream, DictationLevelsStream, EventStream};
pub use types::*;

uniffi::setup_scaffolding!("backend");

/// Sends the backend's logs to `<logs>/<file_name>`. Call once, before `Backend::start`.
#[uniffi::export]
pub fn start_logging(logs: String, file_name: String) -> Result<(), ApiError> {
    Ok(roci_api::start_logging(Path::new(&logs), &file_name)?)
}

/// Relays a coding agent's stdio to the app's MCP socket.
#[uniffi::export]
pub fn run_mcp_relay(app_data: String, launcher: Arc<dyn AppLauncher>) -> Result<(), ApiError> {
    Ok(roci_api::run_mcp_relay(Path::new(&app_data), || {
        launcher
            .launch_app()
            .map_err(|error| roci_ai::Error::Mcp(error.to_string()))
    })?)
}

/// What one of the app's links asks for (`scheme`: the app's own, from its bundle); None for any other URL.
#[uniffi::export]
pub fn parse_url_action(url: String, scheme: String) -> Option<UrlAction> {
    roci_core::integrations::url_actions::parse_url_action(&url, &scheme).map(Into::into)
}

/// The app's links for other apps, in the order Settings › Integrations lists them, built with the app's `scheme`.
#[uniffi::export]
pub fn list_url_action_links(scheme: String) -> Vec<UrlActionLink> {
    roci_core::integrations::url_actions::list_url_action_links(&scheme)
        .into_iter()
        .map(|(kind, link)| UrlActionLink {
            kind: kind.into(),
            link,
        })
        .collect()
}

/// Why a model price's fields can't be saved, checked as the user types; None when they can (all empty clears it).
#[uniffi::export]
pub fn check_model_price(
    input_per_1m: Option<f64>,
    output_per_1m: Option<f64>,
    per_minute: Option<f64>,
) -> Option<PriceProblem> {
    use roci_core::settings::providers::{PriceProblem as P, make_saved_price};
    make_saved_price(input_per_1m, output_per_1m, per_minute)
        .err()
        .map(|problem| match problem {
            P::NegativeRate => PriceProblem::NegativeRate,
            P::RatesApart => PriceProblem::RatesApart,
        })
}
