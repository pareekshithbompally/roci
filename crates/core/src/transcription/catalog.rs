//! The speech model catalog: what can be picked, whether it can run now, and which engine runs it. Every engine runs on
//! on-device (docs/adr/0016): transcribe.cpp models (`on-device`), Hex, and Apple speech.

use crate::models::registry::records::SetupStep;
use crate::models::registry::sources::get_provider_logo;
use serde::Serialize;

use super::apple::AppleSpeechStatus;
use super::hex::list_installed_hex_models;
use super::types::SpeechSelection;
use crate::integrations::hex::HexStatus;
use crate::models::catalog::Kind;
use crate::models::registry::defaults::{OnDeviceSet, get_on_device_set, make_speech_settings};
use crate::models::registry::keys::ModelRef;
use crate::models::registry::sources::{
    APPLE_INTELLIGENCE_PROVIDER, ON_DEVICE_PROVIDER, get_provider_title, is_apple_intelligence_enabled,
};
use crate::models::registry::{SettingValues, get_setting_text};
use crate::models::status::ModelStatus;
use crate::settings::default_models::ModelChoiceJob;
use crate::settings::default_models::list_patches;
use crate::settings::integrations::{IntegrationKind, is_integration_on};
use crate::settings::personalization::read_personalization;
use crate::settings::{SettingKey, read_settings, update_settings};
use crate::store::Store;
use crate::{Error, Recovery, Result};

/// The running Hex app (no key; its models come from Hex).
pub const HEX_PROVIDER: &str = "hex";
/// Apple speech (Integrations › Apple Intelligence): on-device, no key, one model.
pub const APPLE_SPEECH_PROVIDER: &str = APPLE_INTELLIGENCE_PROVIDER;
pub const APPLE_SPEECH_MODEL: &str = "apple-speech";
const APPLE_SPEECH_LABEL: &str = "Apple Speech";
/// Hex models not offered: Apple speech runs natively (Apple Intelligence), never through Hex.
const HIDDEN_HEX_MODELS: &[&str] = &["apple_speech"];
/// Hex exists on the Mac only.
const HAS_HEX: bool = cfg!(target_os = "macos");
/// Where the user turns each integration on, for messages that send them there.
const INTEGRATIONS_PATH: &str = "Settings › Integrations";
const APPLE_INTELLIGENCE_PATH: &str = "Settings › Providers › On this device";
/// No speech model chosen.
pub(crate) const CHOOSE_SPEECH_MODEL: &str = "Choose a transcription model in Settings › Default Models.";
/// Its recovery.
pub(crate) const CHOOSE_TRANSCRIPTION: Recovery = Recovery::ChooseModel {
    job: ModelChoiceJob::Transcription,
};

/// The engine a speech model runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeechAdapter {
    Hex,
    AppleSpeech,
    OnDevice,
}

impl SpeechAdapter {
    /// Longest part in seconds (32 kB/s): Hex takes up to 64 MiB; the on-device engines take the same.
    pub fn part_seconds(self) -> usize {
        match self {
            SpeechAdapter::Hex | SpeechAdapter::AppleSpeech | SpeechAdapter::OnDevice => 900,
        }
    }
}

/// The engine that runs `selection`; None for a model nothing here runs (a cloud model a saved choice may still name).
pub fn find_speech_adapter(selection: &SpeechSelection) -> Option<SpeechAdapter> {
    match selection.provider.as_str() {
        HEX_PROVIDER => Some(SpeechAdapter::Hex),
        APPLE_SPEECH_PROVIDER => Some(SpeechAdapter::AppleSpeech),
        ON_DEVICE_PROVIDER => Some(SpeechAdapter::OnDevice),
        _ => None,
    }
}

/// Whether `provider` is an on-device speech engine.
pub fn is_local_speech_provider(provider: &str) -> bool {
    [HEX_PROVIDER, APPLE_SPEECH_PROVIDER, ON_DEVICE_PROVIDER].contains(&provider)
}

