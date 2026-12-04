//! The key-value settings: each value is the JSON text the apps saved. `set_setting` writes raw JSON text for the
//! developer CLI only; the app changes settings through the typed changes (`settings::patch`).

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::keys::{SettingKey, parse_stored_value};
use crate::meetings::collect_readable_rows;
use crate::{Result, now_ms};

/// The saved settings by stored name, each value its JSON (a cleared one is `null`).
pub type SettingValues = Map<String, Value>;

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct SettingsEntry {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SettingsSetInput {
    pub key: String,
    pub value: String,
}

/// Every setting, by key.
pub fn list_settings(conn: &Connection) -> Result<Vec<SettingsEntry>> {
    let mut stmt = conn.prepare("SELECT key, value FROM settings ORDER BY key")?;
    let entries = collect_readable_rows(
        stmt.query_map([], |row| {
            Ok(SettingsEntry {
                key: row.get(0)?,
                value: row.get(1)?,
            })
        })?,
        "setting",
    );
    Ok(entries)
}

/// A setting's saved JSON text (`null` once cleared); none when it was never saved.
pub fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>> {
    let value = conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| row.get(0))
        .optional()?;
    Ok(value)
}

/// Saves a setting's raw JSON text as given (the developer CLI).
pub fn set_setting(conn: &Connection, input: &SettingsSetInput) -> Result<()> {
    let now = now_ms();

    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        rusqlite::params![input.key, input.value, now],
    )?;
    tx.commit()?;
    Ok(())
}

/// Every saved setting with its JSON read (text that isn't JSON is read as that text, as the old app kept it).
pub fn read_setting_values(conn: &Connection) -> Result<SettingValues> {
    Ok(list_settings(conn)?
        .into_iter()
        .map(|entry| (entry.key, parse_stored_value(&entry.value)))
        .collect())
}

/// A setting's value as saved; None when never saved.
pub fn get_value(settings: &SettingValues, key: SettingKey) -> Option<&Value> {
    settings.get(key.as_str())
}

/// A setting's text; None when unset, cleared or not text.
pub fn get_setting_text(settings: &SettingValues, key: SettingKey) -> Option<&str> {
    get_value(settings, key).and_then(Value::as_str)
}
