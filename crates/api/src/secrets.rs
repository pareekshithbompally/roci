//! Secrets: providers' API keys, sealed under the Keychain item's key in their rows (core::secrets); saved by
//! `update_providers`. Reading or saving one is the first time the Keychain is touched in a run.

use crate::{ApiResult, Backend};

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
}
