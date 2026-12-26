//! Pairing this device with a computer.

use roci_link::{DeviceKey, PublicKey};
use roci_wire::ApiError;

use crate::error::convert_error;

/// What a computer's QR code says.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Invite {
    pub computer_name: String,
    /// The computer's public key: what this device trusts from now on.
    pub computer_key: String,
    /// Where it can be reached, the closest network first.
    pub addresses: Vec<String>,
    pub code: String,
}

/// A new private key for this device, to keep in its secure storage.
#[uniffi::export]
pub fn make_device_key() -> Result<Vec<u8>, ApiError> {
    let key = DeviceKey::generate().map_err(convert_error)?;
    Ok(key.bytes().to_vec())
}

/// The invite in a scanned or opened link (`scheme`: the app's own).
#[uniffi::export]
pub fn read_invite(link: String, scheme: String) -> Result<Invite, ApiError> {
    let invite = roci_link::Invite::read_link(&link, &scheme).map_err(convert_error)?;
    Ok(Invite {
        computer_name: invite.host_name,
        computer_key: invite.host_key.write_text(),
        addresses: invite.addresses,
        code: invite.code,
    })
}

/// Pairs this device, which the computer will list as `device_name`.
#[uniffi::export(async_runtime = "tokio")]
pub async fn pair_device(key: Vec<u8>, invite: Invite, device_name: String) -> Result<(), ApiError> {
    let key = DeviceKey::read_bytes(&key).map_err(convert_error)?;
    let invite = roci_link::Invite {
        host_name: invite.computer_name,
        host_key: PublicKey::read_text(&invite.computer_key).map_err(convert_error)?,
        addresses: invite.addresses,
        code: invite.code,
    };
    roci_link::pair(&key, &invite, &device_name)
        .await
        .map_err(convert_error)
}
