//! Media model credentials from the saved providers, with the reason the user reads when a provider can't run.

use super::ModelProvider;
use super::keys::ModelRef;
use super::sources::{ResolvedModel, get_provider_title, read_provider_credentials, resolve_provider_model};
use crate::settings::default_models::ModelChoiceJob;
use crate::{Error, Recovery, Result};

/// Why a keyed provider can't run (off, or no API key), or None when it can.
pub fn find_credentials_error(provider_id: &str, providers: &[ModelProvider]) -> Option<String> {
    let Some(provider) = providers.iter().find(|p| p.active && p.provider == provider_id) else {
        return Some(format!("Provider \"{provider_id}\" is not configured or is inactive."));
    };
    let (api_key, _) = read_provider_credentials(provider);
    if api_key.trim().is_empty() {
        return Some(format!(
            "Configure {} API key in Settings → Providers.",
            get_provider_title(provider_id, providers)
        ));
    }
    None
}

/// `SetupRequired`, saying what to do, when a keyed provider can't run.
pub fn check_credentials(provider: &str, providers: &[ModelProvider]) -> Result<()> {
    match find_credentials_error(provider, providers) {
        Some(error) => Err(Error::setup_required(
            Recovery::AddApiKey {
                provider: provider.to_owned(),
            },
            error,
        )),
        None => Ok(()),
    }
}

/// A chosen media model with its key and base URL, or `SetupRequired` saying what to do.
pub fn resolve_media_model(
    model: &ModelRef,
    providers: &[ModelProvider],
    job: ModelChoiceJob,
) -> Result<ResolvedModel> {
    check_credentials(&model.provider, providers)?;
    resolve_provider_model(&model.provider, &model.model, providers)
        .ok_or_else(|| Error::setup_required(Recovery::ChooseModel { job }, job.choose_text()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::registry::sources::tests::make_provider;

    // T1: an off or keyless provider fails without saying which step to take.
    #[test]
    fn an_off_or_keyless_provider_says_why() {
        assert_eq!(
            find_credentials_error("openai", &[]).as_deref(),
            Some("Provider \"openai\" is not configured or is inactive.")
        );
        let mut keyless = make_provider("openai", true, &[]);
        keyless.api_key = Some("  ".into());
        keyless.settings.clear();
        assert_eq!(
            find_credentials_error("openai", &[keyless]).as_deref(),
            Some("Configure OpenAI API key in Settings → Providers.")
        );
    }

    // T2: a speech model with no saved base URL misses its provider's default, or an empty choice isn't a setup error.
    #[test]
    fn a_keyed_provider_resolves_any_model_with_its_default_base_url() {
        let mut provider = make_provider("groq", true, &[]);
        provider.base_url = None;
        let job = ModelChoiceJob::Transcription;
        let resolved =
            resolve_media_model(&ModelRef::new("groq", "whisper-large-v3"), &[provider.clone()], job).unwrap();
        assert_eq!(resolved.base_url, "https://api.groq.com/openai/v1");
        assert_eq!(resolved.api_key, "settings-key");
        assert_eq!(
            resolve_media_model(&ModelRef::new("groq", ""), &[provider], job)
                .unwrap_err()
                .to_string(),
            "setup required: Choose a transcription model in Settings › Default Models."
        );
    }
}
