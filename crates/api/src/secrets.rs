//! Secrets: providers' API keys, sealed under the Keychain item's key in their rows (core::secrets). Reading or saving
//! one is the first time the Keychain is touched in a run.

use roci_core::secrets::write_key_in_settings;
use roci_core::settings::providers::ProviderUpsertInput;

use crate::{ApiError, ApiResult, Backend};

impl Backend {
    /// A provider's API key, opened; None when it has none.
    pub async fn get_api_key(&self, provider: String) -> ApiResult<Option<String>> {
        let rows = roci_core::settings::list_providers(self.store()).await?;
        Ok(rows
            .into_iter()
            .find(|row| row.provider == provider)
            .and_then(|row| row.api_key)
            .filter(|key| !key.is_empty()))
    }

    /// Saves a provider's API key (sealed into its row), keeping the row's other fields; an empty key removes it. A
    /// provider with no row yet gets one, inactive.
    pub async fn set_api_key(&self, provider: String, api_key: String) -> ApiResult<()> {
        if provider.is_empty() {
            return Err(ApiError::new("invalid_input", "a provider is needed"));
        }
        let rows = roci_core::settings::list_providers(self.store()).await?;
        let saved = rows.into_iter().find(|row| row.provider == provider);
        let input = ProviderUpsertInput {
            active: saved.as_ref().map(|row| row.active),
            base_url: saved.as_ref().and_then(|row| row.base_url.clone()),
            // The settings' API-key field holds the opened key: it takes the new one, so an empty key isn't read back
            // from it.
            data: write_key_in_settings(saved.and_then(|row| row.data), &api_key),
            provider,
            api_key: Some(api_key),
        };
        Ok(roci_core::settings::save_provider(self.store(), input).await?)
    }
}
