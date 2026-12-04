//! Providers: the AI services and local servers models run on, their saved rows and their model lists, and the model
//! pickers built from them.

use roci_ai::providers::openai_compatible::{LocalRow, detect_local_servers, list_local_rows};
use roci_ai::providers::{GroupedChoices, fetch_provider_models, group_choices};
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
    pub async fn list_local_servers(&self, scan_this_device: bool) -> ApiResult<Vec<LocalRow>> {
        let (_, providers) = self.read_settings_and_providers().await?;
        let servers = detect_local_servers(&providers, scan_this_device).await;
        Ok(list_local_rows(servers, &providers))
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
