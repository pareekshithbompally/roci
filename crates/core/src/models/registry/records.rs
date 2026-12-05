//! The model registry: one record per model across every source, and which records fit a job.

use serde::{Deserialize, Serialize};

use super::keys::{ModelRef, make_model_key};
use super::profile::{ModelProfile, read_profile};
use super::sources::{ON_DEVICE_PROVIDER, is_local_provider, read_readiness};
use super::spine::{Modality, ModelJob};
use super::{ModelProvider, SavedModel};
use crate::models::facts::Catalog;

/// Speech providers that exist only while an integration is on (Hex in Integrations, Apple Intelligence in Providers).
pub const INTEGRATION_PROVIDERS: &[&str] = &["hex", "apple-intelligence"];

/// Where a model runs: a cloud API, this device, a server the user runs, or an integration (Apple, Hex).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelSource {
    Cloud,
    OnDevice,
    YourServer,
    Integration,
}

pub fn read_model_source(provider: &str) -> ModelSource {
    if provider == ON_DEVICE_PROVIDER {
        ModelSource::OnDevice
    } else if is_local_provider(provider) {
        ModelSource::YourServer
    } else if INTEGRATION_PROVIDERS.contains(&provider) {
        ModelSource::Integration
    } else {
        ModelSource::Cloud
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ModelRecord {
    pub provider: String,
    pub id: String,
    pub label: String,
    pub source: ModelSource,
    #[serde(flatten)]
    pub profile: ModelProfile,
    /// Can run now; otherwise `step` is what it needs first.
    pub ready: bool,
    pub step: Option<SetupStep>,
}

/// What a model that can't run yet needs first, as a picker says it (and runs it, where the app can).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SetupStep {
    /// Its provider has no API key.
    AddApiKey { provider: String, title: String },
    /// A model on this device, not downloaded yet.
    Download { model: String, bytes: u64 },
    /// Speech Recognition access, not granted yet.
    AllowSpeechRecognition,
    /// Apple's speech model for the spoken language, not downloaded yet.
    DownloadSpeechLanguage,
    /// Hex isn't running.
    OpenHex,
    /// Hex runs but has no speech model.
    DownloadInHex,
    /// This Mac can't run it.
    Unavailable,
}

fn make_record(
    catalog: &Catalog,
    provider: &ModelProvider,
    model: &SavedModel,
    sources: &[ModelProvider],
) -> ModelRecord {
    let (ready, step) = read_readiness(provider, model, sources);
    ModelRecord {
        provider: provider.provider.clone(),
        id: model.id.clone(),
        label: model.display_name().to_string(),
        source: read_model_source(&provider.provider),
        profile: read_profile(catalog, &provider.provider, model),
        ready,
        step,
    }
}

/// Every model on the active sources, described once.
pub fn list_model_records(catalog: &Catalog, sources: &[ModelProvider]) -> Vec<ModelRecord> {
    sources
        .iter()
        .filter(|p| p.active)
        .flat_map(|p| p.models.iter().map(move |m| make_record(catalog, p, m, sources)))
        .collect()
}

/// A job's models: the ones the user added that fit it, on the active providers.
pub fn list_job_records(catalog: &Catalog, sources: &[ModelProvider], job: ModelJob) -> Vec<ModelRecord> {
    filter_models_for(list_model_records(catalog, sources), job)
}

/// One entry in a model picker (Settings › Default Models): any job, any source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ModelChoice {
    /// What the setting stores (its key, `provider::model`, unless the caller stores something else).
    pub value: String,
    pub provider: String,
    pub model_id: String,
    pub label: String,
    /// Can run now; otherwise listed under "Needs setup" with what it needs.
    pub ready: bool,
    pub step: Option<SetupStep>,
    /// The Hugging Face org that made it, for its icon while Model Icons is on (`find_model_maker`).
    pub maker: Option<String>,
    /// Its provider's logo tile (`get_provider_logo`); None: the neutral server glyph.
    pub logo: Option<String>,
    /// What it takes, gives and can do, for its picker row's chips; None when only its provider's default describes it.
    pub profile: Option<ModelProfile>,
}

/// The key a choice stores by default: `provider::model`.
pub fn make_record_key(record: &ModelRecord) -> String {
    make_model_key(&ModelRef::new(&record.provider, &record.id))
}

