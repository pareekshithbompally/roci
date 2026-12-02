//! The default models a connected provider offers, and what accepting them saves: one answer for the list shown and the
//! settings written.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::keys::{ModelRef, make_model_key};
use super::profile::read_profile;
use super::records::fits_job;
use super::report::ListedModel;
use super::routes::is_speech_only;
use super::sources::{
    APPLE_INTELLIGENCE_MODEL, APPLE_INTELLIGENCE_PROVIDER, APPLE_INTELLIGENCE_SETTING, is_local_provider,
};
use super::spine::ModelJob;
use super::{ModelOverrides, SavedModel, SettingValues};
use crate::models::facts::Catalog;

/// Apple's own speech recognition, offered by the Apple Intelligence integration.
const APPLE_SPEECH_PROVIDER: &str = "apple-intelligence";
const APPLE_SPEECH_MODEL: &str = "apple-speech";
/// The system voices' read-aloud engine (`macos` predates iPhone support and stays, so saved choices keep working).
const SYSTEM_VOICES_ENGINE: &str = "macos";

/// One model id per job a provider offers together; a job left out has none of the provider's.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ProviderDefaultModels {
    pub chat: Option<String>,
    pub transcription: Option<String>,
    pub read_aloud: Option<String>,
    pub images: Option<String>,
}

impl ProviderDefaultModels {
    fn of(chat: &str, transcription: Option<&str>, read_aloud: Option<&str>, images: Option<&str>) -> Self {
        ProviderDefaultModels {
            chat: Some(chat.into()),
            transcription: transcription.map(str::to_string),
            read_aloud: read_aloud.map(str::to_string),
            images: images.map(str::to_string),
        }
    }

    /// The ids it names, in job order (chat, speech, read aloud, images).
    fn list_ids(&self) -> Vec<&str> {
        [&self.chat, &self.transcription, &self.read_aloud, &self.images]
            .into_iter()
            .flatten()
            .map(String::as_str)
            .collect()
    }
}

/// This device's sets: Western (English and European languages) and Indic (Indian languages). Indic reads aloud in the
/// system voices until Indic-Speak is on this device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnDeviceSet {
    Western,
    Indic,
}

pub fn get_on_device_set(set: OnDeviceSet) -> ProviderDefaultModels {
    match set {
        OnDeviceSet::Western => ProviderDefaultModels::of("gemma-4-e2b", Some("whisper-small"), None, None),
        OnDeviceSet::Indic => ProviderDefaultModels::of("gemma-4-e4b", Some("indic-transcribe-flex"), None, None),
    }
}

/// Each provider's low-cost model per job, offered together once it connects (onboarding's Go with Defaults). A job left
/// out has no model of the provider's: Apple Speech, the system voices and no images stand in. Model facts stay in
/// models.dev.
pub fn get_provider_defaults(provider: &str) -> Option<ProviderDefaultModels> {
    let of = ProviderDefaultModels::of;
    Some(match provider {
        "openai" => of(
            "gpt-6-luna",
            Some("gpt-4o-mini-transcribe"),
            Some("gpt-4o-mini-tts"),
            None,
        ),
        "anthropic" => of("claude-haiku-5-5", None, None, None),
        "gemini" => of(
            "gemini-3.1-flash-lite",
            Some("gemini-3.1-flash-lite"),
            Some("gemini-2.5-flash-preview-tts"),
            Some("gemini-3.1-flash-lite-image"),
        ),
        "openrouter" => of("openai/gpt-6-luna", None, None, None),
        "mistral" => of("mistral-small-latest", None, None, None),
        "groq" => of("openai/gpt-oss-20b", Some("whisper-large-v3-turbo"), None, None),
        APPLE_INTELLIGENCE_PROVIDER => of(APPLE_INTELLIGENCE_MODEL, None, None, None),
        "on-device" => get_on_device_set(OnDeviceSet::Western),
        _ => return None,
    })
}

/// One model per job. None: no chat or speech model; the system voices; no images. Summaries run on the chat model.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SetupDefaults {
    pub chat: Option<ModelRef>,
    pub transcription: Option<ModelRef>,
    pub read_aloud: Option<ModelRef>,
    pub images: Option<ModelRef>,
}

impl SetupDefaults {
    fn list_refs(&self) -> impl Iterator<Item = &ModelRef> {
        [&self.chat, &self.transcription, &self.read_aloud, &self.images]
            .into_iter()
            .flatten()
    }
}

fn apple_speech() -> ModelRef {
    ModelRef::new(APPLE_SPEECH_PROVIDER, APPLE_SPEECH_MODEL)
}

