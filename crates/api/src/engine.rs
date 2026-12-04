//! The on-device engine's settings (Settings › Providers › On this device › Memory): how long an unused model stays
//! loaded (`modelIdleMinutes`) and llama-server's flags (`onDeviceEngine`). They are applied at startup and whenever
//! either is saved; llama-server takes new flags at its next start, so the app offers Restart while one is pending.

use std::collections::HashMap;

use serde::Deserialize;
use tokio::sync::broadcast::error::RecvError;

use roci_core::events::Event;
use roci_core::models::llama_server::{self, EngineSettings};
use roci_core::settings::values;
use roci_core::store::Store;

use crate::{ApiResult, Backend};

const IDLE_SETTING: &str = "modelIdleMinutes";
const ENGINE_SETTING: &str = "onDeviceEngine";

/// `onDeviceEngine` as the old app saved it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EngineSetting {
    memory_margin_mib: Option<u32>,
    cache_ram_mib: Option<u32>,
    models_max: Option<u32>,
}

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
                Ok(Event::SettingChanged { key }) => key == IDLE_SETTING || key == ENGINE_SETTING,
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
    let read = store
        .run_blocking(|conn| {
            Ok((
                values::get_setting(conn, IDLE_SETTING)?,
                values::get_setting(conn, ENGINE_SETTING)?,
            ))
        })
        .await;
    let (idle, engine) = match read {
        Ok(values) => values,
        Err(error) => {
            tracing::warn!("engine settings not read: {error}");
            return;
        }
    };
    let settings = read_engine_settings(idle.as_deref(), engine.as_deref());
    roci_core::models::set_idle_minutes(settings.idle_minutes);
    let paths = store.paths().clone();
    // Chat models' own options (Model Tuning) join here when Personalization sets them.
    let _ = tokio::task::spawn_blocking(move || llama_server::configure_server(&paths, settings, HashMap::new())).await;
}

/// The settings as saved, each missing one at its default.
fn read_engine_settings(idle: Option<&str>, engine: Option<&str>) -> EngineSettings {
    let defaults = EngineSettings::default();
    let engine: Option<EngineSetting> = engine.and_then(|text| serde_json::from_str(text).ok());
    EngineSettings {
        idle_minutes: idle
            .and_then(|text| text.trim().parse().ok())
            .unwrap_or(defaults.idle_minutes),
        memory_margin_mib: engine
            .as_ref()
            .and_then(|e| e.memory_margin_mib)
            .unwrap_or(defaults.memory_margin_mib),
        cache_ram_mib: engine
            .as_ref()
            .and_then(|e| e.cache_ram_mib)
            .unwrap_or(defaults.cache_ram_mib),
        models_max: engine
            .as_ref()
            .and_then(|e| e.models_max)
            .unwrap_or(defaults.models_max),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_settings_take_the_defaults() {
        let settings = read_engine_settings(None, None);
        assert_eq!(settings.idle_minutes, 5);
        assert_eq!(settings.memory_margin_mib, 1024);
    }

    #[test]
    fn saved_settings_are_read_as_the_old_app_wrote_them() {
        let settings = read_engine_settings(Some("15"), Some(r#"{"memoryMarginMib": 2048, "modelsMax": 2}"#));
        assert_eq!(settings.idle_minutes, 15);
        assert_eq!(settings.memory_margin_mib, 2048);
        assert_eq!(settings.cache_ram_mib, 1024);
        assert_eq!(settings.models_max, 2);
    }
}
