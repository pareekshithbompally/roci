//! The devices paired with this computer, and what it keeps for them: its own key, the port it listens on, staying awake.

use serde::{Deserialize, Serialize};

use super::keys::SettingKey;
use super::patch::Patch;
use super::values::{SettingValues, get_value};
use crate::Result;

/// A device that may use this computer's backend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairedDevice {
    /// Its public key as text: who it is.
    pub id: String,
    pub name: String,
    pub paired_at: i64,
    pub last_seen_at: i64,
}

/// What pairing keeps.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Pairing {
    /// This computer's private key, sealed as API keys are.
    pub sealed_key: Option<String>,
    /// The port paired devices know; None until it first listened.
    pub port: Option<u16>,
    pub devices: Vec<PairedDevice>,
    /// This computer doesn't sleep on its own while plugged in, so its devices can reach it.
    pub keep_awake: bool,
}

/// One change to what pairing keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairingChange {
    SetKey {
        sealed: String,
    },
    SetPort {
        port: u16,
    },
    /// A device paired now; pairing again replaces its row.
    AddDevice {
        device: PairedDevice,
    },
    RemoveDevice {
        id: String,
    },
    SetKeepAwake {
        on: bool,
    },
    NoteSeen {
        id: String,
        at: i64,
    },
}

impl PairingChange {
    pub fn to_patches(self, saved: &Pairing) -> Result<Vec<Patch>> {
        let key = SettingKey::Pairing;
        let mut devices = saved.devices.clone();
        match self {
            Self::SetKey { sealed } => return Ok(vec![Patch::set_at(key, &["sealedKey"], sealed)]),
            Self::SetPort { port } => return Ok(vec![Patch::set_at(key, &["port"], port)]),
            Self::SetKeepAwake { on } => return Ok(vec![Patch::set_at(key, &["keepAwake"], on)]),
            Self::AddDevice { device } => {
                devices.retain(|kept| kept.id != device.id);
                devices.push(device);
            }
            Self::RemoveDevice { id } => devices.retain(|kept| kept.id != id),
            Self::NoteSeen { id, at } => {
                for device in devices.iter_mut().filter(|device| device.id == id) {
                    device.last_seen_at = at;
                }
            }
        }
        Ok(vec![Patch::set_at(key, &["devices"], devices)])
    }
}

/// What is saved; nothing paired while none that can be read is.
pub fn read_pairing(settings: &SettingValues) -> Pairing {
    get_value(settings, SettingKey::Pairing)
        .and_then(|value| Pairing::deserialize(value).ok())
        .unwrap_or_default()
}