/// One entry in the speech model picker.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct SpeechModelOption {
    pub provider: String,
    pub model: String,
    pub label: String,
    pub ready: bool,
    /// Known to stream (its engine's catalog says so).
    pub live: bool,
    /// What it needs when not ready.
    pub step: Option<SetupStep>,
    /// The Hugging Face org that made it, for its icon while Model Icons is on.
    pub maker: Option<String>,
    /// Its provider's name and logo tile, for the menu group it shows under.
    pub provider_title: String,
    pub logo: Option<String>,
}

impl SpeechModelOption {
    fn key(&self) -> (&str, &str) {
        (&self.provider, &self.model)
    }
}

/// A model that did some work (a dictation's, later a meeting's), as the screens credit it: its provider and model,
/// their names, and what its logo tile is drawn from.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ModelCredit {
    pub provider: String,
    pub provider_title: String,
    pub model: String,
    /// Its readable name: the catalog's label, else its id.
    pub label: String,
    pub logo: Option<String>,
    pub maker: Option<String>,
}

/// The credit for a stored `provider::model` key, named as the picker names it; a model no longer offered keeps its
/// ids and its provider's name. None when `key` names no model.
pub fn credit_speech_model(key: &str, options: &[SpeechModelOption]) -> Option<ModelCredit> {
    let selection = SpeechSelection::from_key(key)?;
    let offered = options
        .iter()
        .find(|option| option.key() == (selection.provider.as_str(), selection.model.as_str()));
    Some(match offered {
        Some(option) => ModelCredit {
            provider: option.provider.clone(),
            provider_title: option.provider_title.clone(),
            model: option.model.clone(),
            label: option.label.clone(),
            logo: option.logo.clone(),
            maker: option.maker.clone(),
        },
        None => ModelCredit {
            provider_title: get_provider_title(&selection.provider, &[]),
            label: selection.model.clone(),
            provider: selection.provider,
            model: selection.model,
            logo: None,
            maker: None,
        },
    })
}

/// The engines on offer; one is present only while its integration is on (`Some`), with its status when known.
#[derive(Debug, Default)]
pub struct SpeechSources {
    /// The curated models (only speech models are offered).
    pub on_device: Option<Vec<ModelStatus>>,
    pub hex: Option<Option<HexStatus>>,
    pub apple_speech: Option<Option<AppleSpeechStatus>>,
}

/// Ready to transcribe: available, allowed, and the language model downloaded.
pub fn is_apple_speech_ready(status: Option<&AppleSpeechStatus>) -> bool {
    status.is_some_and(|s| s.available && s.authorization == "authorized" && s.installed)
}

/// What stands between Apple speech and transcribing: the prompt (undecided), a denial, or the model download.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AppleSpeechStep {
    Ask,
    Denied,
    Download,
}

/// Apple speech's next setup step; None when it's ready or this device doesn't have it.
pub fn find_apple_speech_step(status: Option<&AppleSpeechStatus>) -> Option<AppleSpeechStep> {
    let status = status.filter(|s| s.available)?;
    if is_apple_speech_ready(Some(status)) {
        return None;
    }
    Some(match status.authorization.as_str() {
        "not_determined" => AppleSpeechStep::Ask,
        "authorized" => AppleSpeechStep::Download,
        _ => AppleSpeechStep::Denied,
    })
}

/// The next step when Apple speech can't run yet; None when ready.
pub fn find_apple_speech_setup(status: Option<&AppleSpeechStatus>) -> Option<SetupStep> {
    if !status.is_some_and(|s| s.available) {
        return Some(SetupStep::Unavailable);
    }
    find_apple_speech_step(status).map(|step| match step {
        AppleSpeechStep::Ask | AppleSpeechStep::Denied => SetupStep::AllowSpeechRecognition,
        AppleSpeechStep::Download => SetupStep::DownloadSpeechLanguage,
    })
}

