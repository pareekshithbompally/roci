//! Providers: the AI services and local servers models run on, their saved rows and their model lists.

use roci_ai::providers::apple_on_device::{AppleAvailability, read_status};
use roci_ai::providers::openai_compatible::{
    LOCAL_SERVER_DEFAULT_API_KEY, LocalServer, detect_server_app, find_server_at, make_local_provider,
    scan_this_device, sync_models,
};
use roci_ai::providers::{GroupedChoices, fetch_provider_models, group_choices};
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
    APPLE_INTELLIGENCE_PROVIDER, AddressProblem, LocalServerEntry, ON_DEVICE_PROVIDER, PROVIDERS, ProviderKind,
    SERVER_APPS, check_server_address, find_local_server, find_provider_entry, find_server_app, get_provider_kind,
    get_provider_logo, get_provider_title, get_server_host, is_local_provider, list_model_sources, needs_api_key,
    read_provider_credentials,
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
    is_server_app_proven, make_saved_price, read_connection_check, read_provider_status,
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
    /// A server's app id (`SERVER_APPS`).
    pub server_app: Option<String>,
    /// Its own answers prove its app: the user has nothing to choose.
    pub app_is_proven: bool,
    /// It has a saved row.
    pub saved: bool,
    pub active: bool,
    /// The saved key, opened (the key field shows it); none for a server's placeholder.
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

