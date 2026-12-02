//! The AI provider rows: whether each is on, its base URL and settings, and its API key sealed in the row
//! (`secrets`).

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::secrets::{Secrets, read_key_in_settings, write_key_in_settings};
use crate::{Error, Result, now_ms};

/// A provider as the apps get it: its API key decrypted from its row, also in its settings' API-key field.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ProviderRow {
    pub provider: String,
    pub active: bool,
    pub api_key: Option<String>,
    pub base_url: Option<String>,
    pub data: Option<String>,
    pub updated_at: i64,
}

/// A provider to save: its API key is encrypted into its row; its settings are saved without it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ProviderUpsertInput {
    pub provider: String,
    pub active: Option<bool>,
    pub api_key: Option<String>,
    pub base_url: Option<String>,
    pub data: Option<String>,
}

/// Every provider, by name, each with its key opened.
pub fn list_providers(conn: &Connection, secrets: &Secrets) -> Result<Vec<ProviderRow>> {
    let mut stmt =
        conn.prepare("SELECT provider, active, base_url, data, updated_at, api_key FROM providers ORDER BY provider")?;
    let rows: Vec<(ProviderRow, Option<Vec<u8>>)> = stmt
        .query_map([], |row| {
            let provider = ProviderRow {
                provider: row.get(0)?,
                active: row.get::<_, i32>(1)? != 0,
                api_key: None,
                base_url: row.get(2)?,
                data: row.get(3)?,
                updated_at: row.get(4)?,
            };
            Ok((provider, row.get(5)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows
        .into_iter()
        .map(|(row, sealed)| open_provider_key(row, sealed.as_deref(), secrets))
        .collect())
}

/// The row with its decrypted key, in `api_key` and in its settings' API-key field. A key that can't be decrypted reads as
/// none (logged): its provider asks for the key again instead of hiding every provider.
fn open_provider_key(row: ProviderRow, sealed: Option<&[u8]>, secrets: &Secrets) -> ProviderRow {
    let key = match sealed.map(|sealed| secrets.open_key(sealed)) {
        Some(Ok(key)) => key,
        Some(Err(e)) => {
            tracing::warn!("{} API key unreadable: {}", row.provider, e);
            String::new()
        }
        None => String::new(),
    };
    let data = write_key_in_settings(row.data, &key);
    ProviderRow {
        api_key: (!key.is_empty()).then_some(key),
        data,
        ..row
    }
}

/// Saves a provider: its key (given, or typed into its settings) sealed into the row, its settings without it.
pub fn save_provider(conn: &Connection, secrets: &Secrets, input: ProviderUpsertInput) -> Result<()> {
    let now = now_ms();

    let key = input
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(str::to_string)
        .or_else(|| read_key_in_settings(input.data.as_deref()))
        .unwrap_or_default();
    let sealed = if key.is_empty() {
        None
    } else {
        Some(secrets.seal_key(&key)?)
    };
    let data = write_key_in_settings(input.data, "");

    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO providers (provider, active, base_url, data, updated_at, api_key)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(provider) DO UPDATE SET
            active = excluded.active,
            base_url = excluded.base_url,
            data = excluded.data,
            updated_at = excluded.updated_at,
            api_key = excluded.api_key",
        rusqlite::params![
            input.provider,
            i32::from(input.active.unwrap_or(false)),
            input.base_url,
            data,
            now,
            sealed,
        ],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn delete_provider(conn: &Connection, provider: &str) -> Result<()> {
    let affected = conn.execute("DELETE FROM providers WHERE provider = ?1", [provider])?;
    if affected == 0 {
        return Err(Error::NotFound("Provider not found".into()));
    }
    Ok(())
}