/// A job's models as picker choices; `value_of` is what the setting stores (`make_record_key` for its key).
pub fn list_job_choices(
    catalog: &Catalog,
    sources: &[ModelProvider],
    job: ModelJob,
    value_of: impl Fn(&ModelRecord) -> String,
) -> Vec<ModelChoice> {
    list_job_records(catalog, sources, job)
        .into_iter()
        .map(|r| ModelChoice {
            value: value_of(&r),
            maker: super::sources::find_model_maker(&r.provider, &r.id),
            logo: super::sources::get_provider_logo(&r.provider, sources),
            provider: r.provider,
            model_id: r.id,
            label: r.label,
            ready: r.ready,
            step: r.step,
            profile: r.profile.shown(),
        })
        .collect()
}

/// Chat models still on their way to this device that a setting already names (Download and Use saves them before
/// they land): choices under Needs Setup with their download, so a picker shows what is saved.
pub fn list_pending_choices(local: &[crate::models::status::ModelStatus], saved: &[&str]) -> Vec<ModelChoice> {
    local
        .iter()
        .filter(|m| m.kind == crate::models::catalog::Kind::Chat && !m.installed)
        .filter_map(|m| {
            let value = make_model_key(&ModelRef::new(ON_DEVICE_PROVIDER, m.id));
            saved.contains(&value.as_str()).then(|| ModelChoice {
                value,
                provider: ON_DEVICE_PROVIDER.into(),
                model_id: m.id.into(),
                label: m.name.into(),
                ready: false,
                step: Some(SetupStep::Download {
                    model: m.id.into(),
                    bytes: m.bytes,
                }),
                maker: Some(m.maker.into()),
                logo: super::sources::get_provider_logo(ON_DEVICE_PROVIDER, &[]),
                profile: None,
            })
        })
        .collect()
}

/// A model fits a job when it takes the job's input and gives its output (chat: text in, text out).
pub fn fits_job(input: &[Modality], output: &[Modality], job: ModelJob) -> bool {
    let (takes, gives) = job.shape();
    input.contains(&takes) && output.contains(&gives)
}

