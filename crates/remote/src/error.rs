//! The connection's failures as the one error the apps know, each with a stable code.

use roci_link::{Error, Refusal};
use roci_wire::ApiError;

pub(crate) fn make_error(code: &str, message: impl ToString) -> ApiError {
    ApiError::Failed {
        code: code.to_owned(),
        message: message.to_string(),
        recovery: None,
    }
}

/// Core's failure on this device, as the computer's would arrive.
pub(crate) fn convert_core_error(error: roci_core::Error) -> ApiError {
    make_error(error.code(), error)
}

/// `error` as the app hears it; an error the computer's backend answered with arrives as it was.
pub(crate) fn convert_error(error: Error) -> ApiError {
    let code = match &error {
        Error::Failed(failure) => {
            return serde_json::from_value(failure.0.clone()).unwrap_or_else(|_| make_error("internal", &error));
        }
        Error::Unreachable | Error::Connection(_) => "computer_unreachable",
        Error::Refused(refusal) => get_refusal_code(*refusal),
        Error::BadInvite => "bad_invite",
        Error::BadKey => "bad_device_key",
    };
    make_error(code, error)
}

fn get_refusal_code(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::Unpaired => "unpaired",
        Refusal::CodeSpent => "pairing_code_spent",
        Refusal::DeviceOutdated => "device_outdated",
        Refusal::HostOutdated => "computer_outdated",
        Refusal::Failed => "pairing_failed",
    }
}
