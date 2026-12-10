//! The model registry: one record per model across every source, and which records fit a job.

use serde::{Deserialize, Serialize};

use super::capabilities::{ShownCapabilities, list_capabilities, list_local_capabilities};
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

/// A media job's models on the user's providers (this device's engines list their own).
pub fn list_media_records(catalog: &Catalog, sources: &[ModelProvider], job: ModelJob) -> Vec<ModelRecord> {
    list_job_records(catalog, sources, job)
        .into_iter()
        .filter(|r| matches!(r.source, ModelSource::Cloud | ModelSource::YourServer))
        .collect()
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
    /// Its capabilities as every list shows them (takes → gives · can).
    pub capabilities: ShownCapabilities,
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
    make_choices(list_job_records(catalog, sources, job), sources, value_of)
}

/// Records as picker choices, each valued by `value_of`.
pub fn make_choices(
    records: Vec<ModelRecord>,
    sources: &[ModelProvider],
    value_of: impl Fn(&ModelRecord) -> String,
) -> Vec<ModelChoice> {
    records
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
            capabilities: list_capabilities(&r.profile),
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
                capabilities: list_local_capabilities(m),
            })
        })
        .collect()
}

/// Read Aloud's voice models (downloadable, ready once here), each valued as the catalog id `core::speech` speaks with.
pub fn list_voice_choices(local: &[crate::models::status::ModelStatus]) -> Vec<ModelChoice> {
    local
        .iter()
        .filter(|m| m.kind == crate::models::catalog::Kind::Voice)
        .map(|m| ModelChoice {
            value: m.id.into(),
            provider: ON_DEVICE_PROVIDER.into(),
            model_id: m.id.into(),
            label: m.name.into(),
            ready: m.installed,
            step: (!m.installed).then(|| SetupStep::Download {
                model: m.id.into(),
                bytes: m.bytes,
            }),
            maker: Some(m.maker.into()),
            logo: super::sources::get_provider_logo(ON_DEVICE_PROVIDER, &[]),
            profile: None,
            capabilities: list_local_capabilities(m),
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

    // T1: a job's picker lists models the user never added.
    // A downloaded voice model missing from Read Aloud's menu, or saved under a value speech can't find.
    #[test]
    fn voice_models_are_read_alouds_choices_valued_by_their_engine_id() {
        let voice = |id: &'static str, installed: bool| crate::models::status::ModelStatus {
            id,
            name: "Voice",
            repository: "org/voice",
            page_url: String::new(),
            maker: "maker",
            kind: crate::models::catalog::Kind::Voice,
            streams: false,
            languages: &[],
            detects_language: false,
            bytes: 7,
            installed,
            downloading: false,
            partial: false,
            context_tokens: None,
            tools: None,
            vision: None,
            quant: None,
            drafts: false,
        };
        let mut chat = voice("chat", true);
        chat.kind = crate::models::catalog::Kind::Chat;
        let choices = list_voice_choices(&[voice("soprano", true), voice("kokoro", false), chat]);
        let shown: Vec<_> = choices
            .iter()
            .map(|c| (c.value.as_str(), c.ready, c.step.is_some()))
            .collect();
        assert_eq!(shown, [("soprano", true, false), ("kokoro", false, true)]);
    }

    #[test]
    fn a_job_lists_nothing_the_user_did_not_add() {
        let empty = Catalog::empty();
        assert!(list_job_records(&empty, &[keyed("openai", &[], "k")], ModelJob::Transcribe).is_empty());
        assert!(list_job_records(&empty, &[keyed("gemini", &[], "k")], ModelJob::Speak).is_empty());
    }

    // T2: a speech, voice or image model shows under Chat, a model that doesn't take text chats, or a model with no
    // known modalities fits a job.
    #[test]
    fn a_model_fits_every_job_its_modalities_cover_and_no_other() {
        let jobs = [ModelJob::Chat, ModelJob::Transcribe, ModelJob::Speak, ModelJob::Image];
        // (input, output) → fits [chat, transcribe, speak, image]
        let cases: [(&[Modality], &[Modality], [bool; 4]); 7] = [
            (&[Text], &[Text], [true, false, false, false]),
            (&[Text, Audio], &[Text], [true, true, false, false]),
            (&[Audio], &[Text], [false, true, false, false]),
            (&[Text], &[Audio], [false, false, true, false]),
            (&[Text, Image], &[Image], [false, false, false, true]),
            (&[Audio, Image], &[Text, Audio], [false, true, false, false]),
            (&[], &[], [false, false, false, false]),
        ];
        for (input, output, fits) in cases {
            let got = jobs.map(|job| fits_job(input, output, job));
            assert_eq!(got, fits, "{input:?} → {output:?}");
        }
    }

    // T3: an off provider's models are offered, or a keyless one's show ready without the step to add its key.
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
}
