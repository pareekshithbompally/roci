//! Settings › Storage › How Long to Keep: the classes the user sets a period for, the periods offered, and the change
//! that sets one (`storageRetention`, `{class: days}`; a class not named is kept forever).

use super::keys::SettingKey;
use super::patch::Patch;
use crate::{Error, Result};

/// What the user sets a keeping period for, in Settings' order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RetentionClass {
    Meetings,
    Recordings,
    Chats,
    Images,
    Dictations,
}

impl RetentionClass {
    pub const ALL: [RetentionClass; 5] = [
        RetentionClass::Meetings,
        RetentionClass::Recordings,
        RetentionClass::Chats,
        RetentionClass::Images,
        RetentionClass::Dictations,
    ];

    /// Its key in `storageRetention`, as the old app stored it (an asset kind for recordings and images).
    pub const fn as_str(self) -> &'static str {
        match self {
            RetentionClass::Meetings => "meetings",
            RetentionClass::Recordings => "recording",
            RetentionClass::Chats => "chats",
            RetentionClass::Images => "image",
            RetentionClass::Dictations => "dictations",
        }
    }
}

/// The periods offered, in days; none is Forever.
pub const RETENTION_DAYS_OPTIONS: [u32; 3] = [30, 90, 120];

/// One change to How Long to Keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageChange {
    /// None: forever.
    SetRetention { class: RetentionClass, days: Option<u32> },
}

impl StorageChange {
    pub fn to_patches(self) -> Result<Vec<Patch>> {
        let StorageChange::SetRetention { class, days } = self;
        let path = [class.as_str()];
        Ok(match days {
            Some(days) if RETENTION_DAYS_OPTIONS.contains(&days) => {
                vec![Patch::set_at(SettingKey::StorageRetention, &path, days)]
            }
            Some(days) => return Err(Error::InvalidInput(format!("{days} days isn't offered"))),
            None => vec![Patch::remove_at(SettingKey::StorageRetention, &path)],
        })
    }
}
