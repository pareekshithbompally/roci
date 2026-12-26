//! The AI provider rows; a change writes only its own column or `data` path, and never overwrites unreadable `data`.

use rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::models::registry::capabilities::{Capability, find_override_key};
use crate::models::registry::report::{ListedModel, ModelReport, merge_listed_reports};
use crate::models::registry::sources::{
    BASE_URL_SETTING, NO_SERVER_APP, ProviderKind, check_server_address, find_server_app_by_id, get_provider_kind,
    is_local_provider, needs_api_key, read_provider_credentials,
};
use crate::models::registry::{ModelProvider, SavedModel, SavedPrice};
use crate::secrets::{KEY_SETTING, Secrets, read_key_in_settings, write_key_in_settings};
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

/// The row with its decrypted key, in `api_key` and in its settings' API-key field.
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

// ── The connection check ───────────────────────────────────────

/// The `data` field Test Connection saves its outcome in.
const CHECK_FIELD: &str = "connection_check";
/// A server's app, and whether its own answers proved it (else the user named it).
const SERVER_APP_FIELD: &str = "server_app";
const APP_PROVEN_FIELD: &str = "server_app_proven";

/// Why Test Connection failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConnectionFailure {
    /// The key is missing or wrong (HTTP 401).
    Unauthorized,
    /// The key may not list models (HTTP 403).
    Forbidden,
    /// No model list at the base URL (HTTP 404).
    NotFound,
    /// Nothing answered at `base_url`.
    Network { base_url: String },
    /// Anything else, in the provider's words.
    Other { message: String },
}

/// The last Test Connection: when, and how many models it listed or why it failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionCheck {
    pub ok: bool,
    /// Unix ms.
    pub at: i64,
    /// Models listed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub models: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<ConnectionFailure>,
}

/// Whether a server's own answers proved its app; one that isn't is the user's to name.
pub fn is_server_app_proven(data: &Map<String, Value>) -> bool {
    data.get(APP_PROVEN_FIELD).and_then(Value::as_bool) == Some(true)
}

/// The check as stored, the old app's (`{ok, at, models, message}`) too; None when there is none or it can't be read.
pub fn read_connection_check(data: &Map<String, Value>) -> Option<ConnectionCheck> {
    let check = data.get(CHECK_FIELD)?.as_object()?;
    let ok = check.get("ok")?.as_bool()?;
    let failure = check
        .get("failure")
        .and_then(|f| serde_json::from_value(f.clone()).ok())
        .or_else(|| {
            (!ok).then(|| ConnectionFailure::Other {
                message: check
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
            })
        });
    Some(ConnectionCheck {
        ok,
        at: check.get("at").and_then(Value::as_i64).unwrap_or(0),
        models: check.get("models").and_then(Value::as_u64),
        failure: if ok { None } else { failure },
    })
}

// ── Status ──────────────────────────────────────────────────────

/// A provider's state as Settings › Providers shows it, cloud or server (the app words and colours it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ProviderStatus {
    /// Off, and not usable if switched on: never saved, or without the key or address it needs.
    NotSetUp,
    /// Set up, and switched off.
    Off,
    /// On, but calls need a key it doesn't have.
    NeedsKey,
    /// On, but it has no address (remote Ollama).
    NeedsBaseUrl,
    /// On, but its last check failed.
    CantConnect,
    /// Ready.
    On,
}

/// The one status rule: whether it is set up, then its switch, then its last check.
pub fn read_provider_status(saved: Option<&ModelProvider>, check: Option<&ConnectionCheck>) -> ProviderStatus {
    let Some(provider) = saved else {
        return ProviderStatus::NotSetUp;
    };
    let (key, base_url) = read_provider_credentials(provider);
    let missing = if needs_api_key(&provider.provider) && key.is_empty() {
        Some(ProviderStatus::NeedsKey)
    } else {
        base_url.is_empty().then_some(ProviderStatus::NeedsBaseUrl)
    };
    match (provider.active, missing) {
        (false, Some(_)) => ProviderStatus::NotSetUp,
        (false, None) => ProviderStatus::Off,
        (true, Some(missing)) => missing,
        (true, None) if check.is_some_and(|check| !check.ok) => ProviderStatus::CantConnect,
        (true, None) => ProviderStatus::On,
    }
}

// ── Changes ─────────────────────────────────────────────────────

