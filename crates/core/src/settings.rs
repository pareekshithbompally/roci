//! Settings: the key-value settings and the AI provider rows.
//!
//! The submodules' functions take a connection. The ones here take the store: setting a value announces it, and a
//! provider's key is sealed and opened with the store's secrets.

pub mod providers;
pub mod values;

use crate::Result;
use crate::events::Event;
use crate::store::Store;
use providers::{ProviderRow, ProviderUpsertInput};
use values::SettingsSetInput;

/// Saves a setting, then announces it.
pub async fn set_setting(store: &Store, input: SettingsSetInput) -> Result<()> {
    let key = input.key.clone();
    store
        .run_blocking(move |conn| values::set_setting(conn, &input))
        .await?;
    store.events().send_event(Event::SettingChanged { key });
    Ok(())
}

/// Every provider, each with its API key opened.
pub async fn list_providers(store: &Store) -> Result<Vec<ProviderRow>> {
    let sealer = store.clone();
    store
        .run_blocking(move |conn| providers::list_providers(conn, sealer.secrets()))
        .await
}

/// Saves a provider, its API key sealed into its row.
pub async fn save_provider(store: &Store, input: ProviderUpsertInput) -> Result<()> {
    let sealer = store.clone();
    store
        .run_blocking(move |conn| providers::save_provider(conn, sealer.secrets(), input))
        .await
}
