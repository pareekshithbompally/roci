//! The model registry: the one answer to what a model is, which jobs it fits, and how it runs. A model is named
//! `provider::model` (`keys`); its profile takes each fact from the first source that states it (`profile`); records
//! describe every model on the active providers (`records`); defaults, the Summary model, image models and their
//! credentials are read from the saved settings and providers (`core::settings`). Speech-to-text runs on this Mac only
//! (docs/adr/0016): its engines and choice live in `core::transcription`, not here.
//!
//! The saved provider rows keep their models in the `data` JSON the old app wrote, in its own camelCase shape; the types
//! here read and write that shape so a saved row stays readable by both.

pub mod credentials;
pub mod defaults;
pub mod images;
pub mod keys;
pub mod profile;
pub mod records;
pub mod report;
pub mod sources;
pub mod spine;
pub mod summary;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::pricing::ModelPrice;
use crate::Result;
use crate::settings::providers::{ProviderRow, ProviderUpsertInput};
use crate::settings::values::list_settings;
use report::ModelReport;

/// The user's corrections from a model's ⋯ menu; each set one wins over every source, the rest come from the sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ModelOverrides {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vision: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pdf: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<bool>,
}

/// A price the user set (Settings › Usage › Model Prices), as saved on its model: per million tokens, and per minute of
/// audio for speech billed by the minute.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct SavedPrice {
    #[serde(rename = "inputPer1M")]
    pub input_per_1m: f64,
    #[serde(rename = "outputPer1M")]
    pub output_per_1m: f64,
    #[serde(rename = "perMinute", default, skip_serializing_if = "Option::is_none")]
    pub per_minute: Option<f64>,
}

impl From<SavedPrice> for ModelPrice {
    fn from(price: SavedPrice) -> Self {
        ModelPrice {
            input_per_1m: price.input_per_1m,
            output_per_1m: price.output_per_1m,
            per_minute: price.per_minute,
            cache_read_per_1m: None,
            cache_write_per_1m: None,
        }
    }
}

/// One model saved on a provider. Fields this module doesn't read (`version`, `settings`, …) are kept as they were.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedModel {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The user's rename.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// What its provider's model list reports (a cloud list or a server's), refreshed on Test, Add and each server probe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reported: Option<ModelReport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overrides: Option<ModelOverrides>,
    /// The price the user set; wins over the catalog's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<SavedPrice>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl SavedModel {
    /// A model known by its id alone.
    pub fn new(id: impl Into<String>) -> Self {
        SavedModel {
            id: id.into(),
            ..Default::default()
        }
    }

    /// Its one display name everywhere: the user's rename, else the provider's name, else its id.
    pub fn display_name(&self) -> &str {
        [&self.display_name, &self.name]
            .into_iter()
            .flatten()
            .find(|name| !name.is_empty())
            .map_or(&self.id, |name| name)
    }
}

/// A provider with its saved models, as the registry reads it (a `ProviderRow` with its `data` JSON opened).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ModelProvider {
    pub provider: String,
    pub active: bool,
    pub api_key: Option<String>,
    pub base_url: Option<String>,
    /// Its settings fields (`{ key, controller_props: { value } }`), as saved.
    pub settings: Vec<Value>,
    pub models: Vec<SavedModel>,
    /// A server's app (`SERVER_APPS` id) the user named it as.
    pub server_app: Option<String>,
}

impl ModelProvider {
    /// A provider row with its `data` JSON opened; data that can't be read gives no settings and no models (logged).
    pub fn from_row(row: &ProviderRow) -> Self {
        let data: Value = match row.data.as_deref().map(serde_json::from_str) {
            Some(Ok(data)) => data,
            Some(Err(error)) => {
                tracing::warn!("{} provider data unreadable: {error}", row.provider);
                Value::Null
            }
            None => Value::Null,
        };
        let models = match data
            .get("models")
            .cloned()
            .map(serde_json::from_value::<Vec<SavedModel>>)
        {
            Some(Ok(models)) => models,
            Some(Err(error)) => {
                tracing::warn!("{} saved models unreadable: {error}", row.provider);
                Vec::new()
            }
            None => Vec::new(),
        };
        ModelProvider {
            provider: row.provider.clone(),
            active: row.active,
            api_key: row.api_key.clone(),
            base_url: row.base_url.clone(),
            settings: data["settings"].as_array().cloned().unwrap_or_default(),
            models,
            server_app: data["server_app"].as_str().map(str::to_string),
        }
    }

