//! Providers: the AI services and local servers models run on, their saved rows and their model lists, and the model
//! pickers built from them.

use roci_ai::providers::apple_on_device::{AppleAvailability, read_status};
use roci_ai::providers::openai_compatible::{
    LocalRow, LocalServer, detect_local_servers, get_server_app_for_style, list_local_rows, list_server_models,
    make_custom_server_id, make_local_provider, probe_timeout, sync_models,
};
use roci_ai::providers::{GroupedChoices, fetch_provider_models, group_choices};
use roci_ai::providers::{ListConnection, find_list_style};
use roci_core::models::Catalog;
use roci_core::models::pricing::keep_cache_rates;
use roci_core::models::registry::capabilities::{
    CapabilityToggle, ShownCapabilities, list_capabilities, list_corrections,
};
use roci_core::models::registry::get_setting_text;
use roci_core::models::registry::profile::read_profile;
use roci_core::models::registry::records::{
    list_job_choices, list_media_records, list_pending_choices, list_voice_choices, make_choices, make_record_key,
};
use roci_core::models::registry::sources::{
    APPLE_INTELLIGENCE_PROVIDER, AddressProblem, HIDDEN_PROVIDERS, LOCAL_SERVERS, ON_DEVICE_PROVIDER, PROVIDERS,
    ProviderEntry, ProviderKind, SERVER_APPS, check_server_address, find_local_server, find_provider_entry,
    find_server_app, get_provider_kind, get_provider_logo, get_provider_title, get_server_host, is_local_provider,
    is_loopback, list_model_sources, read_provider_credentials,
};
use roci_core::models::registry::spine::ModelJob;
use roci_core::models::registry::{ModelProvider, SavedModel};
use roci_core::models::usage::price_unpriced_usage;
use roci_core::now_ms;
use roci_core::settings::SettingKey;
use roci_core::settings::engine::{
    CACHE_RAM_MIB_OPTIONS, EngineChange, IDLE_MINUTES_OPTIONS, MEMORY_MARGIN_MIB_OPTIONS, MODELS_MAX_OPTIONS,
    read_engine_settings,
};
use roci_core::settings::general::read_general;
use roci_core::settings::providers::{
    ConnectionCheck, ConnectionFailure, ProviderChange, ProviderRow, ProviderStatus, ProviderUpsertInput,
    make_saved_price, read_connection_check, read_provider_status, read_server_status,
};
use roci_core::settings::read_settings;
use serde_json::{Map, Value};

use crate::{ApiError, ApiResult, Backend};

/// Settings › Providers: the cloud catalog (then remote Ollama, then other saved services), and the servers.
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderSettings {
    pub providers: Vec<ProviderSetting>,
    pub servers: Vec<ProviderSetting>,
    /// The apps a server can be named as (its Server app picker), in order.
    pub server_apps: Vec<ServerAppOption>,
}

/// An app a server can be named as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerAppOption {
    pub id: String,
    pub title: String,
    pub logo: Option<String>,
}

/// One provider as Settings › Providers shows it: the catalog's facts, its saved row read, and its status.
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderSetting {
    pub provider: String,
    pub kind: ProviderKind,
    pub title: String,
    /// Its logo tile's key; None: the neutral server glyph.
    pub logo: Option<String>,
    /// A server's `host:port`.
    pub host: Option<String>,
    /// A server's app id (`SERVER_APPS`), fixed for a known port's server.
    pub server_app: Option<String>,
    /// A known app's port: its app can't be changed.
    pub known_server: bool,
    /// It has a saved row.
    pub saved: bool,
    pub active: bool,
    /// The saved key, opened (the key field shows it).
    pub api_key: Option<String>,
    /// The base URL as saved; None: the catalog's default.
    pub base_url: Option<String>,
    /// A known server's own address (the Base URL field's placeholder).
    pub default_base_url: Option<String>,
    pub needs_key: bool,
    pub testable: bool,
    pub browse_url: Option<String>,
    /// Where the user gets an API key.
    pub keys_url: Option<String>,
    pub status: ProviderStatus,
    pub check: Option<ConnectionCheck>,
    pub models: Vec<ProviderModel>,
}

