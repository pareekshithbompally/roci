//! The devices paired with this computer, and the key and port it is known by.

use roci_core::events::Event;
use roci_core::settings::pairing::{Pairing, PairingChange, read_pairing};
use roci_core::settings::{SettingKey, read_settings};

use crate::{ApiResult, Backend};

impl Backend {
    /// What pairing keeps.
    pub async fn get_pairing(&self) -> ApiResult<Pairing> {
        Ok(read_pairing(&read_settings(self.store()).await?))
    }

    pub async fn update_pairing(&self, change: PairingChange) -> ApiResult<()> {
        Ok(roci_core::settings::update_pairing(self.store(), change).await?)
    }

    /// This computer's networks changed: whoever shows or uses where it can be reached asks again.
    pub fn report_reach_changed(&self) {
        let key = SettingKey::Pairing;
        self.store().events().send_event(Event::SettingChanged { key });
    }

    /// This computer's private key, as text; None until one was made.
    pub async fn read_pairing_key(&self) -> ApiResult<Option<String>> {
        let Some(sealed) = self.get_pairing().await?.sealed_key else {
            return Ok(None);
        };
        Ok(Some(self.store().secrets().open_text(&sealed)?))
    }

    /// Keeps this computer's private key, sealed.
    pub async fn save_pairing_key(&self, key: &str) -> ApiResult<()> {
        let sealed = self.store().secrets().seal_text(key)?;
        self.update_pairing(PairingChange::SetKey { sealed }).await
    }
}
