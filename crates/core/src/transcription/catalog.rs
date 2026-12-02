//! The speech model catalog: what can be picked, whether it can run now, and which engine runs it. Every engine runs on
//! this Mac (docs/adr/0016): transcribe.cpp models (`on-device`), Hex, and Apple speech.

use serde::Serialize;

use super::apple::AppleSpeechStatus;
use super::hex::list_installed_hex_models;
use super::types::SpeechSelection;
use crate::events::Event;
use crate::integrations::hex::HexStatus;
use crate::models::catalog::Kind;
use crate::models::registry::defaults::{OnDeviceSet, get_on_device_set};
use crate::models::registry::sources::{
    APPLE_INTELLIGENCE_PROVIDER, ON_DEVICE_PROVIDER, get_provider_title, is_apple_intelligence_enabled,
};
use crate::models::registry::{SettingValues, get_setting_text, read_setting_values};
use crate::models::status::ModelStatus;
use crate::settings::values::{SettingsSetInput, set_setting};
use crate::store::Store;
use crate::{Error, Result};

/// The running Hex app (no key; its models come from Hex).
pub const HEX_PROVIDER: &str = "hex";
/// Apple speech (Integrations › Apple Intelligence): on this Mac, no key, one model.
pub const APPLE_SPEECH_PROVIDER: &str = APPLE_INTELLIGENCE_PROVIDER;
pub const APPLE_SPEECH_MODEL: &str = "apple-speech";
const APPLE_SPEECH_LABEL: &str = "Apple Speech";
/// Hex models not offered: Apple speech runs natively (Apple Intelligence), never through Hex.
const HIDDEN_HEX_MODELS: &[&str] = &["apple_speech"];
/// The setting that turns the Hex integration on (`{ enabled }`).
const HEX_SETTING: &str = "hexIntegration";
/// Hex exists on the Mac only.
const HAS_HEX: bool = cfg!(target_os = "macos");
/// Where the user turns each integration on, for messages that send them there.
const INTEGRATIONS_PATH: &str = "Settings › Integrations";
const APPLE_INTELLIGENCE_PATH: &str = "Settings › Providers › On this device";
/// No speech model chosen.
pub(crate) const CHOOSE_SPEECH_MODEL: &str = "Choose a transcription model in Settings › Default Models.";

/// The engine a speech model runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeechAdapter {
    Hex,
    AppleSpeech,
    OnDevice,
}

impl SpeechAdapter {
    /// Longest part in seconds (32 kB/s): Hex takes up to 64 MiB; the engines on this Mac take the same.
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

/// Whether `provider` is a speech engine on this Mac.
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
    /// Short next step when not ready ("Open Hex", a download's size).
    pub hint: Option<String>,
}

impl SpeechModelOption {
    fn key(&self) -> (&str, &str) {
        (&self.provider, &self.model)
    }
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

/// Apple speech's next setup step; None when it's ready or this Mac doesn't have it.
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
pub fn describe_apple_speech_step(status: Option<&AppleSpeechStatus>) -> Option<String> {
    if !status.is_some_and(|s| s.available) {
        return Some("Not available on this Mac".into());
    }
    find_apple_speech_step(status).map(|step| {
        match step {
            AppleSpeechStep::Ask | AppleSpeechStep::Denied => "Allow Speech Recognition",
            AppleSpeechStep::Download => "Download the speech model for your spoken language",
        }
        .to_string()
    })
}

/// A size as the picker shows it: "731.4 MB", "2.4 GB" (decimal units, at most one decimal).
fn format_file_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["kB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} bytes");
    }
    let exponent = ((bytes as f64).log10() / 3.0).floor().min(UNITS.len() as f64) as i32;
    let value = ((bytes as f64 / 1000_f64.powi(exponent)) * 10.0).round() / 10.0;
    let unit = UNITS[(exponent - 1) as usize];
    if value.fract() == 0.0 {
        format!("{value:.0} {unit}")
    } else {
        format!("{value:.1} {unit}")
    }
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
            hint: (!m.installed).then(|| format_file_size(m.bytes)),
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
                hint: None,
            })
            .collect();
    }
    let hint = if status.is_some_and(|s| s.running) {
        "Download a model in Hex"
    } else {
        "Open Hex"
    };
    vec![SpeechModelOption {
        provider: HEX_PROVIDER.into(),
        model: String::new(),
        label: "Hex".into(),
        ready: false,
        live: false,
        hint: Some(hint.into()),
    }]
}

