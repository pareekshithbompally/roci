//! The on-device engine's settings (Settings › Providers › On this device › Memory): how long an unused model stays
//! loaded (`modelIdleMinutes`, which the old app could save as text) and llama-server's flags (`onDeviceEngine`). Each
//! unset one is at `EngineSettings::default()`.

use serde::{Deserialize, Serialize};

use super::keys::{SettingKey, read_object, read_scalar};
use super::values::{SettingValues, get_value};
use crate::models::llama_server::EngineSettings;

/// `onDeviceEngine` as stored: only what the user set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct StoredEngine {
    memory_margin_mib: Option<u32>,
    cache_ram_mib: Option<u32>,
    models_max: Option<u32>,
}

/// The engine settings as saved, each unset one at its default.
pub fn read_engine_settings(settings: &SettingValues) -> EngineSettings {
    let defaults = EngineSettings::default();
    let engine: StoredEngine = read_object(get_value(settings, SettingKey::OnDeviceEngine));
    EngineSettings {
        idle_minutes: read_scalar(get_value(settings, SettingKey::ModelIdleMinutes)).unwrap_or(defaults.idle_minutes),
        memory_margin_mib: engine.memory_margin_mib.unwrap_or(defaults.memory_margin_mib),
        cache_ram_mib: engine.cache_ram_mib.unwrap_or(defaults.cache_ram_mib),
        models_max: engine.models_max.unwrap_or(defaults.models_max),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn missing_settings_take_the_defaults() {
        let settings = read_engine_settings(&SettingValues::new());
        assert_eq!(settings.idle_minutes, 5);
        assert_eq!(settings.memory_margin_mib, 1024);
    }

    #[test]
    fn saved_settings_are_read_as_the_old_app_wrote_them() {
        let mut values = SettingValues::new();
        values.insert("modelIdleMinutes".into(), json!("15"));
        values.insert(
            "onDeviceEngine".into(),
            json!({ "memoryMarginMib": 2048, "modelsMax": 2 }),
        );
        let settings = read_engine_settings(&values);
        assert_eq!(settings.idle_minutes, 15);
        assert_eq!(settings.memory_margin_mib, 2048);
        assert_eq!(settings.cache_ram_mib, 1024);
        assert_eq!(settings.models_max, 2);
    }
}
