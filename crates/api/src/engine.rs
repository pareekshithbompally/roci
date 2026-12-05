//! The on-device engine's settings (Settings › Providers › On this device › Memory): how long an unused model stays
//! loaded (`modelIdleMinutes`) and llama-server's flags (`onDeviceEngine`). They are applied at startup and whenever
//! either is saved; llama-server takes new flags at its next start, so the app offers Restart while one is pending.

use std::collections::HashMap;

use tokio::sync::broadcast::error::RecvError;

use roci_core::events::Event;
use roci_core::models::llama_server;
use roci_core::settings::engine::read_engine_settings;
use roci_core::settings::{SettingKey, read_settings};
use roci_core::store::Store;

use crate::{ApiResult, Backend};

impl Backend {
    /// The engine was started with settings that have changed since: Restart applies them.
    pub async fn is_engine_restart_pending(&self) -> bool {
        let paths = self.store().paths().clone();
        tokio::task::spawn_blocking(move || llama_server::is_restart_pending(&paths))
            .await
            .unwrap_or(false)
    }

    /// Restarts the engine with the current settings; every loaded model is freed and loads again when next used.
    pub async fn restart_engine(&self) -> ApiResult<()> {
        let paths = self.store().paths().clone();
        tokio::task::spawn_blocking(move || llama_server::restart_server(&paths))
            .await
            .map_err(roci_core::Error::from)??;
        Ok(())
    }
}

/// Applies the engine settings now and after each change to either.
pub(crate) fn follow_engine_settings(store: &Store) {
    let mut events = store.events().subscribe_events();
    let store = store.clone();
    tokio::spawn(async move {
        apply(&store).await;
        loop {
            let reapply = match events.recv().await {
                Ok(Event::SettingChanged { key }) => {
                    matches!(
                        key,
                        SettingKey::ModelIdleMinutes | SettingKey::OnDeviceEngine | SettingKey::Personalization
                    )
                }
                Ok(_) => false,
                Err(RecvError::Lagged(_)) => true,
                Err(RecvError::Closed) => return,
            };
            if reapply {
                apply(&store).await;
            }
        }
    });
}

async fn apply(store: &Store) {
    let settings = match read_settings(store).await {
        Ok(saved) => read_engine_settings(&saved),
        Err(error) => {
            tracing::warn!("engine settings not read: {error}");
            return;
        }
    };
    roci_core::models::set_idle_minutes(settings.idle_minutes);
    let paths = store.paths().clone();
    // Each chat model's options: Model Tuning's, resolved over the maker's and Roci's defaults.
    let tuning = match read_settings(store).await {
        Ok(saved) => crate::personalization::make_server_tuning(
            &roci_core::settings::personalization::read_personalization(&saved),
        ),
        Err(_) => HashMap::new(),
    };
    let _ = tokio::task::spawn_blocking(move || llama_server::configure_server(&paths, settings, tuning)).await;
}