/// The on-device engine: every curated speech model; one not downloaded yet shows its size.
fn list_on_device_options(models: &[ModelStatus]) -> Vec<SpeechModelOption> {
    models
        .iter()
        .filter(|m| m.kind == Kind::Speech)
        .map(|m| SpeechModelOption {
            provider: ON_DEVICE_PROVIDER.into(),
            model: m.id.into(),
            label: m.name.into(),
            ready: m.installed,
            live: m.streams,
            step: (!m.installed).then(|| SetupStep::Download {
                model: m.id.to_string(),
                bytes: m.bytes,
            }),
            maker: Some(m.maker.to_string()),
            provider_title: get_provider_title(ON_DEVICE_PROVIDER, &[]),
            logo: get_provider_logo(ON_DEVICE_PROVIDER, &[]),
        })
        .collect()
}

fn list_hex_options(status: Option<&HexStatus>) -> Vec<SpeechModelOption> {
    let installed: Vec<_> = list_installed_hex_models(status)
        .into_iter()
        .filter(|m| !HIDDEN_HEX_MODELS.contains(&m.id.as_str()))
        .collect();
    if !installed.is_empty() {
        return installed
            .into_iter()
            .map(|m| SpeechModelOption {
                provider: HEX_PROVIDER.into(),
                model: m.id.clone(),
                label: m.name.clone(),
                ready: true,
                live: false,
                step: None,
                maker: None,
                provider_title: get_provider_title(HEX_PROVIDER, &[]),
                logo: get_provider_logo(HEX_PROVIDER, &[]),
            })
            .collect();
    }
    let step = if status.is_some_and(|s| s.running) {
        SetupStep::DownloadInHex
    } else {
        SetupStep::OpenHex
    };
    vec![SpeechModelOption {
        provider: HEX_PROVIDER.into(),
        model: String::new(),
        label: "Hex".into(),
        ready: false,
        live: false,
        step: Some(step),
        maker: None,
        provider_title: get_provider_title(HEX_PROVIDER, &[]),
        logo: get_provider_logo(HEX_PROVIDER, &[]),
    }]
}

fn make_apple_speech_option(status: Option<&AppleSpeechStatus>) -> SpeechModelOption {
    SpeechModelOption {
        provider: APPLE_SPEECH_PROVIDER.into(),
        model: APPLE_SPEECH_MODEL.into(),
        label: APPLE_SPEECH_LABEL.into(),
        ready: is_apple_speech_ready(status),
        live: true,
        step: find_apple_speech_setup(status),
        maker: None,
        provider_title: get_provider_title(APPLE_SPEECH_PROVIDER, &[]),
        logo: get_provider_logo(APPLE_SPEECH_PROVIDER, &[]),
    }
}

/// Every speech model in picker order (Apple speech, this device's, Hex); the first entry per selection wins.
pub fn list_speech_model_options(sources: &SpeechSources) -> Vec<SpeechModelOption> {
    let options = sources
        .apple_speech
        .as_ref()
        .map(|status| make_apple_speech_option(status.as_ref()))
        .into_iter()
        .chain(
            sources
                .on_device
                .as_deref()
                .map(list_on_device_options)
                .unwrap_or_default(),
        )
        .chain(
            sources
                .hex
                .as_ref()
                .map(|status| list_hex_options(status.as_ref()))
                .unwrap_or_default(),
        );
    let mut unique: Vec<SpeechModelOption> = Vec::new();
    for option in options {
        if !unique.iter().any(|o| o.key() == option.key()) {
            unique.push(option);
        }
    }
    unique
}

/// Whether the selection can transcribe right now.
pub fn is_speech_selection_ready(selection: Option<&SpeechSelection>, sources: &SpeechSources) -> bool {
    let Some(selection) = selection else {
        return false;
    };
    match find_speech_adapter(selection) {
        None => false,
        Some(SpeechAdapter::Hex) => sources
            .hex
            .as_ref()
            .is_some_and(|status| !list_installed_hex_models(status.as_ref()).is_empty()),
        Some(SpeechAdapter::AppleSpeech) => sources
            .apple_speech
            .as_ref()
            .is_some_and(|status| is_apple_speech_ready(status.as_ref())),
        Some(SpeechAdapter::OnDevice) => sources
            .on_device
            .as_ref()
            .is_some_and(|models| models.iter().any(|m| m.id == selection.model && m.installed)),
    }
}