/// The price a model's fields make, by the old app's rules: all empty clears it.
pub fn make_saved_price(
    input_per_1m: Option<f64>,
    output_per_1m: Option<f64>,
    per_minute: Option<f64>,
) -> std::result::Result<Option<SavedPrice>, PriceProblem> {
    if [input_per_1m, output_per_1m, per_minute]
        .into_iter()
        .flatten()
        .any(|rate| !rate.is_finite() || rate < 0.0)
    {
        return Err(PriceProblem::NegativeRate);
    }
    match (input_per_1m, output_per_1m, per_minute) {
        (None, None, None) => Ok(None),
        (Some(input), Some(output), per_minute) => Ok(Some(SavedPrice {
            input_per_1m: input,
            output_per_1m: output,
            per_minute,
        })),
        (None, None, Some(per_minute)) => Ok(Some(SavedPrice {
            input_per_1m: 0.0,
            output_per_1m: 0.0,
            per_minute: Some(per_minute),
        })),
        _ => Err(PriceProblem::RatesApart),
    }
}

/// Why a price can't be saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceProblem {
    /// A rate is negative or not a number.
    NegativeRate,
    /// Only one of the input and output rates was given.
    RatesApart,
}

/// One change to a provider row (Settings › Providers).
#[derive(Debug, Clone, PartialEq)]
pub enum ProviderChange {
    SetActive {
        provider: String,
        on: bool,
    },
    /// Seals the key into the row and clears the connection check; the first key turns the provider on.
    SetApiKey {
        provider: String,
        key: String,
    },
    /// A server's base URL, saved where it is read (the column and the settings field); clears the connection check.
    SetBaseUrl {
        provider: String,
        url: Option<String>,
    },
    /// A server's app (`SERVER_APPS` id); None: unnamed.
    SetServerApp {
        provider: String,
        app: Option<String>,
    },
    AddModel {
        provider: String,
        model: String,
    },
    RemoveModel {
        provider: String,
        model: String,
    },
    /// The model's display name; None or empty: its own name again.
    RenameModel {
        provider: String,
        model: String,
        name: Option<String>,
    },
    /// Corrects one capability; None: back to what the sources say.
    SetModelOverride {
        provider: String,
        model: String,
        capability: Capability,
        value: Option<bool>,
    },
    /// The user's price for a model, per million tokens and per minute of audio; all three empty clears it.
    SetModelPrice {
        provider: String,
        model: String,
        input_per_1m: Option<f64>,
        output_per_1m: Option<f64>,
        per_minute: Option<f64>,
    },
}

impl ProviderChange {
    /// The provider it changes.
    pub fn provider(&self) -> &str {
        match self {
            ProviderChange::SetActive { provider, .. }
            | ProviderChange::SetApiKey { provider, .. }
            | ProviderChange::SetBaseUrl { provider, .. }
            | ProviderChange::SetServerApp { provider, .. }
            | ProviderChange::AddModel { provider, .. }
            | ProviderChange::RemoveModel { provider, .. }
            | ProviderChange::RenameModel { provider, .. }
            | ProviderChange::SetModelOverride { provider, .. }
            | ProviderChange::SetModelPrice { provider, .. } => provider,
        }
    }

