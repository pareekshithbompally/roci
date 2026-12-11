//! The default models a connected provider offers, and what accepting them saves: one answer for the list shown and the
//! settings written.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::keys::{ModelRef, make_model_key, parse_model_key};
use super::profile::read_profile;
use super::records::fits_job;
use super::report::ListedModel;
use super::sources::{APPLE_INTELLIGENCE_MODEL, APPLE_INTELLIGENCE_PROVIDER, is_local_provider};
use super::spine::ModelJob;
use super::{SavedModel, SettingValues};
use crate::models::facts::Catalog;
use crate::settings::SettingKey;
use crate::settings::default_models::{ModelChoiceJob, ReadAloudEngine, read_default_models};
use crate::speech::SYSTEM_VOICES;

/// Apple's own speech recognition, offered by the Apple Intelligence integration.
const APPLE_SPEECH_PROVIDER: &str = "apple-intelligence";
const APPLE_SPEECH_MODEL: &str = "apple-speech";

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

/// Each provider's low-cost model per job, offered together once it connects. A job left out has no model of the
/// provider's: Apple Speech, the system voices and no images stand in. Each id is checked against the provider's live
/// list before it's used (`find_defaults`); one it no longer lists is reported gone, for the user to replace.
pub fn get_provider_defaults(provider: &str) -> Option<ProviderDefaultModels> {
    let of = ProviderDefaultModels::of;
    Some(match provider {
        "openai" => of(
            "gpt-6-luna",
            Some("gpt-transcribe"),
            Some("gpt-4o-mini-tts"),
            Some("gpt-image-2.6-flare"),
        ),
        "anthropic" => of("claude-haiku-5-5", None, None, None),
        "gemini" => of(
            "gemini-4-hydrogen",
            Some("gemini-3.5-transcribe"),
            Some("gemini-3.8-flash-lite-tts"),
            Some("gemini-3.1-flash-lite-image"),
        ),
        "openrouter" => of("openai/gpt-6-luna", None, None, None),
        "mistral" => of(
            "mistral-small-latest",
            Some("voxtral-mini-transcribe-3"),
            Some("voxtral-mini-tts-3"),
            None,
        ),
        "groq" => of(
            "openai/gpt-oss-20b",
            Some("whisper-large-v3-turbo"),
            Some("canopylabs/orpheus-v1-english"),
            None,
        ),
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
    /// The provider's defaults it no longer lists, by job: the user picks another.
    pub gone: Vec<GoneDefault>,
}

/// A default model the provider's live list no longer has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoneDefault {
    pub job: ModelChoiceJob,
    pub model: String,
}

impl SetupDefaults {
    /// The model `job` runs on in this set.
    pub fn get(&self, job: ModelChoiceJob) -> Option<&ModelRef> {
        match job {
            ModelChoiceJob::Chat | ModelChoiceJob::Summary => self.chat.as_ref(),
            ModelChoiceJob::Transcription => self.transcription.as_ref(),
            ModelChoiceJob::ReadAloud => self.read_aloud.as_ref(),
            ModelChoiceJob::Image => self.images.as_ref(),
        }
    }

    /// The user's pick for `job` in place of the offered one (or a gone one).
    pub fn choose(&mut self, job: ModelChoiceJob, model: ModelRef) {
        let slot = match job {
            ModelChoiceJob::Chat | ModelChoiceJob::Summary => &mut self.chat,
            ModelChoiceJob::Transcription => &mut self.transcription,
            ModelChoiceJob::ReadAloud => &mut self.read_aloud,
            ModelChoiceJob::Image => &mut self.images,
        };
        *slot = Some(model);
        self.gone.retain(|gone| gone.job != job);
    }

    /// The set as the user applied it: a job the settings hold on another of `provider`'s models counts as the set's.
    pub fn adopt_saved(&mut self, provider: &str, settings: &SettingValues) {
        let saved = read_default_models(settings);
        let read_aloud = match &saved.read_aloud.engine {
            ReadAloudEngine::Model { id } => parse_model_key(id),
            ReadAloudEngine::SystemVoices => None,
        };
        let held = [
            (ModelChoiceJob::Chat, parse_model_key(&saved.chat_model)),
            (ModelChoiceJob::Transcription, saved.transcription),
            (ModelChoiceJob::ReadAloud, read_aloud),
            (ModelChoiceJob::Image, saved.image),
        ];
        for (job, model) in held {
            if let Some(model) = model.filter(|m| m.provider == provider) {
                self.choose(job, model);
            }
        }
    }

    /// The models it names, in job order.
    pub fn list_models(&self) -> impl Iterator<Item = &ModelRef> {
        self.list_refs()
    }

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

/// The models of `provider`'s list that can do `job`, by their declared modalities, in the list's order.
pub fn list_job_models<'a>(
    catalog: &Catalog,
    provider: &str,
    listed: &'a [ListedModel],
    job: ModelChoiceJob,
) -> Vec<&'a str> {
    let job = match job {
        ModelChoiceJob::Chat | ModelChoiceJob::Summary => ModelJob::Chat,
        ModelChoiceJob::Transcription => ModelJob::Transcribe,
        ModelChoiceJob::ReadAloud => ModelJob::Speak,
        ModelChoiceJob::Image => ModelJob::Image,
    };
    listed
        .iter()
        .filter(|m| {
            let model = SavedModel {
                reported: Some(m.report.clone()),
                ..SavedModel::new(&m.id)
            };
            let profile = read_profile(catalog, provider, &model);
            fits_job(&profile.input, &profile.output, job)
        })
        .map(|m| m.id.as_str())
        .collect()
}