/// A model saved on a provider, as its row shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderModel {
    pub id: String,
    /// The name shown: the user's rename, else its listed name, else its id.
    pub name: String,
    pub display_name: Option<String>,
    /// What it takes, gives and can do (takes → gives · can).
    pub capabilities: ShownCapabilities,
    /// Its ⋯ menu's corrections, each with whether the model has it now.
    pub corrections: Vec<CapabilityToggle>,
}

/// How much `list_provider_settings` probes: nothing (instant: after a change), the saved servers, or this device's
/// known ports too (Rescan).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderScan {
    None,
    Saved,
    ThisDevice,
}

/// What Add Server did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddServerOutcome {
    /// Saved (or saved already): its provider id.
    Saved {
        provider: String,
    },
    Invalid,
    NeedsHttps,
    /// Nothing answered at the address.
    NoAnswer {
        base_url: String,
    },
}

/// Settings › Providers › On this device › Memory: each value with the options offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineSettingsView {
    pub idle_minutes: u64,
    pub memory_margin_mib: u32,
    pub cache_ram_mib: u32,
    pub models_max: u32,
    pub idle_minutes_options: Vec<u64>,
    pub memory_margin_mib_options: Vec<u32>,
    pub cache_ram_mib_options: Vec<u32>,
    pub models_max_options: Vec<u32>,
    /// The engine runs with older settings: Restart applies them.
    pub restart_pending: bool,
}

impl Backend {
    /// Every saved provider, each with its API key opened (the developer CLI).
    pub async fn list_providers(&self) -> ApiResult<Vec<ProviderRow>> {
        Ok(roci_core::settings::list_providers(self.store()).await?)
    }

    /// Saves a provider whole, its API key sealed into its row (the developer CLI's seeding).
    pub async fn save_provider(&self, input: ProviderUpsertInput) -> ApiResult<()> {
        Ok(roci_core::settings::save_provider(self.store(), input).await?)
    }

    /// Makes one change to a provider's row, keeping the rest of it. A price set on a model also prices its earlier
    /// calls that had none (with models.dev's cache rates, which the user doesn't set).
    pub async fn update_providers(&self, change: ProviderChange) -> ApiResult<()> {
        let priced = match &change {
            ProviderChange::SetModelPrice {
                provider,
                model,
                input_per_1m,
                output_per_1m,
                per_minute,
            } => make_saved_price(*input_per_1m, *output_per_1m, *per_minute)
                .ok()
                .flatten()
                .map(|price| (provider.clone(), model.clone(), price)),
            _ => None,
        };
        roci_core::settings::update_provider(self.store(), change).await?;
        if let Some((provider, model, price)) = priced {
            let catalog = self.inner.models_dev.get_catalog().get_pricing(&provider, &model);
            let price = keep_cache_rates(price.into(), catalog);
            price_unpriced_usage(self.store(), provider, model, price).await?;
        }
        Ok(())
    }

    pub async fn delete_provider(&self, provider: String) -> ApiResult<()> {
        self.inner.last_probe.lock().remove(&provider);
        Ok(roci_core::settings::delete_provider(self.store(), provider).await?)
    }