/// How much `list_provider_settings` asks first: nothing, the saved servers, or this device's known ports too.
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

    /// Makes one change to a provider's row, keeping the rest of it.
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
        let rekeyed = match &change {
            ProviderChange::SetApiKey { provider, key } if !key.is_empty() => Some(provider.clone()),
            _ => None,
        };
        roci_core::settings::update_provider(self.store(), change).await?;
        if let Some(provider) = rekeyed {
            self.refetch_voices(provider);
        }
        if let Some((provider, model, price)) = priced {
            let catalog = self.inner.models_dev.get_catalog().get_pricing(&provider, &model);
            let price = keep_cache_rates(price.into(), catalog);
            price_unpriced_usage(self.store(), provider, model, price).await?;
        }
        Ok(())
    }

    /// A new key may be another account, with voices of its own: its list is fetched behind the save.
    fn refetch_voices(&self, provider: String) {
        let speech = self.inner.speech.clone();
        tokio::spawn(async move {
            if let Err(error) = speech.refetch_voices(&provider).await {
                tracing::warn!("{provider}'s voices not refreshed: {error}");
            }
        });
    }

    pub async fn delete_provider(&self, provider: String) -> ApiResult<()> {
        Ok(roci_core::settings::delete_provider(self.store(), provider).await?)
    }

    /// Settings › Providers: the saved providers, their keys and their models.
    pub async fn list_provider_settings(&self, scan: ProviderScan) -> ApiResult<ProviderSettings> {
        match scan {
            ProviderScan::None => {}
            ProviderScan::Saved => self.check_servers().await?,
            ProviderScan::ThisDevice => {
                tokio::try_join!(self.check_servers(), self.find_servers())?;
            }
        }
        let saved = roci_core::settings::list_providers(self.store()).await?;
        let catalog = self.inner.models_dev.get_catalog();
        let find_row = |id: &str| saved.iter().find(|row| row.provider == id);
        let make_saved = |row: &ProviderRow| make_provider_setting(&catalog, &row.provider, Some(row));
        let providers = PROVIDERS
            .iter()
            .map(|entry| make_provider_setting(&catalog, entry.id, find_row(entry.id)))
            .chain(
                saved
                    .iter()
                    .filter(|row| is_other_service(&row.provider))
                    .map(make_saved),
            )
            .collect();
        // The saved servers by name, then those found, each always in the same place.
        let found = self.inner.found_servers.lock().clone();
        let servers = saved
            .iter()
            .filter(|row| is_local_provider(&row.provider))
            .map(make_saved)
            .chain(
                found
                    .iter()
                    .filter(|server| find_row(&server.id).is_none())
                    .map(|server| make_found_setting(&catalog, server)),
            )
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

    /// Test Connection.
    pub async fn test_provider(&self, provider: String) -> ApiResult<ConnectionCheck> {
        self.check_provider(&self.find_saved_provider(&provider).await?).await
    }

    /// Asks a provider for its models and saves the outcome; a server's models and app become what it answers.
    async fn check_provider(&self, provider: &ModelProvider) -> ApiResult<ConnectionCheck> {
        let listed = fetch_provider_models(provider).await;
        let is_server = is_local_provider(&provider.provider);
        let app = if is_server && listed.is_ok() {
            detect_server_app(provider).await
        } else {
            None
        };
        let check = ConnectionCheck {
            ok: listed.is_ok(),
            at: now_ms(),
            models: listed.as_ref().ok().map(|models| models.len() as u64),
            failure: listed
                .as_ref()
                .err()
                .map(|error| to_connection_failure(error, &read_provider_credentials(provider).1)),
        };
        // Its key or address changed while it was asked: this says nothing about the new one.
        let now = self.find_saved_provider(&provider.provider).await?;
        if read_provider_credentials(&now) != read_provider_credentials(provider) {
            return Ok(check);
        }
        let saved = check.clone();
        roci_core::settings::edit_provider(self.store(), provider.provider.clone(), move |row| {
            // Deleted while it was asked: it stays deleted.
            if !row.exists {
                return Ok(());
            }
            let listed = listed.unwrap_or_default();
            if is_server && saved.ok {
                row.set_models(&sync_models(&row.read_models()?, &listed))?;
                row.record_server_app(app);
            }
            row.record_check(&saved, &listed)
        })
        .await?;
        Ok(check)
    }

    /// Checks every saved server at once; one whose check can't be saved keeps its row, and holds up no other.
    async fn check_servers(&self) -> ApiResult<()> {
        let (_, providers) = self.read_settings_and_providers().await?;
        let servers = providers.iter().filter(|p| is_local_provider(&p.provider));
        let checks = servers.map(|server| async move {
            if let Err(error) = self.check_provider(server).await {
                tracing::warn!("{}'s check wasn't saved: {error}", server.provider);
            }
        });
        futures::future::join_all(checks).await;
        Ok(())
    }

    /// Looks for servers on this device's known ports; what an earlier look found and this one doesn't is dropped.
    async fn find_servers(&self) -> ApiResult<()> {
        let (_, providers) = self.read_settings_and_providers().await?;
        *self.inner.found_servers.lock() = scan_this_device(&providers).await;
        Ok(())
    }

    /// Adds the server answering at an address, switched on; one already saved there is left as it is.
    pub async fn add_local_server(&self, address: String) -> ApiResult<AddServerOutcome> {
        let base_url = match check_server_address(&address) {
            Ok(base_url) => base_url,
            Err(AddressProblem::Invalid) => return Ok(AddServerOutcome::Invalid),
            Err(AddressProblem::NeedsHttps) => return Ok(AddServerOutcome::NeedsHttps),
        };
        let (_, providers) = self.read_settings_and_providers().await?;
        let is_there =
            |p: &&ModelProvider| is_local_provider(&p.provider) && read_provider_credentials(p).1 == base_url;
        if let Some(saved) = providers.iter().find(is_there) {
            return Ok(AddServerOutcome::Saved {
                provider: saved.provider.clone(),
            });
        }
        let Ok(server) = find_server_at(&base_url).await else {
            return Ok(AddServerOutcome::NoAnswer { base_url });
        };
        let provider = make_local_provider(&server);
        roci_core::settings::edit_provider(self.store(), server.id.clone(), move |row| {
            row.fill_new(&provider);
            Ok(())
        })
        .await?;
        self.check_provider(&self.find_saved_provider(&server.id).await?)
            .await?;
        Ok(AddServerOutcome::Saved { provider: server.id })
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

    async fn find_saved_provider(&self, provider: &str) -> ApiResult<ModelProvider> {
        let (_, providers) = self.read_settings_and_providers().await?;
        providers
            .into_iter()
            .find(|p| p.provider == provider)
            .ok_or_else(|| ApiError::new("not_found", format!("no provider {provider}")))
    }

    /// The picker for one job: usable models by provider, then the ones that need setup.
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

/// A saved service the catalog doesn't list (the old app's), shown after it: not a server, not built in.
fn is_other_service(provider: &str) -> bool {
    find_provider_entry(provider).is_none()
        && get_provider_kind(provider) == ProviderKind::Cloud
        && ![ON_DEVICE_PROVIDER, APPLE_INTELLIGENCE_PROVIDER].contains(&provider)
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

/// A provider or server as its page shows it, saved or not.
fn make_provider_setting(catalog: &Catalog, provider: &str, row: Option<&ProviderRow>) -> ProviderSetting {
    let entry = find_provider_entry(provider);
    let saved = row.map(ModelProvider::from_row);
    let data = read_data(row);
    let check = read_connection_check(&data);
    let is_server = is_local_provider(provider);
    let base_url = saved
        .as_ref()
        .and_then(|p| {
            if is_server {
                Some(read_provider_credentials(p).1)
            } else {
                p.base_url.clone()
            }
        })
        .filter(|url| !url.is_empty());
    let app = find_server_app(provider, saved.as_ref().and_then(|p| p.server_app.as_deref()));
    ProviderSetting {
        provider: provider.to_string(),
        kind: get_provider_kind(provider),
        title: get_provider_title(provider, saved.as_slice()),
        logo: get_provider_logo(provider, saved.as_slice()),
        host: base_url.as_deref().filter(|_| is_server).and_then(get_server_host),
        server_app: app.map(|app| app.id.to_string()),
        app_is_proven: is_server_app_proven(&data),
        saved: saved.is_some(),
        active: saved.as_ref().is_some_and(|p| p.active),
        api_key: saved
            .as_ref()
            .and_then(|p| p.api_key.clone())
            .filter(|key| !key.is_empty() && !(is_server && key == LOCAL_SERVER_DEFAULT_API_KEY)),
        default_base_url: find_local_server(provider).map(LocalServerEntry::base_url),
        needs_key: needs_api_key(provider),
        testable: is_server || entry.is_some_and(|e| e.testable),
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

/// A server found on this device and not added yet.
fn make_found_setting(catalog: &Catalog, server: &LocalServer) -> ProviderSetting {
    ProviderSetting {
        host: get_server_host(&server.base_url),
        base_url: Some(server.base_url.clone()),
        models: make_models(catalog, &server.id, &sync_models(&[], &server.models)),
        ..make_provider_setting(catalog, &server.id, None)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Arc;

    use parking_lot::Mutex;
    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;
    use crate::testing::start_test_backend;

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
    }

    /// A model server on this device whose answers, by path, can be changed as if another app took its port.
    async fn serve_app(answers: Arc<Mutex<HashMap<&'static str, Value>>>) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/v1", listener.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut request = [0; 4096];
                let read = stream.read(&mut request).await.unwrap_or_default();
                let request = String::from_utf8_lossy(&request[..read]).into_owned();
                let path = request.split(' ').nth(1).unwrap_or_default();
                let (status, body) = match answers.lock().get(path) {
                    Some(body) => ("200 OK", body.to_string()),
                    None => ("404 Not Found", "{}".into()),
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nconnection: close\r\ncontent-length: {}",
                    body.len()
                );
                let _ = stream.write_all(format!("{head}\r\n\r\n{body}").as_bytes()).await; // the caller may be gone
            }
        });
        address
    }

    fn list_ids(ids: &[&str]) -> Value {
        json!({ "data": ids.iter().map(|id| json!({ "id": id })).collect::<Vec<_>>() })
    }

    // T1: a server stays the app it was, an app the user picked is replaced, or models that can't be read are emptied.
    #[tokio::test]
    async fn a_server_is_the_app_that_answers_until_the_user_names_it() {
        let folder = tempfile::tempdir().unwrap();
        let backend = start_test_backend(folder.path()).await;
        let answers = Arc::new(Mutex::new(HashMap::from([
            ("/v1/models", list_ids(&["m"])),
            ("/version", json!({ "version": "1" })),
        ])));
        let address = serve_app(Arc::clone(&answers)).await;
        let AddServerOutcome::Saved { provider } = backend.add_local_server(address.clone()).await.unwrap() else {
            panic!("not added");
        };
        let read = async || {
            let settings = backend.list_provider_settings(ProviderScan::Saved).await.unwrap();
            settings.servers.into_iter().find(|s| s.provider == provider).unwrap()
        };
        let app = |row: &ProviderSetting| (row.server_app.clone(), row.app_is_proven);
        let row = read().await;
        assert_eq!(app(&row), (Some("vllm".into()), true));
        assert_eq!(
            (row.status, row.api_key),
            (ProviderStatus::On, None),
            "no key nobody typed"
        );

        // LM Studio takes the port: it answers 200 to a path it doesn't know.
        *answers.lock() = HashMap::from([
            ("/v1/models", list_ids(&["n"])),
            ("/api/v0/models", list_ids(&["n"])),
            ("/version", json!({ "error": "Unexpected endpoint" })),
            ("/api/version", json!({ "error": "Unexpected endpoint" })),
        ]);
        let row = read().await;
        assert_eq!(app(&row), (Some("lmstudio".into()), true));
        assert_eq!(row.models[0].id, "n");

        // Then an app that proves nothing.
        *answers.lock() = HashMap::from([("/v1/models", list_ids(&["n"]))]);
        assert_eq!(app(&read().await), (None, false));

        let name = |app: Option<&str>| ProviderChange::SetServerApp {
            provider: provider.clone(),
            app: app.map(Into::into),
        };
        for named in [Some("sglang"), None] {
            backend.update_providers(name(named)).await.unwrap();
            answers.lock().insert("/version", json!({ "version": "1" }));
            assert_eq!(
                app(&read().await),
                (named.map(Into::into), false),
                "the user's name stays"
            );
        }
    }

    // T1: a new address keeps the app proved at the old one, with no way to change it.
    #[tokio::test]
    async fn a_new_address_forgets_what_the_old_one_proved_and_unreadable_models_are_kept() {
        let folder = tempfile::tempdir().unwrap();
        let backend = start_test_backend(folder.path()).await;
        let answers = HashMap::from([
            ("/v1/models", list_ids(&["m"])),
            ("/version", json!({ "version": "1" })),
        ]);
        let address = serve_app(Arc::new(Mutex::new(answers))).await;
        let AddServerOutcome::Saved { provider } = backend.add_local_server(address).await.unwrap() else {
            panic!("not added");
        };
        let unreadable = json!([{ "id": "m" }, { "id": 7 }]);
        let kept = unreadable.clone();
        roci_core::settings::edit_provider(backend.store(), provider.clone(), move |row| {
            row.data.insert("models".into(), kept);
            Ok(())
        })
        .await
        .unwrap();
        backend.list_provider_settings(ProviderScan::Saved).await.unwrap();
        let read = async || {
            let rows = roci_core::settings::list_providers(backend.store()).await.unwrap();
            read_data(rows.iter().find(|row| row.provider == provider))
        };
        assert_eq!(read().await["models"], unreadable);
        assert!(is_server_app_proven(&read().await));
        let url = Some("http://127.0.0.1:1/v1".into());
        let change = ProviderChange::SetBaseUrl {
            provider: provider.clone(),
            url,
        };
        backend.update_providers(change).await.unwrap();
        assert!(!is_server_app_proven(&read().await) && !read().await.contains_key("server_app"));
    }
}
