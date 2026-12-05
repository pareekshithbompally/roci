//! The on-device engine's settings (Settings › Providers › On this device › Memory): how long an unused model stays
//! loaded (`modelIdleMinutes`, which the old app could save as text) and llama-server's flags (`onDeviceEngine`). Each
//! unset one is at `EngineSettings::default()`.

use serde::{Deserialize, Serialize};

use super::keys::{SettingKey, read_object, read_scalar};
use super::patch::Patch;
use super::values::{SettingValues, get_value};
use crate::models::llama_server::EngineSettings;
use crate::{Error, Result};

/// Minutes an unused model stays loaded, as offered (0: until the app quits).
pub const IDLE_MINUTES_OPTIONS: [u64; 5] = [1, 2, 5, 15, 0];
/// Memory kept free for other apps, in MiB.
pub const MEMORY_MARGIN_MIB_OPTIONS: [u32; 4] = [512, 1024, 2048, 4096];
/// The prompt cache per model, in MiB (0: off).
pub const CACHE_RAM_MIB_OPTIONS: [u32; 6] = [0, 512, 1024, 2048, 4096, 8192];
/// Models loaded at once (0: as many as fit).
pub const MODELS_MAX_OPTIONS: [u32; 4] = [1, 2, 3, 0];

/// One change to the engine's settings; each value must be one of its options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineChange {
    SetIdleMinutes(u64),
    SetMemoryMarginMib(u32),
    SetCacheRamMib(u32),
    SetModelsMax(u32),
}

impl EngineChange {
    pub fn to_patches(self) -> Result<Vec<Patch>> {
        fn check<T: PartialEq + std::fmt::Display>(value: T, options: &[T], name: &str) -> Result<()> {
            if options.contains(&value) {
                Ok(())
            } else {
                Err(Error::InvalidInput(format!("{value} isn't one of the {name} options")))
            }
        }
        let engine = SettingKey::OnDeviceEngine;
        Ok(match self {
            EngineChange::SetIdleMinutes(minutes) => {
                check(minutes, &IDLE_MINUTES_OPTIONS, "idle minutes")?;
                vec![Patch::set(SettingKey::ModelIdleMinutes, minutes)]
            }
            EngineChange::SetMemoryMarginMib(mib) => {
                check(mib, &MEMORY_MARGIN_MIB_OPTIONS, "memory to keep free")?;
                vec![Patch::set_at(engine, &["memoryMarginMib"], mib)]
            }
            EngineChange::SetCacheRamMib(mib) => {
                check(mib, &CACHE_RAM_MIB_OPTIONS, "prompt cache")?;
                vec![Patch::set_at(engine, &["cacheRamMib"], mib)]
            }
            EngineChange::SetModelsMax(count) => {
                check(count, &MODELS_MAX_OPTIONS, "models at once")?;
                vec![Patch::set_at(engine, &["modelsMax"], count)]
            }
        })
    }
}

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