    /// Makes the change on the row being edited.
    pub fn apply(&self, row: &mut ProviderRowEdit) -> Result<()> {
        match self {
            ProviderChange::SetActive { on, .. } => row.active = *on,
            ProviderChange::SetApiKey { key, .. } => {
                let key = key.trim();
                if key.is_empty() {
                    row.key = KeyEdit::Remove;
                } else {
                    if !row.has_key {
                        row.active = true;
                    }
                    row.key = KeyEdit::Set(key.to_string());
                }
                // The key is never kept in the settings field on disk.
                row.set_settings_field(KEY_SETTING, "");
                row.data.remove(CHECK_FIELD);
            }
            ProviderChange::SetBaseUrl { provider, url } => {
                let url = url.as_deref().map(str::trim).filter(|u| !u.is_empty());
                if get_provider_kind(provider) != ProviderKind::Server {
                    return Err(Error::InvalidInput(format!("{provider}'s endpoint is fixed")));
                }
                let url = url
                    .map(check_server_address)
                    .transpose()
                    .map_err(Error::InvalidAddress)?;
                row.set_settings_field(BASE_URL_SETTING, url.as_deref().unwrap_or_default());
                row.base_url = url;
                // What the server at the old address proved says nothing about this one.
                row.record_server_app(None);
                row.data.remove(CHECK_FIELD);
            }
            ProviderChange::SetServerApp { provider, app } => {
                if !is_local_provider(provider) {
                    return Err(Error::InvalidInput(format!("{provider} isn't a server")));
                }
                let id = match app {
                    Some(app) => {
                        find_server_app_by_id(app)
                            .ok_or_else(|| Error::InvalidInput(format!("no server app {app}")))?
                            .id
                    }
                    None => NO_SERVER_APP,
                };
                row.data.insert(SERVER_APP_FIELD.into(), json!(id));
                row.data.remove(APP_PROVEN_FIELD);
            }
            ProviderChange::AddModel { model, .. } => {
                let model = model.trim();
                if model.is_empty() {
                    return Err(Error::InvalidInput("a model is needed".into()));
                }
                let models = row.models_mut()?;
                if !models.iter().any(|m| m["id"].as_str() == Some(model)) {
                    models.push(json!({ "id": model, "name": model }));
                }
            }
            ProviderChange::RemoveModel { model, .. } => {
                row.models_mut()?.retain(|m| m["id"].as_str() != Some(model.as_str()));
            }
            ProviderChange::RenameModel { model, name, .. } => {
                let saved = row.find_model_mut(model)?;
                match name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
                    Some(name) => {
                        saved.insert("displayName".into(), json!(name));
                    }
                    None => {
                        saved.remove("displayName");
                    }
                }
            }
            ProviderChange::SetModelPrice {
                model,
                input_per_1m,
                output_per_1m,
                per_minute,
                ..
            } => {
                let price = make_saved_price(*input_per_1m, *output_per_1m, *per_minute)
                    .map_err(|problem| Error::InvalidInput(format!("price refused: {problem:?}")))?;
                let saved = row.find_model_mut(model)?;
                match price {
                    Some(price) => {
                        saved.insert("price".into(), serde_json::to_value(price)?);
                    }
                    None => {
                        saved.remove("price");
                    }
                }
            }
            ProviderChange::SetModelOverride {
                model,
                capability,
                value,
                ..
            } => {
                let field = find_override_key(*capability)
                    .ok_or_else(|| Error::InvalidInput(format!("{capability:?} can't be corrected")))?;
                let saved = row.find_model_mut(model)?;
                let overrides = saved.entry("overrides").or_insert_with(|| json!({}));
                if overrides.is_null() {
                    *overrides = json!({});
                }
                let overrides = overrides
                    .as_object_mut()
                    .ok_or_else(|| Error::Conflict(format!("{model}'s overrides can't be read")))?;
                match value {
                    Some(value) => {
                        overrides.insert(field.into(), json!(value));
                    }
                    None => {
                        overrides.remove(field);
                    }
                }
            }
        }
        Ok(())
    }
}

/// What a change does to the sealed key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyEdit {
    Keep,
    /// Seal this key into the row.
    Set(String),
    Remove,
}

/// A provider row being changed inside its transaction: the columns, the `data` JSON opened, and the key to write.
#[derive(Debug, Clone)]
pub struct ProviderRowEdit {
    pub provider: String,
    /// The row is saved already.
    pub exists: bool,
    pub active: bool,
    pub base_url: Option<String>,
    pub data: Map<String, Value>,
    /// A key is saved (sealed in the row, or in the settings field as very old rows have it).
    pub has_key: bool,
    pub key: KeyEdit,
}

impl ProviderRowEdit {
    /// Its saved models (`data.models`), made an empty list when there are none.
    pub fn models_mut(&mut self) -> Result<&mut Vec<Value>> {
        let models = self.data.entry("models").or_insert_with(|| json!([]));
        if models.is_null() {
            *models = json!([]);
        }
        let provider = &self.provider;
        models
            .as_array_mut()
            .ok_or_else(|| Error::Conflict(format!("{provider}'s models can't be read")))
    }

    /// One saved model's JSON.
    fn find_model_mut(&mut self, model: &str) -> Result<&mut Map<String, Value>> {
        let provider = self.provider.clone();
        self.models_mut()?
            .iter_mut()
            .find(|m| m["id"].as_str() == Some(model))
            .ok_or_else(|| Error::NotFound(format!("{provider} has no model {model}")))?
            .as_object_mut()
            .ok_or_else(|| Error::Conflict(format!("{provider}'s model {model} can't be read")))
    }