fn make_apple_speech_option(status: Option<&AppleSpeechStatus>) -> SpeechModelOption {
    SpeechModelOption {
        provider: APPLE_SPEECH_PROVIDER.into(),
        model: APPLE_SPEECH_MODEL.into(),
        label: APPLE_SPEECH_LABEL.into(),
        ready: is_apple_speech_ready(status),
        live: true,
        hint: describe_apple_speech_step(status),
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
    let provider = get_setting_text(settings, "transcriptionProvider").filter(|p| !p.is_empty())?;
    let model = get_setting_text(settings, "transcriptionModel").unwrap_or_default();
    Some(SpeechSelection::new(provider, model))
}

/// The language speech recognition is told the user speaks: the one chosen in Personalization, else `device` (BCP 47).
pub fn read_spoken_language(settings: &SettingValues, device: &str) -> String {
    settings
        .get("personalization")
        .and_then(|p| p["spokenLanguage"].as_str())
        .unwrap_or(device)
        .to_string()
}

fn is_hex_enabled(settings: &SettingValues) -> bool {
    HAS_HEX
        && settings
            .get(HEX_SETTING)
            .is_some_and(|v| v["enabled"].as_bool().unwrap_or(false))
}

/// The chosen speech model, when it can run: chosen, and its integration on (for recordings, live chunks and streams
/// alike). `SetupRequired` says what to do otherwise.
pub fn require_speech_selection(settings: &SettingValues) -> Result<SpeechSelection> {
    let selection = read_speech_selection(settings).ok_or_else(|| Error::SetupRequired(CHOOSE_SPEECH_MODEL.into()))?;
    let off_path = match selection.provider.as_str() {
        HEX_PROVIDER if !is_hex_enabled(settings) => Some(INTEGRATIONS_PATH),
        APPLE_SPEECH_PROVIDER if !is_apple_intelligence_enabled(settings) => Some(APPLE_INTELLIGENCE_PATH),
        _ => None,
    };
    if let Some(path) = off_path {
        let name = get_provider_title(&selection.provider, &[]);
        return Err(Error::SetupRequired(format!(
            "{name} is off in {path}. Turn it on, or choose another transcription model."
        )));
    }
    Ok(selection)
}

/// At start: a saved transcription choice that names a model nothing on this Mac runs (a cloud speech model, removed by
/// docs/adr/0016) is replaced by the default local engine, the old choice logged. Once replaced it is local, so this
/// acts once. The new choice, when it replaced one.
pub async fn replace_cloud_speech_choice(store: &Store) -> Result<Option<SpeechSelection>> {
    let replaced = store
        .run_blocking(|conn| {
            let settings = read_setting_values(conn)?;
            let Some(saved) = read_speech_selection(&settings) else {
                return Ok(None);
            };
            if is_local_speech_provider(&saved.provider) {
                return Ok(None);
            }
            let local = get_default_speech_selection();
            for (key, value) in [
                ("transcriptionProvider", &local.provider),
                ("transcriptionModel", &local.model),
            ] {
                set_setting(
                    conn,
                    &SettingsSetInput {
                        key: key.into(),
                        value: serde_json::to_string(value)?,
                    },
                )?;
            }
            tracing::warn!(
                old = %saved.key(),
                new = %local.key(),
                "transcription runs on this Mac only now: the saved cloud speech model was replaced"
            );
            Ok(Some(local))
        })
        .await?;
    if replaced.is_some() {
        for key in ["transcriptionProvider", "transcriptionModel"] {
            store.events().send_event(Event::SettingChanged { key: key.into() });
        }
    }
    Ok(replaced)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integrations::hex::HexModel;
    use serde_json::json;

    fn speech_model(id: &'static str, name: &'static str, streams: bool, bytes_installed: bool) -> ModelStatus {
        ModelStatus {
            id,
            name,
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
    fn lists_every_curated_model_and_one_not_downloaded_shows_its_size() {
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
                    hint: None,
                },
                SpeechModelOption {
                    provider: "on-device".into(),
                    model: "cohere-transcribe".into(),
                    label: "Cohere Transcribe".into(),
                    ready: false,
                    live: false,
                    hint: Some("2.4 GB".into()),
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
        assert_eq!(list_speech_model_options(&none)[0].hint.as_deref(), Some("Open Hex"));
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
        assert_eq!(
            describe_apple_speech_step(None).as_deref(),
            Some("Not available on this Mac")
        );
    }

    #[test]
    fn sizes_read_as_the_picker_shows_them() {
        assert_eq!(format_file_size(999), "999 bytes");
        assert_eq!(format_file_size(731_357_568), "731.4 MB");
        assert_eq!(format_file_size(2_000_000_000), "2 GB");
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
}