/// A server's own models, by what each can do: its first chat model (a server's speech models aren't offered: they ran
/// through the deleted OpenAI-compatible speech adapter, docs/adr/0016).
fn find_server_models(catalog: &Catalog, provider: &str, listed: &[ListedModel]) -> ProviderDefaultModels {
    ProviderDefaultModels {
        chat: list_job_models(catalog, provider, listed, ModelChoiceJob::Chat)
            .first()
            .map(|id| id.to_string()),
        ..ProviderDefaultModels::default()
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
    let is_listed = |id: &str| listed.iter().any(|m| m.id == id);
    let pick = |id: &Option<String>| {
        id.as_deref()
            .filter(|id| is_listed(id))
            .map(|id| ModelRef::new(provider, id))
    };
    let jobs = [
        (ModelChoiceJob::Chat, &models.chat),
        (ModelChoiceJob::Transcription, &models.transcription),
        (ModelChoiceJob::ReadAloud, &models.read_aloud),
        (ModelChoiceJob::Image, &models.images),
    ];
    let gone = jobs
        .into_iter()
        .filter_map(|(job, id)| id.as_deref().filter(|id| !is_listed(id)).map(|id| (job, id)))
        .map(|(job, id)| GoneDefault {
            job,
            model: id.to_string(),
        })
        .collect();
    SetupDefaults {
        chat: pick(&models.chat),
        transcription: pick(&models.transcription).or_else(|| has_apple_speech.then(apple_speech)),
        read_aloud: pick(&models.read_aloud),
        images: pick(&models.images),
        gone,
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
        SettingKey::TranscriptionProvider.to_string(),
        optional_text(model.map(|m| m.provider.as_str())),
    );
    settings.insert(
        SettingKey::TranscriptionModel.to_string(),
        json!(model.map_or("", |m| m.model.as_str())),
    );
    if is_apple_speech(model) {
        settings.insert(
            SettingKey::AppleIntelligenceIntegration.to_string(),
            json!({ "enabled": true }),
        );
    }
    settings
}

/// What accepting the defaults saves (`null`: cleared). Apple Speech is left to `make_speech_settings`, once it can run.
pub fn make_default_settings(defaults: &SetupDefaults) -> SettingValues {
    let chat = defaults.chat.as_ref().map(make_model_key).unwrap_or_default();
    let mut settings = SettingValues::new();
    settings.insert(SettingKey::ChatModel.to_string(), json!(chat));
    settings.insert(SettingKey::AnalyzeModel.to_string(), json!(chat));
    settings.insert(
        SettingKey::ReadAloudEngine.to_string(),
        json!(
            defaults
                .read_aloud
                .as_ref()
                .map_or_else(|| SYSTEM_VOICES.to_string(), make_model_key)
        ),
    );
    settings.insert(SettingKey::ReadAloudVoice.to_string(), Value::Null);
    settings.insert(
        SettingKey::ImageProvider.to_string(),
        optional_text(defaults.images.as_ref().map(|m| m.provider.as_str())),
    );
    settings.insert(
        SettingKey::ImageModel.to_string(),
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
        settings.insert(
            SettingKey::AppleIntelligenceIntegration.to_string(),
            json!({ "enabled": true }),
        );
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
    for key in [SettingKey::TranscriptionProvider, SettingKey::TranscriptionModel] {
        if let Some(value) = speech.get(key.as_str()) {
            expected.insert(key.to_string(), value.clone());
        }
    }
    let set = |value: Option<&Value>| value.filter(|v| !v.is_null()).cloned();
    let ignored = [SettingKey::AppleIntelligenceIntegration, SettingKey::ReadAloudVoice].map(SettingKey::as_str);
    expected
        .iter()
        .filter(|(key, _)| !ignored.contains(&key.as_str()))
        .all(|(key, value)| set(settings.get(key)) == set(Some(value)))
}

/// The provider's saved models with the defaults added.
pub fn add_default_models(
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
    saved.iter().cloned().chain(added).collect()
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

    // T1: Use Defaults offers a model the key doesn't list, a cloud speech model (docs/adr/0016), or a server's
    // embedding or speech model as its chat model.
    #[test]
    fn offers_only_listed_models_with_apple_speech_for_speech() {
        // (provider, listed, Apple Speech can run) → (chat, transcription is Apple Speech)
        type Case<'a> = (&'a str, &'a [&'a str], bool, Option<&'a str>, bool);
        let cases: [Case; 6] = [
            (
                "openai",
                &["gpt-6-luna", "gpt-4o-mini-tts"],
                false,
                Some("gpt-6-luna"),
                false,
            ),
            ("openai", &["something-else"], false, None, false),
            ("anthropic", &["claude-haiku-5-5"], true, Some("claude-haiku-5-5"), true),
            ("groq", &["openai/gpt-oss-20b"], true, Some("openai/gpt-oss-20b"), true),
            (
                "local:ollama",
                &["nomic-embed-text", "whisper-1", "gemma4"],
                false,
                Some("gemma4"),
                false,
            ),
            ("local:ollama", &[], false, None, false),
        ];
        for (provider, ids, apple, chat, apple_speech) in cases {
            let defaults = defaults_for(provider, ids, apple);
            let label = format!("{provider} {ids:?}");
            assert_eq!(defaults.chat.map(|m| m.model).as_deref(), chat, "{label}");
            assert_eq!(
                is_apple_speech(defaults.transcription.as_ref()),
                apple_speech,
                "{label}"
            );
            if !apple_speech {
                assert_eq!(defaults.transcription, None, "{label}");
            }
        }
        let openai = defaults_for("openai", &["gpt-6-luna", "gpt-4o-mini-tts"], false);
        assert_eq!(openai.read_aloud, Some(ModelRef::new("openai", "gpt-4o-mini-tts")));
        assert_eq!(openai.images, None);
        // A provider's own speech models are its defaults when it lists them.
        let mistral = defaults_for("mistral", &["mistral-small-latest", "voxtral-mini-transcribe-3"], true);
        assert_eq!(
            mistral.transcription,
            Some(ModelRef::new("mistral", "voxtral-mini-transcribe-3"))
        );
        let gemini = defaults_for("gemini", &["gemini-4-hydrogen", "gemini-3.5-transcribe"], true);
        assert_eq!(
            gemini.transcription,
            Some(ModelRef::new("gemini", "gemini-3.5-transcribe"))
        );
    }

    // T7: a default the provider stopped listing is dropped silently, or reported for a job it wasn't offered for; the
    // user's pick doesn't replace it.
    #[test]
    fn a_default_no_longer_listed_is_reported_gone_until_the_user_picks_another() {
        let mut openai = defaults_for(
            "openai",
            &["gpt-6-luna", "gpt-transcribe", "gpt-image-2.6-flare"],
            false,
        );
        assert_eq!(
            openai.gone,
            vec![GoneDefault {
                job: ModelChoiceJob::ReadAloud,
                model: "gpt-4o-mini-tts".into()
            }]
        );
        openai.choose(ModelChoiceJob::ReadAloud, ModelRef::new("openai", "tts-2"));
        assert!(openai.gone.is_empty());
        assert_eq!(openai.get(ModelChoiceJob::ReadAloud).unwrap().model, "tts-2");
        assert!(defaults_for("anthropic", &["claude-haiku-5-5"], false).gone.is_empty());
    }

    // T8: a set applied with the user's pick from the same provider no longer shows in use, or another provider's
    // model is taken as the pick.
    #[test]
    fn a_set_applied_with_a_pick_from_its_provider_stays_in_use() {
        let mut picked = defaults_for(
            "openai",
            &["gpt-6-luna", "gpt-transcribe", "gpt-image-2.6-flare"],
            false,
        );
        picked.choose(ModelChoiceJob::ReadAloud, ModelRef::new("openai", "tts-2"));
        let settings = settings_of(&picked);
        let mut offered = defaults_for(
            "openai",
            &["gpt-6-luna", "gpt-transcribe", "gpt-image-2.6-flare"],
            false,
        );
        assert!(!is_defaults_in_use(&settings, &offered));
        offered.adopt_saved("openai", &settings);
        assert!(is_defaults_in_use(&settings, &offered));
        let mut other = defaults_for("gemini", &["gemini-4-hydrogen"], false);
        other.adopt_saved("gemini", &settings);
        assert!(!is_defaults_in_use(&settings, &other));
    }

    // T2: accepting a set misses chat or summaries, or clears a speech model Apple Speech can't yet replace.
    #[test]
    fn accepting_sets_chat_and_summaries_the_system_voices_and_no_images() {
        let settings = make_default_settings(&defaults_for("groq", &["openai/gpt-oss-20b"], false));
        assert_eq!(settings["chatModel"], json!("groq::openai/gpt-oss-20b"));
        assert_eq!(settings["analyzeModel"], json!("groq::openai/gpt-oss-20b"));
        assert_eq!(settings["transcriptionProvider"], Value::Null);
        assert_eq!(settings["transcriptionModel"], json!(""));
        assert_eq!(settings["readAloudEngine"], json!("macos"));
        assert_eq!(settings["imageModel"], Value::Null);
        // Apple Speech stands in: the speech model is left alone until it can run.
        let settings = make_default_settings(&defaults_for("anthropic", &["claude-haiku-5-5"], true));
        assert!(!settings.contains_key("transcriptionModel"));
    }

    // T3: accepting a set drops the user's saved models, adds one twice, or saves overrides nobody set.
    #[test]
    fn adds_each_model_once_and_keeps_the_saved_ones() {
        let listed = list(&["gemini-4-hydrogen"]);
        let defaults = find_defaults(&Catalog::empty(), "gemini", &listed, false, None);
        let models = add_default_models(&[SavedModel::new("mine")], &defaults, "gemini", &listed);
        assert_eq!(
            models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            vec!["mine", "gemini-4-hydrogen"]
        );
        assert!(models.iter().all(|m| m.overrides.is_none()));
    }

    // T4: a provider with a set is judged on its listing instead of the set, or a server ignores its saved models.
    #[test]
    fn judges_a_provider_with_a_set_on_that_set_and_a_server_on_its_saved_models() {
        assert_eq!(
            offered("gemini", &[], None).images.unwrap().model,
            "gemini-3.1-flash-lite-image"
        );
        assert_eq!(offered("local:ollama", &["gemma4"], None).chat.unwrap().model, "gemma4");
    }

    // T5: "In use" shows for a set after one job was changed, for another provider's set, or for an empty set.
    #[test]
    fn a_set_is_in_use_only_while_every_job_matches() {
        let gemini = offered("gemini", &[], None);
        let mut changed = settings_of(&gemini);
        changed.insert("analyzeModel".into(), json!("openai::gpt-6-luna"));
        let empty = offered("local:ollama", &[], None);
        let cases = [
            (settings_of(&gemini), gemini.clone(), true),
            (changed, gemini.clone(), false),
            (settings_of(&gemini), offered("openai", &[], None), false),
            (settings_of(&empty), empty, false),
        ];
        for (n, (settings, set, in_use)) in cases.into_iter().enumerate() {
            assert_eq!(is_defaults_in_use(&settings, &set), in_use, "case {n}");
        }
    }

    // T6: this device's Western and Indic sets are confused: one shows in use when the other was applied.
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