    /// Settings › Providers. `scan_this_device` also probes the known apps' ports; saved servers that answer have
    /// their models synced. Without a probe each server shows its last probe's status (`Unchecked` before any).
    pub async fn list_provider_settings(&self, scan: ProviderScan) -> ApiResult<ProviderSettings> {
        let rows: Vec<(LocalRow, bool)> = match scan {
            ProviderScan::None => {
                let (_, providers) = self.read_settings_and_providers().await?;
                let last = self.inner.last_probe.lock().clone();
                let saved: Vec<(LocalRow, bool)> = providers
                    .into_iter()
                    .filter(|p| is_local_provider(&p.provider))
                    .map(|p| {
                        let probe = last.get(&p.provider).cloned();
                        let row = LocalRow {
                            server: probe.clone().unwrap_or_else(|| LocalServer {
                                id: p.provider.clone(),
                                base_url: read_provider_credentials(&p).1,
                                running: false,
                                models: Vec::new(),
                            }),
                            saved: Some(p),
                        };
                        (row, probe.is_some())
                    })
                    .collect();
                // Servers the last scan found on this device's known ports, not saved, stay listed.
                let found: Vec<(LocalRow, bool)> = last
                    .into_values()
                    .filter(|server| find_local_server(&server.id).is_some())
                    .filter(|server| !saved.iter().any(|(row, _)| row.server.id == server.id))
                    .map(|server| (LocalRow { server, saved: None }, true))
                    .collect();
                saved.into_iter().chain(found).collect()
            }
            ProviderScan::Saved | ProviderScan::ThisDevice => {
                let rows = self.list_local_servers(scan == ProviderScan::ThisDevice).await?;
                let mut last = self.inner.last_probe.lock();
                for row in &rows {
                    last.insert(row.server.id.clone(), row.server.clone());
                }
                rows.into_iter().map(|row| (row, true)).collect()
            }
        };
        let saved = roci_core::settings::list_providers(self.store()).await?;
        let catalog = self.inner.models_dev.get_catalog();
        let find_row = |id: &str| saved.iter().find(|row| row.provider == id);
        let mut providers: Vec<ProviderSetting> = PROVIDERS
            .iter()
            .map(|entry| make_provider_setting(&catalog, entry.id, Some(entry), find_row(entry.id)))
            .collect();
        providers.extend(
            saved
                .iter()
                .filter(|row| is_other_service(&row.provider))
                .map(|row| make_provider_setting(&catalog, &row.provider, None, Some(row))),
        );
        let servers = rows
            .iter()
            .map(|(row, probed)| make_server_setting(&catalog, row, find_row(&row.server.id), *probed))
            .collect();
        let server_apps = SERVER_APPS
            .iter()
            .map(|app| ServerAppOption {
                id: app.id.into(),
                title: app.title.into(),
                logo: app.logo.map(str::to_string),
            })
            .collect();
        Ok(ProviderSettings {
            providers,
            servers,
            server_apps,
        })
    }

    /// A saved provider's models, from its own list (Add Model): each as a saved row would show it.
    pub async fn list_provider_models(&self, provider: String) -> ApiResult<Vec<ProviderModel>> {
        let saved = self.find_saved_provider(&provider).await?;
        let listed: Vec<SavedModel> = fetch_provider_models(&saved)
            .await?
            .into_iter()
            .map(|model| SavedModel {
                reported: Some(model.report),
                ..SavedModel::new(model.id)
            })
            .collect();
        Ok(make_models(&self.inner.models_dev.get_catalog(), &provider, &listed))
    }

    /// Test Connection: lists the provider's models, saves the outcome (`connection_check`) and what the list says
    /// about each saved model, and returns the outcome.
    pub async fn test_provider(&self, provider: String) -> ApiResult<ConnectionCheck> {
        let saved = self.find_saved_provider(&provider).await?;
        let listed = fetch_provider_models(&saved).await;
        let check = match &listed {
            Ok(models) => ConnectionCheck {
                ok: true,
                at: now_ms(),
                models: Some(models.len() as u64),
                failure: None,
            },
            Err(error) => ConnectionCheck {
                ok: false,
                at: now_ms(),
                models: None,
                failure: Some(to_connection_failure(error, &read_provider_credentials(&saved).1)),
            },
        };
        let listed = listed.unwrap_or_default();
        let saved_check = check.clone();
        roci_core::settings::edit_provider(self.store(), provider, move |row| {
            row.record_check(&saved_check, &listed)
        })
        .await?;
        Ok(check)
    }

