//! Settings › Personalization (`personalization`) and Settings › Storage's retention (`storageRetention`), typed as the
//! old app stored them (camelCase, docs/adr/0015). Their rules (limits, validation, what they drive) come later; fields
//! this type doesn't name are kept in `other`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::keys::{SettingKey, read_object};
use super::values::{SettingValues, get_value};

/// How strongly on-device speech recognition favours the vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecognitionBoost {
    Off,
    Light,
    Normal,
    Strong,
}

/// A term speech recognition should write the user's way, and what it writes instead.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct VocabularyEntry {
    pub term: String,
    pub sounds_like: Vec<String>,
}

/// Who the user is, as prompts introduce them.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct UserProfile {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
}

/// How chat answers read (`brief`, `default`, `prose` …); unset: the default.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ResponsePreferences {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
}

/// The user's rewrites of the prompt templates; one not here uses the app's text.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PromptTemplates {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chat_style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chat_titles: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary_rules: Option<String>,
}

/// A prompt the user reuses from the chat box's "/" menu.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedPrompt {
    pub id: String,
    pub name: String,
    pub prompt: String,
}

/// Memory's switch: on unless turned off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MemorySwitch {
    pub enabled: bool,
}

impl Default for MemorySwitch {
    fn default() -> Self {
        MemorySwitch { enabled: true }
    }
}

/// `personalization` as stored.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Personalization {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<UserProfile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub responses: Option<ResponsePreferences>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_instructions: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub templates: Option<PromptTemplates>,
    pub saved_prompts: Vec<SavedPrompt>,
    pub memory: MemorySwitch,
    /// In priority order (engines that cap the list read the first terms).
    pub vocabulary: Vec<VocabularyEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recognition_boost: Option<RecognitionBoost>,
    /// BCP 47; unset: the device's language.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spoken_language: Option<String>,
    /// On-device chat models' tuning by model id, in llama-server's option names: only what the user changed.
    pub model_tuning: BTreeMap<String, Map<String, Value>>,
    /// Fields this type doesn't name, kept as stored.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

pub fn read_personalization(settings: &SettingValues) -> Personalization {
    read_object(get_value(settings, SettingKey::Personalization))
}

/// `storageRetention`: days each class (`meetings`, `chats`, `dictations`, or an asset kind) is kept; a class not named
/// is kept forever.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StorageRetention {
    pub days: BTreeMap<String, u32>,
}

pub fn read_storage_retention(settings: &SettingValues) -> StorageRetention {
    read_object(get_value(settings, SettingKey::StorageRetention))
}