    /// Its saved models, read; an error when any can't be, so none is written over.
    pub fn read_models(&self) -> Result<Vec<SavedModel>> {
        match self.data.get("models").filter(|models| !models.is_null()) {
            None => Ok(Vec::new()),
            Some(models) => serde_json::from_value(models.clone())
                .map_err(|error| Error::Conflict(format!("{}'s models can't be read: {error}", self.provider))),
        }
    }

    /// Sets the value of the settings field `key` (`settings[]`, as the old app saved it), when the row has one.
    fn set_settings_field(&mut self, key: &str, value: &str) {
        let Some(settings) = self.data.get_mut("settings").and_then(Value::as_array_mut) else {
            return;
        };
        for field in settings.iter_mut().filter(|f| f["key"].as_str() == Some(key)) {
            if let Some(props) = field.get_mut("controller_props").and_then(Value::as_object_mut) {
                props.insert("value".into(), json!(value));
            }
        }
    }

    /// Saves a Test Connection's outcome, and what the list said about each saved model.
    pub fn record_check(&mut self, check: &ConnectionCheck, listed: &[ListedModel]) -> Result<()> {
        self.data.insert(CHECK_FIELD.into(), serde_json::to_value(check)?);
        let saved = self.read_models()?;
        let Some(merged) = merge_listed_reports(&saved, listed) else {
            return Ok(());
        };
        let models = self.models_mut()?;
        for (model, merged) in models.iter_mut().zip(merged) {
            let Some(model) = model.as_object_mut() else { continue };
            let report: Option<ModelReport> = model
                .get("reported")
                .and_then(|r| serde_json::from_value(r.clone()).ok());
            if report != merged.reported {
                model.insert("reported".into(), serde_json::to_value(&merged.reported)?);
            }
        }
        Ok(())
    }

    /// Records the app a server's answers prove (None: none), unless the user named it.
    pub fn record_server_app(&mut self, app: Option<&str>) {
        let is_named = self.data.get(SERVER_APP_FIELD).is_some_and(Value::is_string);
        if is_named && !is_server_app_proven(&self.data) {
            return;
        }
        match app {
            Some(app) => {
                self.data.insert(SERVER_APP_FIELD.into(), json!(app));
                self.data.insert(APP_PROVEN_FIELD.into(), json!(true));
            }
            None => {
                self.data.remove(SERVER_APP_FIELD);
                self.data.remove(APP_PROVEN_FIELD);
            }
        }
    }

    /// Replaces its saved models (a server's, synced to what it lists).
    pub fn set_models(&mut self, models: &[SavedModel]) -> Result<()> {
        let list = serde_json::to_value(models)?;
        let Value::Array(list) = list else {
            return Err(Error::Internal("models aren't a list".into()));
        };
        *self.models_mut()? = list;
        Ok(())
    }

    /// Fills a new row from `provider` (a server saved by its address); a saved row is left as it is.
    pub fn fill_new(&mut self, provider: &ModelProvider) {
        if self.exists {
            return;
        }
        self.active = provider.active;
        self.base_url = provider.base_url.clone();
        provider.write_data(&mut self.data);
        self.key = match provider.api_key.as_deref().filter(|k| !k.is_empty()) {
            Some(key) => KeyEdit::Set(key.to_string()),
            None => KeyEdit::Keep,
        };
    }
}

