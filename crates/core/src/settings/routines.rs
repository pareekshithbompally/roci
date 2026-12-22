//! What every routine keeps to: Pause All, and the limits in Settings › General.

use serde::{Deserialize, Serialize};

use super::keys::{SettingKey, read_object};
use super::patch::Patch;
use super::values::{SettingValues, get_value};
use crate::{Error, Result};

/// The choices Settings offers for each limit.
pub const TOOL_CALL_OPTIONS: [u32; 4] = [10, 20, 40, 80];
pub const MINUTE_OPTIONS: [u32; 4] = [5, 10, 20, 30];
pub const DAILY_COST_OPTIONS: [u32; 5] = [1, 2, 5, 10, 20];

/// `routines` as stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RoutineSettings {
    pub paused: bool,
    /// Per run.
    pub max_tool_calls: u32,
    /// Per run.
    pub max_minutes: u32,
    /// What all runs may cost in a day, in dollars; models with no known price aren't counted.
    pub daily_cost: u32,
}

impl Default for RoutineSettings {
    fn default() -> Self {
        Self {
            paused: false,
            max_tool_calls: 20,
            max_minutes: 10,
            daily_cost: 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoutineSettingsChange {
    SetPaused(bool),
    /// One of `TOOL_CALL_OPTIONS`.
    SetMaxToolCalls(u32),
    /// One of `MINUTE_OPTIONS`.
    SetMaxMinutes(u32),
    /// One of `DAILY_COST_OPTIONS`.
    SetDailyCost(u32),
}

impl RoutineSettingsChange {
    pub fn to_patches(self) -> Result<Vec<Patch>> {
        let limit = |field: &'static str, value: u32, options: &[u32]| {
            if !options.contains(&value) {
                return Err(Error::InvalidInput(format!(
                    "{field} is one of {options:?}, not {value}"
                )));
            }
            Ok(vec![Patch::set_at(SettingKey::Routines, &[field], value)])
        };
        match self {
            Self::SetPaused(paused) => Ok(vec![Patch::set_at(SettingKey::Routines, &["paused"], paused)]),
            Self::SetMaxToolCalls(calls) => limit("maxToolCalls", calls, &TOOL_CALL_OPTIONS),
            Self::SetMaxMinutes(minutes) => limit("maxMinutes", minutes, &MINUTE_OPTIONS),
            Self::SetDailyCost(dollars) => limit("dailyCost", dollars, &DAILY_COST_OPTIONS),
        }
    }
}

pub fn read_routine_settings(settings: &SettingValues) -> RoutineSettings {
    read_object(get_value(settings, SettingKey::Routines))
}
