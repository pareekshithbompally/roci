//! Image models: what Settings › Default Models offers, whether each can run now, and the model to call.

use serde::{Deserialize, Serialize};

use super::credentials::find_credentials_error;
use super::records::list_job_records;
use super::sources::{ResolvedModel, get_provider_title, resolve_provider_model};
use super::spine::ModelJob;
use super::{ModelProvider, SettingValues, get_setting_text};
use crate::models::facts::Catalog;
use crate::settings::SettingKey;
use crate::settings::default_models::ModelChoiceJob;
use crate::transcription::catalog::ModelCredit;
use crate::{Error, Recovery, Result};

/// Providers the app makes images with; their models are the ones the user added.
const IMAGE_ENGINES: &[&str] = &["openai", "gemini"];

const CHOOSE_IMAGE_MODEL: &str = "Choose an image model in Settings › Default Models.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ImageModelOption {
    pub provider: String,
    pub model: String,
    pub label: String,
    /// Its provider is on and has a key.
    pub ready: bool,
    /// What it needs when not ready.
    pub step: Option<super::records::SetupStep>,
}

/// The image models the user added, on providers the app can make images with.
pub fn list_image_model_options(catalog: &Catalog, providers: &[ModelProvider]) -> Vec<ImageModelOption> {
    list_job_records(catalog, providers, ModelJob::Image)
        .into_iter()
        .filter(|r| IMAGE_ENGINES.contains(&r.provider.as_str()))
        .map(|r| ImageModelOption {
            provider: r.provider,
            model: r.id,
            label: r.label,
            ready: r.ready,
            step: r.step,
        })
        .collect()
}

/// The credit for the model that made an image, named as Default Models names it; one no longer offered keeps its id.
pub fn credit_image_model(
    provider: &str,
    model: &str,
    options: &[ImageModelOption],
    providers: &[ModelProvider],
) -> ModelCredit {
    let offered = options
        .iter()
        .find(|option| option.provider == provider && option.model == model);
    ModelCredit {
        provider: provider.into(),
        provider_title: get_provider_title(provider, providers),
        model: model.into(),
        label: offered.map_or_else(|| model.into(), |option| option.label.clone()),
        logo: None,
        maker: None,
    }
}

/// The chosen image model's provider and model, when both are set.
pub fn read_image_choice(settings: &SettingValues) -> Option<(&str, &str)> {
    let text = |key| get_setting_text(settings, key).filter(|s| !s.is_empty());
    Some((text(SettingKey::ImageProvider)?, text(SettingKey::ImageModel)?))
}

/// Chat can make images: an image model is chosen.
pub fn has_image_model(settings: &SettingValues) -> bool {
    read_image_choice(settings).is_some()
}

/// The chosen image model with its key; `Error::SetupRequired` with the user-facing reason when it can't run.
pub fn resolve_image_model(settings: &SettingValues, providers: &[ModelProvider]) -> Result<ResolvedModel> {
    let choose = || {
        Error::setup_required(
            Recovery::ChooseModel {
                job: ModelChoiceJob::Image,
            },
            CHOOSE_IMAGE_MODEL,
        )
    };
    let (provider, model) = read_image_choice(settings).ok_or_else(choose)?;
    if let Some(error) = find_credentials_error(provider, providers) {
        return Err(Error::setup_required(
            Recovery::AddApiKey {
                provider: provider.to_string(),
            },
            error,
        ));
    }
    resolve_provider_model(provider, model, providers).ok_or_else(choose)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::registry::records::tests::keyed;
    use crate::models::registry::sources::tests::settings;
    use serde_json::json;

    // T1: image models are offered from providers that can't make images, or a keyless one shows ready.
    #[test]
    fn offers_image_models_on_providers_that_make_images_only() {
        let providers = [
            keyed("openai", &["gpt-image-2", "gpt-6"], "k"),
            keyed("openrouter", &["some-image-model"], "k"),
            keyed("gemini", &["imagen-4"], ""),
        ];
        let options = list_image_model_options(&Catalog::empty(), &providers);
        assert_eq!(
            options.iter().map(|o| (o.model.as_str(), o.ready)).collect::<Vec<_>>(),
            vec![("gpt-image-2", true), ("imagen-4", false)]
        );
        assert_eq!(
            options[1].step,
            Some(super::super::records::SetupStep::AddApiKey {
                provider: "gemini".into(),
                title: "Gemini".into()
            })
        );
    }

    // T2: image generation runs with no model chosen or no key instead of naming the setup step.
    #[test]
    fn the_chosen_image_model_resolves_or_says_what_to_do() {
        let providers = [keyed("openai", &["gpt-image-2"], "k")];
        let none = SettingValues::new();
        assert!(!has_image_model(&none));
        assert_eq!(
            resolve_image_model(&none, &providers).unwrap_err().to_string(),
            format!("setup required: {CHOOSE_IMAGE_MODEL}")
        );
        let chosen = settings(json!({ "imageProvider": "openai", "imageModel": "gpt-image-2" }));
        assert!(has_image_model(&chosen));
        assert_eq!(
            resolve_image_model(&chosen, &providers).unwrap().model_id,
            "gpt-image-2"
        );
        let keyless = [keyed("openai", &["gpt-image-2"], "")];
        assert_eq!(
            resolve_image_model(&chosen, &keyless).unwrap_err().to_string(),
            "setup required: Configure OpenAI API key in Settings → Providers."
        );
    }
}
