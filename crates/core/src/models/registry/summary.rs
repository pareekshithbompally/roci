//! The model a meeting job runs on, ready to call — or the setup problem in the way, in words that say what to change. One
//! check for every caller: the pipeline returns it, the live notes pane shows it.
//!
//! A setup problem is `Error::SetupRequired` (code `setup_required`) with the sentence the old app showed.

use super::keys::parse_model_key;
use super::sources::{ResolvedModel, get_provider_title, list_model_sources, read_summary_key, resolve_summary_model};
use super::{ModelProvider, SettingValues, read_setting_values};
use crate::models::Models;
use crate::settings::default_models::ModelChoiceJob;
use crate::settings::list_providers;
use crate::store::Store;
use crate::{Error, Recovery, Result};

/// The Summary model (summaries and live notes) among `sources` (`list_model_sources`), or the setup problem in the way.
pub fn get_summary_model(settings: &SettingValues, sources: &[ModelProvider]) -> Result<ResolvedModel> {
    let Some(model) = resolve_summary_model(settings, sources) else {
        let which = match read_summary_key(settings) {
            Some(id) => format!(
                "Summary model \"{}\" isn't available.",
                parse_model_key(id).map_or(id.to_string(), |m| m.model)
            ),
            None => "No Summary model is chosen.".to_string(),
        };
        return Err(Error::setup_required(
            Recovery::ChooseModel {
                job: ModelChoiceJob::Summary,
            },
            format!("{which} Choose one in Settings › Default Models."),
        ));
    };
    match find_missing_key(&model, sources) {
        Some(problem) => Err(problem),
        None => Ok(model),
    }
}

/// A model that needs an API key and has none: the setup problem, in the one wording every job uses; None when it can
/// run. `providers` names a server's app.
pub fn find_missing_key(model: &ResolvedModel, providers: &[ModelProvider]) -> Option<Error> {
    if !model.requires_api_key() || !model.api_key.is_empty() {
        return None;
    }
    Some(Error::setup_required(
        Recovery::AddApiKey {
            provider: model.provider.clone(),
        },
        format!(
            "Add your {} API key in Settings › Providers.",
            get_provider_title(&model.provider, providers)
        ),
    ))
}

/// The Summary model read from the saved settings, providers and this device's chat models, or the setup problem in the
/// way.
pub async fn require_summary_model(store: &Store, models: &Models) -> Result<ResolvedModel> {
    let providers: Vec<ModelProvider> = list_providers(store)
        .await?
        .iter()
        .map(ModelProvider::from_row)
        .collect();
    let settings = store.run_blocking(|conn| read_setting_values(conn)).await?;
    let local = models.list_models().await?;
    get_summary_model(&settings, &list_model_sources(&providers, &settings, &local))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::registry::sources::tests::{make_provider, settings};
    use serde_json::json;

    fn message(result: Result<ResolvedModel>) -> String {
        match result {
            Err(Error::SetupRequired { message, .. }) => message,
            other => panic!("expected a setup problem, got {other:?}"),
        }
    }

    // T1: no summary model, or one that's gone, fails without telling the user what to choose.
    #[test]
    fn a_missing_or_gone_summary_model_says_what_to_do() {
        let gone = settings(json!({ "analyzeModel": "openai::gpt-4o" }));
        let cases = [
            (
                SettingValues::new(),
                "No Summary model is chosen. Choose one in Settings › Default Models.",
            ),
            (
                gone,
                "Summary model \"gpt-4o\" isn't available. Choose one in Settings › Default Models.",
            ),
        ];
        for (chosen, expected) in cases {
            assert_eq!(message(get_summary_model(&chosen, &[])), expected);
        }
    }

    // T2: summaries don't fall back to the chat model, or a missing key isn't the typed setup error.
    #[test]
    fn the_chat_model_stands_in_and_a_missing_key_is_the_problem() {
        let chosen = settings(json!({ "analyzeModel": "", "chatModel": "openai::gpt-4o" }));
        let mut provider = make_provider("openai", true, &["gpt-4o"]);
        provider.api_key = None;
        provider.settings.clear();
        let error = get_summary_model(&chosen, &[provider.clone()]).unwrap_err();
        assert_eq!(error.code(), "setup_required");
        assert_eq!(message(Err(error)), "Add your OpenAI API key in Settings › Providers.");
        provider.api_key = Some("k".into());
        assert_eq!(get_summary_model(&chosen, &[provider]).unwrap().model_id, "gpt-4o");
    }
}
