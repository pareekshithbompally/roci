//! Cloud voice (read aloud) and image credentials from the saved providers, with the reason the user reads when a provider
//! can't run. Transcription is local only (docs/adr/0016) and needs none.

use super::ModelProvider;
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

/// The cloud voice provider and model to call, with its key and base URL (the old app's wording, shared with the
/// transcription it once served); `Error::SetupRequired` with the user-facing reason when it
/// can't run.
pub fn resolve_speech_model(provider_id: &str, model_id: &str, providers: &[ModelProvider]) -> Result<ResolvedModel> {
    if let Some(error) = find_credentials_error(provider_id, providers) {
        return Err(Error::setup_required(
            Recovery::AddApiKey {
                provider: provider_id.to_string(),
            },
            error,
        ));
    }
    resolve_provider_model(provider_id, model_id, providers).ok_or_else(|| {
        Error::setup_required(
            Recovery::ChooseModel {
                job: ModelChoiceJob::ReadAloud,
            },
            "Choose a transcription model in Settings › Default Models.",
        )
    })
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
        let resolved = resolve_speech_model("groq", "whisper-large-v3", &[provider.clone()]).unwrap();
        assert_eq!(resolved.base_url, "https://api.groq.com/openai/v1");
        assert_eq!(resolved.api_key, "settings-key");
        assert_eq!(
            resolve_speech_model("groq", "", &[provider]).unwrap_err().to_string(),
            "setup required: Choose a transcription model in Settings › Default Models."
        );
    }
}