    /// Saves a server by its address (Add Server, or switching on a detected or known one): a known app's port gets
    /// its id (`local:ollama`), any other address `local:<host:port>`. `require_answer` asks the server for its models
    /// first (a typo or a stopped server is caught); without it a known server not running yet is saved with no
    /// models. An address already saved is returned as it is.
    pub async fn add_local_server(&self, address: String, require_answer: bool) -> ApiResult<AddServerOutcome> {
        let base_url = match check_server_address(&address) {
            Ok(base_url) => base_url,
            Err(AddressProblem::Invalid) => return Ok(AddServerOutcome::Invalid),
            Err(AddressProblem::NeedsHttps) => return Ok(AddServerOutcome::NeedsHttps),
        };
        let host = get_server_host(&base_url).unwrap_or_default();
        let known = LOCAL_SERVERS.iter().find(|entry| is_on_this_device(&host, entry.port));
        let Some(id) = known
            .map(|entry| entry.id.to_string())
            .or_else(|| make_custom_server_id(&base_url))
        else {
            return Ok(AddServerOutcome::Invalid);
        };
        let saved = roci_core::settings::list_providers(self.store()).await?;
        if saved.iter().any(|row| row.provider == id) {
            return Ok(AddServerOutcome::Saved { provider: id });
        }
        let listed = list_server_models(&id, &base_url).await;
        if require_answer && listed.is_none() {
            return Ok(AddServerOutcome::NoAnswer { base_url });
        }
        let server = LocalServer {
            id: id.clone(),
            base_url,
            running: listed.is_some(),
            models: listed.unwrap_or_default(),
        };
        let server_app = match known {
            Some(entry) => Some(entry.server_app),
            None if server.running => {
                let connection = ListConnection {
                    base_url: server.base_url.clone(),
                    timeout: Some(probe_timeout(&server.base_url)),
                    ..ListConnection::default()
                };
                get_server_app_for_style(find_list_style(&server.id, &connection).await)
            }
            None => None,
        };
        let provider = make_local_provider(&server, server_app);
        roci_core::settings::edit_provider(self.store(), id.clone(), move |row| {
            row.fill_new(&provider);
            Ok(())
        })
        .await?;
        Ok(AddServerOutcome::Saved { provider: id })
    }

    /// Settings › Providers › On this device › Memory.
    pub async fn get_engine_settings(&self) -> ApiResult<EngineSettingsView> {
        let settings = read_engine_settings(&read_settings(self.store()).await?);
        Ok(EngineSettingsView {
            idle_minutes: settings.idle_minutes,
            memory_margin_mib: settings.memory_margin_mib,
            cache_ram_mib: settings.cache_ram_mib,
            models_max: settings.models_max,
            idle_minutes_options: IDLE_MINUTES_OPTIONS.to_vec(),
            memory_margin_mib_options: MEMORY_MARGIN_MIB_OPTIONS.to_vec(),
            cache_ram_mib_options: CACHE_RAM_MIB_OPTIONS.to_vec(),
            models_max_options: MODELS_MAX_OPTIONS.to_vec(),
            restart_pending: self.is_engine_restart_pending().await,
        })
    }

    pub async fn update_engine(&self, change: EngineChange) -> ApiResult<()> {
        Ok(roci_core::settings::update_engine(self.store(), change).await?)
    }

    /// Whether Apple Intelligence can run here, and why not.
    pub fn get_apple_intelligence_status(&self) -> AppleAvailability {
        read_status(self.inner.apple_on_device.as_deref()).availability
    }

    /// The servers found on this device (and, with `scan_this_device`, the known ports) beside the saved ones. A saved
    /// server that answers has its models synced as it lists them now (renames and overrides kept, new ones added,
    /// gone ones dropped), as the old app did on each scan.
    async fn list_local_servers(&self, scan_this_device: bool) -> ApiResult<Vec<LocalRow>> {
        let (_, providers) = self.read_settings_and_providers().await?;
        let servers = detect_local_servers(&providers, scan_this_device).await;
        let rows = list_local_rows(servers, &providers);
        for row in rows.iter().filter(|row| row.saved.is_some() && row.server.running) {
            let listed = row.server.models.clone();
            roci_core::settings::edit_provider(self.store(), row.server.id.clone(), move |edit| {
                let saved = edit.read_models();
                let models = sync_models(&saved, &listed);
                if models != saved {
                    edit.set_models(&models)?;
                }
                Ok(())
            })
            .await?;
        }
        Ok(rows)
    }