pub fn filter_models_for(records: Vec<ModelRecord>, job: ModelJob) -> Vec<ModelRecord> {
    records
        .into_iter()
        .filter(|r| fits_job(&r.profile.input, &r.profile.output, job))
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::models::registry::profile::tests::ALL_DEFAULT;
    use Modality::*;

    pub(crate) fn keyed(provider: &str, ids: &[&str], api_key: &str) -> ModelProvider {
        ModelProvider {
            provider: provider.into(),
            active: true,
            api_key: Some(api_key.into()),
            models: ids.iter().map(|id| SavedModel::new(*id)).collect(),
            ..Default::default()
        }
    }

    pub(crate) fn record(provider: &str, id: &str, input: &[Modality], output: &[Modality]) -> ModelRecord {
        ModelRecord {
            provider: provider.into(),
            id: id.into(),
            label: id.into(),
            source: ModelSource::Cloud,
            profile: ModelProfile {
                input: input.to_vec(),
                output: output.to_vec(),
                tools: false,
                reasoning: false,
                context_tokens: None,
                known: false,
                source_of: ALL_DEFAULT,
                corrected_inputs: vec![],
            },
            ready: true,
            step: None,
        }
    }

    fn ids(records: &[ModelRecord]) -> Vec<&str> {
        records.iter().map(|r| r.id.as_str()).collect()
    }

    #[test]
    fn a_job_lists_nothing_the_user_did_not_add() {
        let empty = Catalog::empty();
        assert!(list_job_records(&empty, &[keyed("openai", &[], "k")], ModelJob::Transcribe).is_empty());
        assert!(list_job_records(&empty, &[keyed("gemini", &[], "k")], ModelJob::Speak).is_empty());
    }

    #[test]
    fn every_added_model_is_named_the_users_rename_else_its_id() {
        let mut provider = keyed("openai", &[], "k");
        provider.models = vec![
            SavedModel {
                display_name: Some("My Whisper".into()),
                ..SavedModel::new("whisper-1")
            },
            SavedModel::new("gpt-4o-transcribe"),
        ];
        let labels: Vec<String> = list_job_records(&Catalog::empty(), &[provider], ModelJob::Transcribe)
            .into_iter()
            .map(|r| r.label)
            .collect();
        assert_eq!(labels, vec!["My Whisper", "gpt-4o-transcribe"]);
    }

    #[test]
    fn geminis_transcribe_and_tts_models_land_under_their_jobs_not_chat() {
        let providers = [keyed("gemini", &["gemini-3.5-transcribe", "gemini-3.8-flash-tts"], "k")];
        let empty = Catalog::empty();
        assert!(list_job_records(&empty, &providers, ModelJob::Chat).is_empty());
        assert_eq!(
            ids(&list_job_records(&empty, &providers, ModelJob::Transcribe)),
            vec!["gemini-3.5-transcribe"]
        );
        assert_eq!(
            ids(&list_job_records(&empty, &providers, ModelJob::Speak)),
            vec!["gemini-3.8-flash-tts"]
        );
    }

    #[test]
    fn an_added_model_is_ready_once_its_provider_has_a_key() {
        let records = list_job_records(
            &Catalog::empty(),
            &[keyed("openai", &["whisper-1"], "k")],
            ModelJob::Transcribe,
        );
        assert!(records[0].ready);
        assert_eq!(records[0].step, None);
    }

    #[test]
    fn a_model_fits_every_job_its_modalities_cover() {
        assert!(fits_job(&[Text, Audio], &[Text], ModelJob::Chat));
        assert!(fits_job(&[Text, Audio], &[Text], ModelJob::Transcribe));
        assert!(!fits_job(&[Text, Audio], &[Text], ModelJob::Speak));
    }

    #[test]
    fn speech_voice_and_image_models_stay_out_of_chat_and_unknown_models_fit_nothing() {
        let records = vec![
            record("openai", "stt", &[Audio], &[Text]),
            record("openai", "tts", &[Text], &[Audio]),
            record("openai", "img", &[Text, Image], &[Image]),
            record("openai", "chat", &[Text], &[Text]),
            record("openai", "unknown", &[], &[]),
        ];
        let fit = |job| ids(&filter_models_for(records.clone(), job)).join(",");
        assert_eq!(fit(ModelJob::Chat), "chat");
        assert_eq!(fit(ModelJob::Transcribe), "stt");
        assert_eq!(fit(ModelJob::Speak), "tts");
        assert_eq!(fit(ModelJob::Image), "img");
    }

    #[test]
    fn a_model_that_does_not_take_text_in_is_never_a_chat_model() {
        assert!(!fits_job(&[Audio], &[Text], ModelJob::Chat));
        assert!(!fits_job(&[Image], &[Text], ModelJob::Chat));
        assert!(!fits_job(&[Audio, Image], &[Text, Audio], ModelJob::Chat));
    }

    #[test]
    fn one_record_per_active_model_labelled_by_source_and_ready_once_a_key_is_set() {
        let mut groq = keyed("groq", &["whisper-large-v3"], "k");
        groq.active = false;
        let records = list_model_records(
            &Catalog::empty(),
            &[
                keyed("gemini", &["gemini-3.5-transcribe"], "k"),
                keyed("openai", &["whisper-1"], ""),
                groq,
            ],
        );
        let summary: Vec<(&str, &str, ModelSource, bool)> = records
            .iter()
            .map(|r| (r.provider.as_str(), r.id.as_str(), r.source, r.ready))
            .collect();
        assert_eq!(
            summary,
            vec![
                ("gemini", "gemini-3.5-transcribe", ModelSource::Cloud, true),
                ("openai", "whisper-1", ModelSource::Cloud, false),
            ]
        );
        assert_eq!(
            records[1].step,
            Some(SetupStep::AddApiKey {
                provider: "openai".into(),
                title: "OpenAI".into()
            })
        );
    }

    #[test]
    fn names_where_a_model_runs() {
        assert_eq!(read_model_source("openai"), ModelSource::Cloud);
        assert_eq!(read_model_source("on-device"), ModelSource::OnDevice);
        assert_eq!(read_model_source("local:ollama"), ModelSource::YourServer);
        assert_eq!(read_model_source("apple-intelligence"), ModelSource::Integration);
        assert_eq!(read_model_source("hex"), ModelSource::Integration);
    }
}