    /// The row that saves this provider: its `data` JSON is `old_data` (a saved row's, so fields this type doesn't
    /// read are kept) with the settings, models and server app replaced.
    pub fn to_upsert_input(&self, old_data: Option<&str>) -> ProviderUpsertInput {
        let mut data: Value = old_data
            .and_then(|text| serde_json::from_str(text).ok())
            .filter(Value::is_object)
            .unwrap_or_else(|| Value::Object(Map::new()));
        data["settings"] = Value::Array(self.settings.clone());
        data["models"] = serde_json::to_value(&self.models).unwrap_or_else(|_| Value::Array(Vec::new()));
        match &self.server_app {
            Some(app) => data["server_app"] = Value::String(app.clone()),
            None => {
                if let Some(object) = data.as_object_mut() {
                    object.remove("server_app");
                }
            }
        }
        ProviderUpsertInput {
            provider: self.provider.clone(),
            active: Some(self.active),
            api_key: self.api_key.clone(),
            base_url: self.base_url.clone(),
            data: Some(data.to_string()),
        }
    }

    /// A settings field's saved text value (`api-key`, `base-url`); empty when unset or not text.
    pub fn get_setting_text(&self, key: &str) -> &str {
        self.settings
            .iter()
            .find(|s| s["key"].as_str() == Some(key))
            .and_then(|s| s["controller_props"]["value"].as_str())
            .unwrap_or_default()
    }
}

/// The saved settings, each value its JSON (a cleared one is `null`).
pub type SettingValues = Map<String, Value>;

/// Every saved setting with its JSON read; a value that isn't JSON is left out (logged).
pub fn read_setting_values(conn: &Connection) -> Result<SettingValues> {
    Ok(list_settings(conn)?
        .into_iter()
        .filter_map(|entry| match serde_json::from_str(&entry.value) {
            Ok(value) => Some((entry.key, value)),
            Err(error) => {
                tracing::warn!("setting {} unreadable: {error}", entry.key);
                None
            }
        })
        .collect())
}

/// A setting's text; None when unset, cleared or not text.
pub fn get_setting_text<'a>(settings: &'a SettingValues, key: &str) -> Option<&'a str> {
    settings.get(key).and_then(Value::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_saved_model_reads_and_writes_the_old_apps_shape() {
        let saved = json!({
            "id": "flash", "displayName": "Flash", "version": 2,
            "reported": { "input": ["text", "image"], "contextTokens": 1000 },
            "overrides": { "audio": true },
            "price": { "inputPer1M": 1.5, "outputPer1M": 2.0 },
        });
        let model: SavedModel = serde_json::from_value(saved.clone()).unwrap();
        assert_eq!(model.display_name(), "Flash");
        assert_eq!(model.reported.as_ref().unwrap().context_tokens, Some(1000));
        assert_eq!(model.price.unwrap().input_per_1m, 1.5);
        assert_eq!(serde_json::to_value(&model).unwrap(), saved);
    }

    #[test]
    fn a_provider_row_opens_its_models_and_settings() {
        let row = ProviderRow {
            provider: "openai".into(),
            active: true,
            api_key: Some("k".into()),
            base_url: None,
            data: Some(
                json!({
                    "settings": [{ "key": "api-key", "controller_props": { "value": "from-settings" } }],
                    "models": [{ "id": "gpt" }],
                    "server_app": "ollama",
                })
                .to_string(),
            ),
            updated_at: 0,
        };
        let provider = ModelProvider::from_row(&row);
        assert_eq!(provider.models, vec![SavedModel::new("gpt")]);
        assert_eq!(provider.get_setting_text("api-key"), "from-settings");
        assert_eq!(provider.server_app.as_deref(), Some("ollama"));
    }
}