    async fn find_saved_provider(&self, provider: &str) -> ApiResult<ModelProvider> {
        let (_, providers) = self.read_settings_and_providers().await?;
        providers
            .into_iter()
            .find(|p| p.provider == provider)
            .ok_or_else(|| ApiError::new("not_found", format!("no provider {provider}")))
    }

    /// The picker for one job: usable models by provider, then the ones that need setup. Each choice's value is its
    /// key (`provider::model`), what the setting stores.
    pub async fn list_model_choices(&self, job: ModelJob) -> ApiResult<GroupedChoices> {
        let (settings, providers) = self.read_settings_and_providers().await?;
        let local = self.inner.models.list_models().await?;
        let sources: Vec<ModelProvider> = list_model_sources(&providers, &settings, &local);
        let catalog = self.inner.models_dev.get_catalog();
        // Media jobs offer the providers' models that fit; Read Aloud's downloaded voices come from this device.
        let media = || make_choices(list_media_records(&catalog, &sources, job), &sources, make_record_key);
        let mut choices = match job {
            ModelJob::Speak => [list_voice_choices(&local), media()].concat(),
            ModelJob::Image => media(),
            _ => list_job_choices(&catalog, &sources, job, make_record_key),
        };
        if job == ModelJob::Chat {
            let saved = [SettingKey::ChatModel, SettingKey::AnalyzeModel]
                .map(|key| get_setting_text(&settings, key).unwrap_or_default());
            choices.extend(list_pending_choices(&local, &saved));
        }
        if !read_general(&settings).show_model_avatars {
            choices.iter_mut().for_each(|choice| choice.maker = None);
        }
        Ok(group_choices(choices, |provider| {
            get_provider_title(provider, &sources)
        }))
    }
}

/// Whether `host` (`host:port`) is this device on `port`: where the known apps are scanned.
fn is_on_this_device(host: &str, port: u16) -> bool {
    host.rsplit_once(':')
        .is_some_and(|(name, p)| is_loopback(name) && p == port.to_string())
}

/// A saved service the catalog doesn't list (the old app's), shown after it: not a server, not built in, not hidden.
fn is_other_service(provider: &str) -> bool {
    find_provider_entry(provider).is_none()
        && get_provider_kind(provider) == ProviderKind::Cloud
        && ![ON_DEVICE_PROVIDER, APPLE_INTELLIGENCE_PROVIDER].contains(&provider)
        && !HIDDEN_PROVIDERS.contains(&provider)
}

/// Why Test Connection failed, from the error listing the models.
fn to_connection_failure(error: &roci_ai::Error, base_url: &str) -> ConnectionFailure {
    use roci_ai::Error as Ai;
    match error {
        Ai::Unauthorized { .. } | Ai::Refused { status: 401, .. } => ConnectionFailure::Unauthorized,
        Ai::Refused { status: 403, .. } => ConnectionFailure::Forbidden,
        Ai::Refused { status: 404, .. } => ConnectionFailure::NotFound,
        Ai::Network(_) => ConnectionFailure::Network {
            base_url: base_url.to_string(),
        },
        other => ConnectionFailure::Other {
            message: crate::error::describe_failure(other),
        },
    }
}

/// A row's `data` opened; empty when it has none or can't be read.
fn read_data(row: Option<&ProviderRow>) -> Map<String, Value> {
    row.and_then(|row| row.data.as_deref())
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default()
}

fn make_models(catalog: &Catalog, provider: &str, models: &[SavedModel]) -> Vec<ProviderModel> {
    models
        .iter()
        .map(|model| {
            let profile = read_profile(catalog, provider, model);
            ProviderModel {
                id: model.id.clone(),
                name: [model.display_name.as_deref(), model.name.as_deref()]
                    .into_iter()
                    .flatten()
                    .find(|n| !n.trim().is_empty())
                    .unwrap_or(&model.id)
                    .to_string(),
                display_name: model.display_name.clone(),
                capabilities: list_capabilities(&profile),
                corrections: list_corrections(&profile),
            }
        })
        .collect()
}