/// The local engine a choice falls back to: this device's Western set's speech model.
pub fn get_default_speech_selection() -> SpeechSelection {
    let set = get_on_device_set(OnDeviceSet::Western);
    SpeechSelection::new(ON_DEVICE_PROVIDER, set.transcription.unwrap_or_default())
}

/// The saved selection, or None when none was chosen.
pub fn read_speech_selection(settings: &SettingValues) -> Option<SpeechSelection> {
    let provider = get_setting_text(settings, SettingKey::TranscriptionProvider).filter(|p| !p.is_empty())?;
    let model = get_setting_text(settings, SettingKey::TranscriptionModel).unwrap_or_default();
    Some(SpeechSelection::new(provider, model))
}

/// The language speech recognition is told the user speaks: the one chosen in Personalization, else `device` (BCP 47).
pub fn read_spoken_language(settings: &SettingValues, device: &str) -> String {
    read_personalization(settings)
        .spoken_language
        .filter(|language| !language.is_empty())
        .unwrap_or_else(|| device.to_string())
}

fn is_hex_enabled(settings: &SettingValues) -> bool {
    HAS_HEX && is_integration_on(settings, IntegrationKind::Hex)
}

/// The chosen speech model, when it can run: chosen, and its integration on (for recordings, live chunks and streams
/// alike). `SetupRequired` says what to do otherwise.
pub fn require_speech_selection(settings: &SettingValues) -> Result<SpeechSelection> {
    let selection = read_speech_selection(settings)
        .ok_or_else(|| Error::setup_required(CHOOSE_TRANSCRIPTION, CHOOSE_SPEECH_MODEL))?;
    let off = match selection.provider.as_str() {
        HEX_PROVIDER if !is_hex_enabled(settings) => Some((INTEGRATIONS_PATH, IntegrationKind::Hex)),
        APPLE_SPEECH_PROVIDER if !is_apple_intelligence_enabled(settings) => {
            Some((APPLE_INTELLIGENCE_PATH, IntegrationKind::AppleIntelligence))
        }
        _ => None,
    };
    if let Some((path, kind)) = off {
        let name = get_provider_title(&selection.provider, &[]);
        return Err(Error::setup_required(
            Recovery::EnableIntegration { kind },
            format!("{name} is off in {path}. Turn it on, or choose another transcription model."),
        ));
    }
    Ok(selection)
}

