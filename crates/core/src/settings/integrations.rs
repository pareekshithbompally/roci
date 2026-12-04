//! The integration switches (Settings › Integrations, and Apple Intelligence under Providers): one stored object per
//! integration, `{ enabled }`, with the fields some carry (Notes' `since`, Reminders' `listId`).

use serde::{Deserialize, Serialize};

use super::keys::{SettingKey, read_object};
use super::patch::Patch;
use super::values::{SettingValues, get_value};
use crate::{Result, now_ms};

/// Each integration with a switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationKind {
    AppleIntelligence,
    Calendar,
    Reminders,
    AppleNotes,
    Spotlight,
    Hex,
}

impl IntegrationKind {
    pub const fn key(self) -> SettingKey {
        match self {
            IntegrationKind::AppleIntelligence => SettingKey::AppleIntelligenceIntegration,
            IntegrationKind::Calendar => SettingKey::CalendarIntegration,
            IntegrationKind::Reminders => SettingKey::RemindersIntegration,
            IntegrationKind::AppleNotes => SettingKey::AppleNotesIntegration,
            IntegrationKind::Spotlight => SettingKey::SpotlightIntegration,
            IntegrationKind::Hex => SettingKey::HexIntegration,
        }
    }
}

/// An integration's stored object.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct IntegrationSetting {
    pub enabled: bool,
    /// Apple Notes: Unix ms it was turned on; meetings from before aren't sent.
    pub since: Option<i64>,
    /// Reminders: the list synced with.
    pub list_id: Option<String>,
}

/// One change to an integration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntegrationChange {
    /// Turning Apple Notes on also saves when (`since`).
    SetEnabled(bool),
    /// Reminders' list (None: none chosen yet).
    SetListId(Option<String>),
}

impl IntegrationChange {
    pub fn to_patches(&self, kind: IntegrationKind) -> Result<Vec<Patch>> {
        let key = kind.key();
        Ok(match self {
            IntegrationChange::SetEnabled(on) => {
                let mut patches = vec![Patch::set_at(key, &["enabled"], on)];
                if *on && kind == IntegrationKind::AppleNotes {
                    patches.push(Patch::set_at(key, &["since"], now_ms()));
                }
                patches
            }
            IntegrationChange::SetListId(Some(id)) => vec![Patch::set_at(key, &["listId"], id)],
            IntegrationChange::SetListId(None) => vec![Patch::remove_at(key, &["listId"])],
        })
    }
}

/// An integration's saved switch and fields (off until turned on).
pub fn read_integration(settings: &SettingValues, kind: IntegrationKind) -> IntegrationSetting {
    read_object(get_value(settings, kind.key()))
}

/// Whether an integration's switch is on.
pub fn is_integration_on(settings: &SettingValues, kind: IntegrationKind) -> bool {
    read_integration(settings, kind).enabled
}