pub fn is_apple_speech(model: Option<&ModelRef>) -> bool {
    model.is_some_and(|m| m.provider == APPLE_SPEECH_PROVIDER && m.model == APPLE_SPEECH_MODEL)
}

/// A server's own models, by what each can do: its first chat model and its first speech-to-text model.
fn find_server_models(catalog: &Catalog, provider: &str, listed: &[ListedModel]) -> ProviderDefaultModels {
    let profiles: Vec<(&str, _)> = listed
        .iter()
        .map(|m| {
            let model = SavedModel {
                reported: Some(m.report.clone()),
                ..SavedModel::new(&m.id)
            };
            (m.id.as_str(), read_profile(catalog, provider, &model))
        })
        .collect();
    ProviderDefaultModels {
        chat: profiles
            .iter()
            .find(|(_, p)| fits_job(&p.input, &p.output, ModelJob::Chat))
            .map(|(id, _)| id.to_string()),
        transcription: profiles
            .iter()
            .find(|(_, p)| is_speech_only(&p.input, &p.output))
            .map(|(id, _)| id.to_string()),
        read_aloud: None,
        images: None,
    }
}

/// The defaults `provider` offers now (or its `set`, where it has several): only models it lists; Apple Speech stands in
/// where the device has it.
pub fn find_defaults(
    catalog: &Catalog,
    provider: &str,
    listed: &[ListedModel],
    has_apple_speech: bool,
    set: Option<&ProviderDefaultModels>,
) -> SetupDefaults {
    let models = match set {
        Some(set) => set.clone(),
        None if is_local_provider(provider) => find_server_models(catalog, provider, listed),
        None => get_provider_defaults(provider).unwrap_or_default(),
    };
    let pick = |id: &Option<String>| {
        id.as_deref()
            .filter(|id| listed.iter().any(|m| m.id == *id))
            .map(|id| ModelRef::new(provider, id))
    };
    SetupDefaults {
        chat: pick(&models.chat),
        transcription: pick(&models.transcription).or_else(|| has_apple_speech.then(apple_speech)),
        read_aloud: pick(&models.read_aloud),
        images: pick(&models.images),
    }
}

/// A provider's set as Settings shows it: a provider with its own set on that set; a server on its saved models.
pub fn find_offered_defaults(
    catalog: &Catalog,
    provider: &str,
    saved: &[ListedModel],
    has_apple_speech: bool,
    set: Option<&ProviderDefaultModels>,
) -> SetupDefaults {
    let own = set.cloned().or_else(|| get_provider_defaults(provider));
    let listed: Vec<ListedModel> = match own {
        Some(own) if !is_local_provider(provider) => own.list_ids().into_iter().map(ListedModel::new).collect(),
        _ => saved.to_vec(),
    };
    find_defaults(catalog, provider, &listed, has_apple_speech, set)
}

/// A setting's value, `null` for unset (a key with JavaScript's `undefined`).
fn optional_text(text: Option<&str>) -> Value {
    text.map_or(Value::Null, |t| json!(t))
}

/// Speech recognition on `model`; Apple Speech comes with the integration that offers it.
pub fn make_speech_settings(model: Option<&ModelRef>) -> SettingValues {
    let mut settings = SettingValues::new();
    settings.insert(
        "transcriptionProvider".into(),
        optional_text(model.map(|m| m.provider.as_str())),
    );
    settings.insert(
        "transcriptionModel".into(),
        json!(model.map_or("", |m| m.model.as_str())),
    );
    if is_apple_speech(model) {
        settings.insert(APPLE_INTELLIGENCE_SETTING.into(), json!({ "enabled": true }));
    }
    settings
}

/// What accepting the defaults saves (`null`: cleared). Apple Speech is left to `make_speech_settings`, once it can run.
pub fn make_default_settings(defaults: &SetupDefaults) -> SettingValues {
    let chat = defaults.chat.as_ref().map(make_model_key).unwrap_or_default();
    let mut settings = SettingValues::new();
    settings.insert("chatModel".into(), json!(chat));
    settings.insert("analyzeModel".into(), json!(chat));
    settings.insert(
        "readAloudEngine".into(),
        json!(
            defaults
                .read_aloud
                .as_ref()
                .map_or_else(|| SYSTEM_VOICES_ENGINE.to_string(), make_model_key)
        ),
    );
    settings.insert("readAloudVoice".into(), Value::Null);
    settings.insert(
        "imageProvider".into(),
        optional_text(defaults.images.as_ref().map(|m| m.provider.as_str())),
    );
    settings.insert(
        "imageModel".into(),
        optional_text(defaults.images.as_ref().map(|m| m.model.as_str())),
    );
    if !is_apple_speech(defaults.transcription.as_ref()) {
        settings.extend(make_speech_settings(defaults.transcription.as_ref()));
    }
    if defaults
        .chat
        .as_ref()
        .is_some_and(|c| c.provider == APPLE_INTELLIGENCE_PROVIDER)
    {
        settings.insert(APPLE_INTELLIGENCE_SETTING.into(), json!({ "enabled": true }));
    }
    settings
}