/// A cloud or remote provider (`entry` from the catalog; None for another saved service).
fn make_provider_setting(
    catalog: &Catalog,
    provider: &str,
    entry: Option<&ProviderEntry>,
    row: Option<&ProviderRow>,
) -> ProviderSetting {
    let saved = row.map(ModelProvider::from_row);
    let check = read_connection_check(&read_data(row));
    let base_url = saved
        .as_ref()
        .and_then(|p| p.base_url.clone())
        .filter(|u| !u.is_empty());
    ProviderSetting {
        provider: provider.to_string(),
        kind: get_provider_kind(provider),
        title: get_provider_title(provider, &[]),
        logo: get_provider_logo(provider, &[]),
        host: None,
        server_app: None,
        known_server: false,
        saved: saved.is_some(),
        active: saved.as_ref().is_some_and(|p| p.active),
        api_key: saved.as_ref().and_then(|p| p.api_key.clone()).filter(|k| !k.is_empty()),
        default_base_url: None,
        needs_key: entry.is_none_or(|e| e.needs_key),
        testable: entry.is_some_and(|e| e.testable),
        browse_url: entry.and_then(|e| e.browse_url).map(str::to_string),
        keys_url: entry.and_then(|e| e.keys_url).map(str::to_string),
        status: read_provider_status(saved.as_ref(), check.as_ref()),
        models: saved
            .as_ref()
            .map(|p| make_models(catalog, provider, &p.models))
            .unwrap_or_default(),
        base_url,
        check,
    }
}

/// A server, detected or saved.
fn make_server_setting(
    catalog: &Catalog,
    local: &LocalRow,
    row: Option<&ProviderRow>,
    probed: bool,
) -> ProviderSetting {
    let id = local.server.id.as_str();
    let saved = row.map(ModelProvider::from_row);
    let app = find_server_app(id, saved.as_ref().and_then(|p| p.server_app.as_deref()));
    let base_url = saved
        .as_ref()
        .map_or_else(|| local.server.base_url.clone(), |p| read_provider_credentials(p).1);
    let models = match &saved {
        Some(p) => make_models(catalog, id, &p.models),
        None => make_models(catalog, id, &sync_models(&[], &local.server.models)),
    };
    ProviderSetting {
        provider: id.to_string(),
        kind: ProviderKind::Server,
        title: get_provider_title(id, saved.as_slice()),
        logo: get_provider_logo(id, saved.as_slice()),
        host: get_server_host(&base_url),
        server_app: app.map(|a| a.id.to_string()),
        known_server: find_local_server(id).is_some(),
        saved: saved.is_some(),
        active: saved.as_ref().is_some_and(|p| p.active),
        api_key: saved.as_ref().and_then(|p| p.api_key.clone()).filter(|k| !k.is_empty()),
        base_url: Some(base_url),
        default_base_url: find_local_server(id).map(|s| s.base_url()),
        needs_key: false,
        testable: false,
        browse_url: None,
        keys_url: None,
        status: if probed {
            read_server_status(local.server.running, local.server.models.len())
        } else {
            ProviderStatus::Unchecked
        },
        check: None,
        models,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // T1: a failed connection test shows the wrong reason (a bad key isn't Unauthorized).
    #[test]
    fn a_failed_test_is_saved_as_its_reason() {
        let refused = |status| roci_ai::Error::Refused {
            provider: "openai".into(),
            status,
            message: String::new(),
        };
        let url = "https://api.openai.com/v1";
        assert_eq!(
            to_connection_failure(&refused(401), url),
            ConnectionFailure::Unauthorized
        );
        assert_eq!(to_connection_failure(&refused(403), url), ConnectionFailure::Forbidden);
        assert_eq!(
            to_connection_failure(&roci_ai::Error::Network("down".into()), url),
            ConnectionFailure::Network { base_url: url.into() }
        );
        assert!(is_on_this_device("[::1]:11434", 11434) && !is_on_this_device("mac.ts.net:11434", 11434));
    }
}