/// Changes `provider`'s row by `edit` in one transaction; returns whether anything was written.
pub fn edit_provider(
    conn: &mut Connection,
    secrets: &Secrets,
    provider: &str,
    edit: impl FnOnce(&mut ProviderRowEdit) -> Result<()>,
) -> Result<bool> {
    if provider.trim().is_empty() {
        return Err(Error::InvalidInput("a provider is needed".into()));
    }
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let saved: Option<(bool, Option<String>, Option<String>, bool)> = tx
        .query_row(
            "SELECT active, base_url, data, api_key IS NOT NULL FROM providers WHERE provider = ?1",
            [provider],
            |row| Ok((row.get::<_, i32>(0)? != 0, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?;
    let exists = saved.is_some();
    let (active, base_url, text, sealed) = saved.unwrap_or_default();
    let data = match text.as_deref().filter(|t| !t.trim().is_empty()) {
        None => Map::new(),
        Some(text) => match serde_json::from_str::<Value>(text) {
            Ok(Value::Object(data)) => data,
            Ok(Value::Null) => Map::new(),
            _ => {
                return Err(Error::Conflict(format!(
                    "{provider}'s saved data can't be read; it was left as it is"
                )));
            }
        },
    };
    let mut row = ProviderRowEdit {
        provider: provider.to_string(),
        exists,
        active,
        base_url: base_url.clone(),
        has_key: sealed || read_key_in_settings(text.as_deref()).is_some(),
        data: data.clone(),
        key: KeyEdit::Keep,
    };
    edit(&mut row)?;
    let key_changed = match &row.key {
        KeyEdit::Keep => false,
        KeyEdit::Set(_) => true,
        KeyEdit::Remove => sealed,
    };
    if row.active == active && row.base_url == base_url && row.data == data && !key_changed {
        return Ok(false);
    }
    let data_text = Value::Object(row.data).to_string();
    tx.execute(
        "INSERT INTO providers (provider, active, base_url, data, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(provider) DO UPDATE SET
            active = excluded.active, base_url = excluded.base_url, data = excluded.data,
            updated_at = excluded.updated_at",
        rusqlite::params![provider, i32::from(row.active), row.base_url, data_text, now_ms()],
    )?;
    let sealed_key = match &row.key {
        KeyEdit::Keep => None,
        KeyEdit::Set(key) => Some(Some(secrets.seal_key(key)?)),
        KeyEdit::Remove => Some(None),
    };
    if let Some(sealed_key) = sealed_key {
        tx.execute(
            "UPDATE providers SET api_key = ?2 WHERE provider = ?1",
            rusqlite::params![provider, sealed_key],
        )?;
    }
    tx.commit()?;
    Ok(true)
}

/// Makes one change to its provider's row; returns whether anything was written.
pub fn update_provider(conn: &mut Connection, secrets: &Secrets, change: &ProviderChange) -> Result<bool> {
    edit_provider(conn, secrets, change.provider(), |row| change.apply(row))
}

#[cfg(test)]
mod tests {
    use super::*;

    // T1: a provider that was never set up looks switched off, or one that is off claims to work.
    #[test]
    fn a_status_says_whether_it_is_set_up_then_on_then_reached() {
        let provider = |id: &str, active, key: &str, url: &str| ModelProvider {
            provider: id.into(),
            active,
            api_key: Some(key.into()),
            base_url: Some(url.into()),
            ..ModelProvider::default()
        };
        let failed = ConnectionCheck {
            ok: false,
            at: 0,
            models: None,
            failure: None,
        };
        let server = "http://127.0.0.1:9/v1";
        let cases = [
            (None, None, ProviderStatus::NotSetUp),
            (Some(provider("openai", false, "", "")), None, ProviderStatus::NotSetUp),
            (Some(provider("openai", false, "k", "")), None, ProviderStatus::Off),
            (Some(provider("openai", true, "", "")), None, ProviderStatus::NeedsKey),
            (Some(provider("openai", true, "k", "")), None, ProviderStatus::On),
            (
                Some(provider("local:x", false, "", server)),
                Some(&failed),
                ProviderStatus::Off,
            ),
            (
                Some(provider("local:x", true, "", server)),
                Some(&failed),
                ProviderStatus::CantConnect,
            ),
            (Some(provider("local:x", true, "", server)), None, ProviderStatus::On),
        ];
        for (saved, check, expected) in cases {
            assert_eq!(read_provider_status(saved.as_ref(), check), expected, "{saved:?}");
        }
    }

    // T1: a price is all three fields empty, both token rates, or a per-minute rate alone.
    #[test]
    fn prices_follow_the_old_rules() {
        let price = |input, output, per_minute| SavedPrice {
            input_per_1m: input,
            output_per_1m: output,
            per_minute,
        };
        let cases = [
            ((None, None, None), Ok(None)),
            ((Some(1.0), Some(2.0), None), Ok(Some(price(1.0, 2.0, None)))),
            ((Some(1.0), Some(2.0), Some(0.5)), Ok(Some(price(1.0, 2.0, Some(0.5))))),
            ((None, None, Some(0.006)), Ok(Some(price(0.0, 0.0, Some(0.006))))),
            ((Some(1.0), None, None), Err(PriceProblem::RatesApart)),
            ((None, Some(2.0), Some(0.1)), Err(PriceProblem::RatesApart)),
            ((Some(-1.0), Some(2.0), None), Err(PriceProblem::NegativeRate)),
            ((Some(f64::NAN), Some(2.0), None), Err(PriceProblem::NegativeRate)),
        ];
        for ((input, output, per_minute), expected) in cases {
            assert_eq!(
                make_saved_price(input, output, per_minute),
                expected,
                "{input:?} {output:?} {per_minute:?}"
            );
        }
    }
}