/// At start: a saved transcription choice that names a model nothing on-device runs (a cloud speech model, removed by
/// docs/adr/0016) is replaced by the default local engine, the old choice logged. Once replaced it is local, so this
/// acts once. The new choice, when it replaced one.
pub async fn replace_cloud_speech_choice(store: &Store) -> Result<Option<SpeechSelection>> {
    let saved = read_settings(store).await?;
    let Some(saved) = read_speech_selection(&saved) else {
        return Ok(None);
    };
    if is_local_speech_provider(&saved.provider) {
        return Ok(None);
    }
    let local = get_default_speech_selection();
    let model = ModelRef::new(&local.provider, &local.model);
    update_settings(store, move |_| list_patches(make_speech_settings(Some(&model)))).await?;
    tracing::warn!(
        old = %saved.key(),
        new = %local.key(),
        "transcription is on-device only now: the saved cloud speech model was replaced"
    );
    Ok(Some(local))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integrations::hex::HexModel;
    use crate::models::registry::read_setting_values;
    use crate::settings::values::{SettingsSetInput, set_setting};
    use serde_json::json;

    fn speech_model(id: &'static str, name: &'static str, streams: bool, bytes_installed: bool) -> ModelStatus {
        ModelStatus {
            id,
            name,
            repository: "org/model",
            page_url: String::new(),
            maker: "nvidia",
            kind: Kind::Speech,
            streams,
            languages: &["en"],
            detects_language: false,
            bytes: 0,
            installed: bytes_installed,
            downloading: false,
            partial: false,
            context_tokens: None,
            tools: None,
            vision: None,
            quant: None,
            drafts: false,
        }
    }

    fn on_device() -> Vec<ModelStatus> {
        let mut parakeet = speech_model("parakeet-unified-en", "Parakeet", true, true);
        parakeet.bytes = 731_357_568;
        let mut cohere = speech_model("cohere-transcribe", "Cohere Transcribe", false, false);
        cohere.bytes = 2_410_655_232;
        vec![parakeet, cohere]
    }

    #[test]
    fn runs_each_engine_on_this_mac_on_its_own_adapter_and_nothing_else() {
        assert_eq!(
            find_speech_adapter(&SpeechSelection::new("hex", "")),
            Some(SpeechAdapter::Hex)
        );
        assert_eq!(
            find_speech_adapter(&SpeechSelection::new("apple-intelligence", "apple-speech")),
            Some(SpeechAdapter::AppleSpeech)
        );
        assert_eq!(
            find_speech_adapter(&SpeechSelection::new("on-device", "whisper-large-v3-turbo")),
            Some(SpeechAdapter::OnDevice)
        );
        assert_eq!(find_speech_adapter(&SpeechSelection::new("openai", "whisper-1")), None);
    }

    #[test]
    fn lists_every_curated_model_and_one_not_downloaded_needs_its_download() {
        let sources = SpeechSources {
            on_device: Some(on_device()),
            ..Default::default()
        };
        let options = list_speech_model_options(&sources);
        assert_eq!(
            options,
            vec![
                SpeechModelOption {
                    provider: "on-device".into(),
                    model: "parakeet-unified-en".into(),
                    label: "Parakeet".into(),
                    ready: true,
                    live: true,
                    step: None,
                    maker: Some("nvidia".into()),
                    provider_title: "On this device".into(),
                    logo: Some("device-mac".into()),
                },
                SpeechModelOption {
                    provider: "on-device".into(),
                    model: "cohere-transcribe".into(),
                    label: "Cohere Transcribe".into(),
                    ready: false,
                    live: false,
                    step: Some(SetupStep::Download {
                        model: "cohere-transcribe".into(),
                        bytes: 2_410_655_232,
                    }),
                    maker: Some("nvidia".into()),
                    provider_title: "On this device".into(),
                    logo: Some("device-mac".into()),
                },
            ]
        );
    }

    #[test]
    fn is_ready_only_once_the_chosen_model_is_downloaded() {
        let sources = SpeechSources {
            on_device: Some(on_device()),
            ..Default::default()
        };
        let parakeet = SpeechSelection::new("on-device", "parakeet-unified-en");
        assert!(is_speech_selection_ready(Some(&parakeet), &sources));
        assert!(!is_speech_selection_ready(
            Some(&SpeechSelection::new("on-device", "cohere-transcribe")),
            &sources
        ));
        assert!(!is_speech_selection_ready(Some(&parakeet), &SpeechSources::default()));
    }

    #[test]
    fn apple_speech_is_offered_live_and_first() {
        let status = AppleSpeechStatus {
            available: true,
            authorization: "authorized".into(),
            installed: true,
            languages: vec!["en-US".into()],
        };
        let sources = SpeechSources {
            on_device: Some(on_device()),
            apple_speech: Some(Some(status)),
            ..Default::default()
        };
        let options = list_speech_model_options(&sources);
        assert_eq!(options[0].provider, "apple-intelligence");
        assert!(options[0].live && options[0].ready);
    }

    #[test]
    fn hex_offers_its_downloaded_models_or_says_what_to_do() {
        let none = SpeechSources {
            hex: Some(None),
            ..Default::default()
        };
        assert_eq!(list_speech_model_options(&none)[0].step, Some(SetupStep::OpenHex));
        let status = HexStatus {
            running: true,
            models: vec![
                HexModel {
                    id: "apple_speech".into(),
                    name: "Apple".into(),
                    installed: true,
                },
                HexModel {
                    id: "parakeet".into(),
                    name: "Parakeet".into(),
                    installed: true,
                },
            ],
        };
        let running = SpeechSources {
            hex: Some(Some(status)),
            ..Default::default()
        };
        let options = list_speech_model_options(&running);
        assert_eq!(options.len(), 1);
        assert_eq!((options[0].model.as_str(), options[0].ready), ("parakeet", true));
    }

    #[test]
    fn apple_speech_steps_follow_its_status() {
        let status = |authorization: &str, installed| AppleSpeechStatus {
            available: true,
            authorization: authorization.into(),
            installed,
            languages: vec![],
        };
        assert_eq!(
            find_apple_speech_step(Some(&status("not_determined", false))),
            Some(AppleSpeechStep::Ask)
        );
        assert_eq!(
            find_apple_speech_step(Some(&status("denied", true))),
            Some(AppleSpeechStep::Denied)
        );
        assert_eq!(
            find_apple_speech_step(Some(&status("authorized", false))),
            Some(AppleSpeechStep::Download)
        );
        assert_eq!(find_apple_speech_step(Some(&status("authorized", true))), None);
        assert_eq!(find_apple_speech_setup(None), Some(SetupStep::Unavailable));
    }

    fn settings(value: serde_json::Value) -> SettingValues {
        value.as_object().unwrap().clone()
    }

    #[test]
    fn refuses_a_hex_model_while_the_hex_integration_is_off() {
        let off = settings(json!({
            "transcriptionProvider": "hex", "transcriptionModel": "parakeet_unified_en",
            "hexIntegration": { "enabled": false },
        }));
        let error = require_speech_selection(&off).unwrap_err();
        assert!(error.to_string().contains("Hex is off in Settings › Integrations."));
        assert!(require_speech_selection(&settings(json!({}))).is_err());
        let local = settings(json!({ "transcriptionProvider": "on-device", "transcriptionModel": "whisper-small" }));
        assert_eq!(
            require_speech_selection(&local).unwrap(),
            SpeechSelection::new("on-device", "whisper-small")
        );
    }

    #[tokio::test]
    async fn a_saved_cloud_choice_is_replaced_by_the_default_local_engine_once() {
        let store = crate::search::testing::open_test_store();
        let save = |key: &str, value: &str| {
            store
                .run_now(|conn| {
                    set_setting(
                        conn,
                        &SettingsSetInput {
                            key: key.into(),
                            value: value.into(),
                        },
                    )
                })
                .unwrap()
        };
        save("transcriptionProvider", "\"openai\"");
        save("transcriptionModel", "\"whisper-1\"");
        let replaced = replace_cloud_speech_choice(&store).await.unwrap();
        assert_eq!(replaced, Some(SpeechSelection::new("on-device", "whisper-small")));
        let settings = store.run_now(|conn| read_setting_values(conn)).unwrap();
        assert_eq!(
            read_speech_selection(&settings),
            Some(SpeechSelection::new("on-device", "whisper-small"))
        );
        assert_eq!(replace_cloud_speech_choice(&store).await.unwrap(), None);
    }

    #[test]
    fn the_spoken_language_is_the_chosen_one_else_the_devices() {
        assert_eq!(read_spoken_language(&settings(json!({})), "en-IN"), "en-IN");
        let chosen = settings(json!({ "personalization": { "spokenLanguage": "hi" } }));
        assert_eq!(read_spoken_language(&chosen, "en-IN"), "hi");
    }

    #[test]
    fn a_stored_model_is_credited_by_its_picker_name_or_kept_by_its_ids() {
        let options = list_speech_model_options(&SpeechSources {
            on_device: Some(on_device()),
            ..Default::default()
        });
        let offered = credit_speech_model("on-device::parakeet-unified-en", &options).expect("a credit");
        assert_eq!(
            (offered.label.as_str(), offered.provider_title.as_str()),
            ("Parakeet", "On this device")
        );
        assert_eq!(
            (offered.logo.as_deref(), offered.maker.as_deref()),
            (Some("device-mac"), Some("nvidia"))
        );
        let gone = credit_speech_model("on-device::whisper-large-v3", &options).expect("a credit");
        assert_eq!((gone.label.as_str(), gone.logo), ("whisper-large-v3", None));
        assert_eq!(credit_speech_model("parakeet", &options), None);
    }
}
