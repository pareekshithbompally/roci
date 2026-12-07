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

/// The settings the engine runs with: its own (idle time, memory) and each chat model's tuning.
struct EngineRun {
    engine: llama_server::EngineSettings,
    tuning: HashMap<String, llama_server::ModelOptions>,
}

/// A saved setting the engine runs with: idle time, its memory settings, or Model Tuning (in Personalization).
fn is_engine_setting(key: SettingKey) -> bool {
    matches!(
        key,
        SettingKey::ModelIdleMinutes | SettingKey::OnDeviceEngine | SettingKey::Personalization
    )
}

/// Applies the engine settings now and after each change to one of them.
pub(crate) fn follow_engine_settings(store: &Store) {
    let mut events = store.events().subscribe_events();
    let store = store.clone();
    tokio::spawn(async move {
        apply(&store).await;
        loop {
            let reapply = match events.recv().await {
                Ok(Event::SettingChanged { key }) => is_engine_setting(key),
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

/// What the engine should run with, from the saved settings; None when they can't be read.
async fn read_engine_run(store: &Store) -> Option<EngineRun> {
    let saved = read_settings(store)
        .await
        .inspect_err(|error| tracing::warn!("engine settings not read: {error}"))
        .ok()?;
    Some(EngineRun {
        engine: read_engine_settings(&saved),
        // Each chat model's options: Model Tuning's, resolved over the maker's and Roci's defaults.
        tuning: crate::personalization::make_server_tuning(
            &roci_core::settings::personalization::read_personalization(&saved),
        ),
    })
}

async fn apply(store: &Store) {
    let Some(run) = read_engine_run(store).await else {
        return;
    };
    roci_core::models::set_idle_minutes(run.engine.idle_minutes);
    let paths = store.paths().clone();
    let _ = tokio::task::spawn_blocking(move || llama_server::configure_server(&paths, run.engine, run.tuning)).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::start_test_backend;
    use roci_core::settings::engine::EngineChange;

    // T1: a saved idle time or memory setting doesn't reach what the engine runs with (or a change to it isn't
    // followed), so the engine keeps its old flags.
    #[tokio::test]
    async fn engine_settings_reach_what_the_engine_runs_with() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_test_backend(dir.path()).await;
        backend.update_engine(EngineChange::SetIdleMinutes(15)).await.unwrap();
        backend.update_engine(EngineChange::SetModelsMax(2)).await.unwrap();
        backend.update_engine(EngineChange::SetCacheRamMib(512)).await.unwrap();
        let run = read_engine_run(backend.store()).await.unwrap();
        let engine = run.engine;
        assert_eq!(
            (engine.idle_minutes, engine.models_max, engine.cache_ram_mib),
            (15, 2, 512)
        );
        for key in [
            SettingKey::ModelIdleMinutes,
            SettingKey::OnDeviceEngine,
            SettingKey::Personalization,
        ] {
            assert!(is_engine_setting(key), "{key:?}");
        }
        assert!(!is_engine_setting(SettingKey::ShowModelAvatars));
    }
}
