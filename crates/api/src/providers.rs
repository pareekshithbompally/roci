//! Providers: the AI services and local servers models run on, their saved rows and their model lists, and the model
//! pickers built from them.

use roci_ai::providers::openai_compatible::{
    LOCAL_SERVERS, LocalRow, LocalServer, detect_local_servers, get_server_app_for_style, get_server_host,
    list_local_rows, list_server_models, make_custom_server_id, make_local_provider, needs_https, normalize_local_url,
    probe_timeout, sync_models,
};
use roci_ai::providers::{GroupedChoices, fetch_provider_models, group_choices};
use roci_ai::providers::{ListConnection, find_list_style};
use roci_core::models::registry::ModelProvider;
use roci_core::models::registry::records::{list_job_choices, make_record_key};
use roci_core::models::registry::report::ListedModel;
use roci_core::models::registry::sources::{get_provider_title, list_model_sources};
use roci_core::models::registry::spine::ModelJob;
use roci_core::settings::providers::{self, ProviderRow, ProviderUpsertInput};

use crate::{ApiError, ApiResult, Backend};

impl Backend {
    /// Every saved provider, each with its API key opened.
    pub async fn list_providers(&self) -> ApiResult<Vec<ProviderRow>> {
        Ok(roci_core::settings::list_providers(self.store()).await?)
    }

    /// Saves a provider, its API key sealed into its row.
    pub async fn save_provider(&self, input: ProviderUpsertInput) -> ApiResult<()> {
        Ok(roci_core::settings::save_provider(self.store(), input).await?)
    }

    pub async fn delete_provider(&self, provider: String) -> ApiResult<()> {
        Ok(self
            .store()
            .run_blocking(move |conn| providers::delete_provider(conn, &provider))
            .await?)
    }

    /// A saved provider's models, from its own list (Test, Add Model).
    pub async fn list_provider_models(&self, provider: String) -> ApiResult<Vec<ListedModel>> {
        let (_, providers) = self.read_settings_and_providers().await?;
        let saved = providers
            .iter()
            .find(|p| p.provider == provider)
            .ok_or_else(|| ApiError::new("not_found", format!("no provider {provider}")))?;
        Ok(fetch_provider_models(saved).await?)
    }

    /// The Local list: servers found on this Mac (and, with `scan_this_device`, the known ports) beside the saved ones.
    /// A saved server that answers has its models synced as it lists them now (renames and overrides kept, new ones
    /// added, gone ones dropped), as the old app did on each scan.
    pub async fn list_local_servers(&self, scan_this_device: bool) -> ApiResult<Vec<LocalRow>> {
        let (_, providers) = self.read_settings_and_providers().await?;
        let servers = detect_local_servers(&providers, scan_this_device).await;
        let rows = list_local_rows(servers, &providers);
        let mut synced = Vec::new();
        for row in &rows {
            let Some(saved) = row.saved.as_ref().filter(|_| row.server.running) else {
                continue;
            };
            let models = sync_models(&saved.models, &row.server.models);
            if models != saved.models {
                self.save_provider_keeping_data(&ModelProvider {
                    models,
                    ..saved.clone()
                })
                .await?;
                synced.push(saved.provider.clone());
            }
        }
        if synced.is_empty() {
            return Ok(rows);
        }
        let (_, providers) = self.read_settings_and_providers().await?;
        Ok(rows
            .into_iter()
            .map(|row| LocalRow {
                saved: providers.iter().find(|p| p.provider == row.server.id).cloned(),
                ..row
            })
            .collect())
    }

    /// Saves a server by its address (Add Server, or switching on a detected or known one) and returns its provider id:
    /// a known app's port gets its id (`local:ollama`), any other address `local:<host:port>`. `require_answer` asks
    /// the server for its models first (a typo or a stopped server fails); without it a known server not running yet
    /// is saved with no models. An address already saved is returned as it is.
    pub async fn add_local_server(&self, address: String, require_answer: bool) -> ApiResult<String> {
        let base_url = normalize_local_url(&address)
            .ok_or_else(|| ApiError::new("invalid_input", format!("invalid_address: {address}")))?;
        if needs_https(&base_url) {
            return Err(ApiError::new("invalid_input", format!("needs_https: {base_url}")));
        }
        let host = get_server_host(&base_url).unwrap_or_default();
        let known = LOCAL_SERVERS.iter().find(|entry| is_on_this_device(&host, entry.port));
        let id = match known {
            Some(entry) => entry.id.to_string(),
            None => make_custom_server_id(&base_url)
                .ok_or_else(|| ApiError::new("invalid_input", format!("invalid_address: {address}")))?,
        };
        let (_, providers) = self.read_settings_and_providers().await?;
        if providers.iter().any(|p| p.provider == id) {
            return Ok(id);
        }
        let listed = list_server_models(&id, &base_url).await;
        if require_answer && listed.is_none() {
            return Err(ApiError::new("not_found", base_url));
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
        self.save_provider_keeping_data(&make_local_provider(&server, server_app))
            .await?;
        Ok(id)
    }

    /// Saves `provider` over its saved row, keeping the row's data fields it doesn't hold (a cloud provider's
    /// connection check, its Browse link).
    async fn save_provider_keeping_data(&self, provider: &ModelProvider) -> ApiResult<()> {
        let rows = roci_core::settings::list_providers(self.store()).await?;
        let old = rows
            .iter()
            .find(|row| row.provider == provider.provider)
            .and_then(|row| row.data.as_deref());
        Ok(roci_core::settings::save_provider(self.store(), provider.to_upsert_input(old)).await?)
    }

    /// The picker for one job: usable models by provider, then the ones that need setup. Each choice's value is its
    /// key (`provider::model`), what the setting stores.
    pub async fn list_model_choices(&self, job: ModelJob) -> ApiResult<GroupedChoices> {
        let (settings, providers) = self.read_settings_and_providers().await?;
        let local = self.inner.models.list_models().await?;
        let sources: Vec<ModelProvider> = list_model_sources(&providers, &settings, &local);
        let catalog = self.inner.models_dev.get_catalog();
        let choices = list_job_choices(&catalog, &sources, job, make_record_key);
        Ok(group_choices(choices, |provider| {
            get_provider_title(provider, &sources)
        }))
    }
}

/// Whether `host` (`host:port`) is this device on `port`: where the known apps are scanned.
fn is_on_this_device(host: &str, port: u16) -> bool {
    ["localhost", "127.0.0.1", "[::1]"]
        .iter()
        .any(|name| host == format!("{name}:{port}"))
}