/// Whether `defaults` is what the settings hold now: every field accepting it saves, speech included.
pub fn is_defaults_in_use(settings: &SettingValues, defaults: &SetupDefaults) -> bool {
    if defaults.chat.is_none() {
        return false;
    }
    let mut expected = make_default_settings(defaults);
    let speech = make_speech_settings(defaults.transcription.as_ref());
    for key in ["transcriptionProvider", "transcriptionModel"] {
        if let Some(value) = speech.get(key) {
            expected.insert(key.into(), value.clone());
        }
    }
    let set = |value: Option<&Value>| value.filter(|v| !v.is_null()).cloned();
    expected
        .iter()
        .filter(|(key, _)| *key != APPLE_INTELLIGENCE_SETTING && *key != "readAloudVoice")
        .all(|(key, value)| set(settings.get(key)) == set(Some(value)))
}

/// The provider's saved models with the defaults added. A chat model that also transcribes gets its Audio input ticked,
/// which is what lists it under Speech recognition.
pub fn add_default_models(
    catalog: &Catalog,
    saved: &[SavedModel],
    defaults: &SetupDefaults,
    provider: &str,
    listed: &[ListedModel],
) -> Vec<SavedModel> {
    let mut ids: Vec<&str> = Vec::new();
    for model in defaults.list_refs().filter(|m| m.provider == provider) {
        if !ids.contains(&model.model.as_str()) {
            ids.push(&model.model);
        }
    }
    let added = ids
        .into_iter()
        .filter(|id| !saved.iter().any(|m| m.id == *id))
        .map(|id| {
            let report = listed
                .iter()
                .find(|m| m.id == id)
                .map(|m| &m.report)
                .filter(|r| !r.is_empty());
            SavedModel {
                name: Some(id.to_string()),
                reported: report.cloned(),
                ..SavedModel::new(id)
            }
        });
    let speech = defaults
        .transcription
        .as_ref()
        .filter(|m| m.provider == provider)
        .map(|m| m.model.as_str());
    saved
        .iter()
        .cloned()
        .chain(added)
        .map(|model| {
            if Some(model.id.as_str()) != speech {
                return model;
            }
            let profile = read_profile(catalog, provider, &model);
            if is_speech_only(&profile.input, &profile.output) {
                return model;
            }
            SavedModel {
                overrides: Some(ModelOverrides {
                    audio: Some(true),
                    ..model.overrides.unwrap_or_default()
                }),
                ..model
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(ids: &[&str]) -> Vec<ListedModel> {
        ids.iter().map(|id| ListedModel::new(*id)).collect()
    }

    fn defaults_for(provider: &str, ids: &[&str], has_apple_speech: bool) -> SetupDefaults {
        find_defaults(&Catalog::empty(), provider, &list(ids), has_apple_speech, None)
    }

    fn offered(provider: &str, ids: &[&str], set: Option<&ProviderDefaultModels>) -> SetupDefaults {
        find_offered_defaults(&Catalog::empty(), provider, &list(ids), false, set)
    }

    /// The settings after accepting `defaults`, speech included.
    fn settings_of(defaults: &SetupDefaults) -> SettingValues {
        let mut settings = make_default_settings(defaults);
        settings.extend(make_speech_settings(defaults.transcription.as_ref()));
        settings
    }

    #[test]
    fn offers_only_models_the_key_lists() {
        assert_eq!(
            defaults_for("openai", &["gpt-6-luna", "gpt-4o-mini-tts"], false),
            SetupDefaults {
                chat: Some(ModelRef::new("openai", "gpt-6-luna")),
                transcription: None,
                read_aloud: Some(ModelRef::new("openai", "gpt-4o-mini-tts")),
                images: None,
            }
        );
        assert_eq!(defaults_for("openai", &["something-else"], false).chat, None);
    }

    #[test]
    fn apple_speech_stands_in_where_a_provider_has_no_speech_model() {
        assert!(is_apple_speech(
            defaults_for("anthropic", &["claude-haiku-5-5"], true)
                .transcription
                .as_ref()
        ));
        assert_eq!(
            defaults_for("groq", &["whisper-large-v3-turbo"], true)
                .transcription
                .unwrap()
                .provider,
            "groq"
        );
    }

    #[test]
    fn a_server_offers_its_first_chat_and_first_speech_model_by_what_they_do() {
        let defaults = defaults_for("local:ollama", &["nomic-embed-text", "whisper-1", "gemma4"], false);
        assert_eq!(defaults.chat.unwrap().model, "gemma4");
        assert_eq!(defaults.transcription.unwrap().model, "whisper-1");
        assert_eq!(defaults_for("local:ollama", &[], false).chat, None);
    }

    #[test]
    fn covers_this_device() {
        assert!(get_provider_defaults("on-device").is_some());
    }

    #[test]
    fn accepting_sets_chat_and_summaries_on_the_provider_the_system_voices_and_no_images() {
        let settings = make_default_settings(&defaults_for(
            "groq",
            &["openai/gpt-oss-20b", "whisper-large-v3-turbo"],
            true,
        ));
        assert_eq!(settings["chatModel"], json!("groq::openai/gpt-oss-20b"));
        assert_eq!(settings["analyzeModel"], json!("groq::openai/gpt-oss-20b"));
        assert_eq!(settings["transcriptionProvider"], json!("groq"));
        assert_eq!(settings["transcriptionModel"], json!("whisper-large-v3-turbo"));
        assert_eq!(settings["readAloudEngine"], json!("macos"));
        assert_eq!(settings["imageModel"], Value::Null);
    }

    #[test]
    fn leaves_the_speech_model_alone_until_apple_speech_can_run() {
        let settings = make_default_settings(&defaults_for("anthropic", &["claude-haiku-5-5"], true));
        assert!(!settings.contains_key("transcriptionModel"));
    }

    #[test]
    fn adds_each_model_once_keeps_the_saved_ones_and_ticks_audio_on_a_chat_model_that_transcribes() {
        let listed = list(&["gemini-3.1-flash-lite"]);
        let empty = Catalog::empty();
        let defaults = find_defaults(&empty, "gemini", &listed, false, None);
        let models = add_default_models(&empty, &[SavedModel::new("mine")], &defaults, "gemini", &listed);
        assert_eq!(
            models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            vec!["mine", "gemini-3.1-flash-lite"]
        );
        assert_eq!(
            models[1].overrides,
            Some(ModelOverrides {
                audio: Some(true),
                ..Default::default()
            })
        );
    }

    #[test]
    fn a_dedicated_speech_model_needs_no_tick() {
        let listed = list(&["openai/gpt-oss-20b", "whisper-large-v3-turbo"]);
        let empty = Catalog::empty();
        let defaults = find_defaults(&empty, "groq", &listed, false, None);
        let models = add_default_models(&empty, &[], &defaults, "groq", &listed);
        assert!(models.iter().all(|m| m.overrides.is_none()));
    }

    #[test]
    fn judges_a_provider_with_a_set_on_that_set_and_a_server_on_its_saved_models() {
        assert_eq!(
            offered("gemini", &[], None).images.unwrap().model,
            "gemini-3.1-flash-lite-image"
        );
        assert_eq!(offered("local:ollama", &["gemma4"], None).chat.unwrap().model, "gemma4");
    }

    #[test]
    fn is_in_use_once_applied_and_not_after_one_job_changes() {
        let gemini = offered("gemini", &[], None);
        assert!(is_defaults_in_use(&settings_of(&gemini), &gemini));
        let mut changed = settings_of(&gemini);
        changed.insert("analyzeModel".into(), json!("openai::gpt-6-luna"));
        assert!(!is_defaults_in_use(&changed, &gemini));
        assert!(!is_defaults_in_use(
            &settings_of(&gemini),
            &offered("openai", &[], None)
        ));
    }

    #[test]
    fn a_set_with_no_chat_model_is_never_in_use() {
        let none = offered("local:ollama", &[], None);
        assert!(!is_defaults_in_use(&settings_of(&none), &none));
    }

    #[test]
    fn this_device_offers_a_western_and_an_indic_set_each_judged_on_its_own() {
        let indic_set = get_on_device_set(OnDeviceSet::Indic);
        let western_set = get_on_device_set(OnDeviceSet::Western);
        let indic = offered("on-device", &[], Some(&indic_set));
        assert_eq!(indic.chat.as_ref().unwrap().model, "gemma-4-e4b");
        assert_eq!(indic.transcription.as_ref().unwrap().model, "indic-transcribe-flex");
        assert!(!is_defaults_in_use(
            &settings_of(&indic),
            &offered("on-device", &[], Some(&western_set))
        ));
        assert!(is_defaults_in_use(&settings_of(&indic), &indic));
    }
}
