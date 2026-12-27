//! The settings keys: every key the app stores, its stored name (docs/adr/0015) and its value's JSON shape.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Every stored setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SettingKey {
    ChatModel,
    AnalyzeModel,
    TranscriptionProvider,
    TranscriptionModel,
    ImageProvider,
    ImageModel,
    ReadAloudEngine,
    ReadAloudVoice,
    ReadAloudWordTimings,
    ChatTitles,
    FollowUps,
    RefineSearch,
    ChatTools,
    HideToolCalls,
    ShowModelAvatars,
    DefaultAudioSource,
    LiveTranscription,
    AutoTranscribe,
    JobProcessing,
    ModelIdleMinutes,
    OnDeviceEngine,
    ModelDirectory,
    AppleIntelligenceIntegration,
    CalendarIntegration,
    RemindersIntegration,
    AppleNotesIntegration,
    SpotlightIntegration,
    HexIntegration,
    Notifications,
    Personalization,
    StorageRetention,
    Onboarding,
    Haptics,
    SilenceCheckMinutes,
    Routines,
    PdfMarkup,
    Pairing,
    /// How long an iPhone keeps its microphone open for the keyboard; 0: only while dictating.
    MicSessionMinutes,
    /// The new chat page stands plain, without its suggestion cards.
    HideStartCards,
}

/// The JSON a key's readable value has. `null` (a cleared value) is readable for every key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueShape {
    Text,
    Bool,
    /// A number, or its text (the old app saved some as text).
    Number,
    Object,
}

impl SettingKey {
    pub const ALL: [SettingKey; 39] = [
        SettingKey::ChatModel,
        SettingKey::AnalyzeModel,
        SettingKey::TranscriptionProvider,
        SettingKey::TranscriptionModel,
        SettingKey::ImageProvider,
        SettingKey::ImageModel,
        SettingKey::ReadAloudEngine,
        SettingKey::ReadAloudVoice,
        SettingKey::ReadAloudWordTimings,
        SettingKey::ChatTitles,
        SettingKey::FollowUps,
        SettingKey::RefineSearch,
        SettingKey::ChatTools,
        SettingKey::HideToolCalls,
        SettingKey::ShowModelAvatars,
        SettingKey::DefaultAudioSource,
        SettingKey::LiveTranscription,
        SettingKey::AutoTranscribe,
        SettingKey::JobProcessing,
        SettingKey::ModelIdleMinutes,
        SettingKey::OnDeviceEngine,
        SettingKey::ModelDirectory,
        SettingKey::AppleIntelligenceIntegration,
        SettingKey::CalendarIntegration,
        SettingKey::RemindersIntegration,
        SettingKey::AppleNotesIntegration,
        SettingKey::SpotlightIntegration,
        SettingKey::HexIntegration,
        SettingKey::Notifications,
        SettingKey::Personalization,
        SettingKey::StorageRetention,
        SettingKey::Onboarding,
        SettingKey::Haptics,
        SettingKey::SilenceCheckMinutes,
        SettingKey::Routines,
        SettingKey::PdfMarkup,
        SettingKey::Pairing,
        SettingKey::MicSessionMinutes,
        SettingKey::HideStartCards,
    ];

    /// The key as the database stores it.
    pub const fn as_str(self) -> &'static str {
        match self {
            SettingKey::ChatModel => "chatModel",
            SettingKey::AnalyzeModel => "analyzeModel",
            SettingKey::TranscriptionProvider => "transcriptionProvider",
            SettingKey::TranscriptionModel => "transcriptionModel",
            SettingKey::ImageProvider => "imageProvider",
            SettingKey::ImageModel => "imageModel",
            SettingKey::ReadAloudEngine => "readAloudEngine",
            SettingKey::ReadAloudVoice => "readAloudVoice",
            SettingKey::ReadAloudWordTimings => "readAloudWordTimings",
            SettingKey::ChatTitles => "chatTitles",
            SettingKey::FollowUps => "followUps",
            SettingKey::RefineSearch => "refineSearch",
            SettingKey::ChatTools => "chatTools",
            SettingKey::HideToolCalls => "hideToolCalls",
            SettingKey::ShowModelAvatars => "showModelAvatars",
            SettingKey::DefaultAudioSource => "defaultAudioSource",
            SettingKey::LiveTranscription => "liveTranscription",
            SettingKey::AutoTranscribe => "autoTranscribe",
            SettingKey::JobProcessing => "jobProcessing",
            SettingKey::ModelIdleMinutes => "modelIdleMinutes",
            SettingKey::OnDeviceEngine => "onDeviceEngine",
            SettingKey::ModelDirectory => "modelDirectory",
            SettingKey::AppleIntelligenceIntegration => "appleIntelligenceIntegration",
            SettingKey::CalendarIntegration => "calendarIntegration",
            SettingKey::RemindersIntegration => "remindersIntegration",
            SettingKey::AppleNotesIntegration => "appleNotesIntegration",
            SettingKey::SpotlightIntegration => "spotlightIntegration",
            SettingKey::HexIntegration => "hexIntegration",
            SettingKey::Notifications => "notifications",
            SettingKey::Personalization => "personalization",
            SettingKey::StorageRetention => "storageRetention",
            SettingKey::Onboarding => "onboarding",
            SettingKey::Haptics => "haptics",
            SettingKey::SilenceCheckMinutes => "silenceCheckMinutes",
            SettingKey::Routines => "routines",
            SettingKey::PdfMarkup => "pdfMarkup",
            SettingKey::Pairing => "pairing",
            SettingKey::MicSessionMinutes => "micSessionMinutes",
            SettingKey::HideStartCards => "hideStartCards",
        }
    }

    /// The key a stored name names; None for a name the app doesn't know.
    pub fn parse(name: &str) -> Option<SettingKey> {
        SettingKey::ALL.into_iter().find(|key| key.as_str() == name)
    }

    /// The JSON a readable value of this key has.
    pub const fn shape(self) -> ValueShape {
        match self {
            SettingKey::ChatModel
            | SettingKey::AnalyzeModel
            | SettingKey::TranscriptionProvider
            | SettingKey::TranscriptionModel
            | SettingKey::ImageProvider
            | SettingKey::ImageModel
            | SettingKey::ReadAloudEngine
            | SettingKey::ReadAloudVoice
            | SettingKey::DefaultAudioSource
            | SettingKey::ModelDirectory => ValueShape::Text,
            SettingKey::ChatTitles
            | SettingKey::ReadAloudWordTimings
            | SettingKey::FollowUps
            | SettingKey::RefineSearch
            | SettingKey::HideToolCalls
            | SettingKey::ShowModelAvatars
            | SettingKey::HideStartCards
            | SettingKey::LiveTranscription
            | SettingKey::AutoTranscribe
            | SettingKey::Haptics => ValueShape::Bool,
            SettingKey::ModelIdleMinutes | SettingKey::SilenceCheckMinutes | SettingKey::MicSessionMinutes => {
                ValueShape::Number
            }
            SettingKey::ChatTools
            | SettingKey::JobProcessing
            | SettingKey::OnDeviceEngine
            | SettingKey::AppleIntelligenceIntegration
            | SettingKey::CalendarIntegration
            | SettingKey::RemindersIntegration
            | SettingKey::AppleNotesIntegration
            | SettingKey::SpotlightIntegration
            | SettingKey::HexIntegration
            | SettingKey::Notifications
            | SettingKey::Personalization
            | SettingKey::StorageRetention
            | SettingKey::Onboarding
            | SettingKey::Routines
            | SettingKey::PdfMarkup
            | SettingKey::Pairing => ValueShape::Object,
        }
    }

    /// Whether `value` is readable as this key's value (`null` always is).
    pub fn is_readable(self, value: &Value) -> bool {
        match (self.shape(), value) {
            (_, Value::Null) => true,
            (ValueShape::Text, Value::String(_)) | (ValueShape::Bool, Value::Bool(_)) => true,
            (ValueShape::Bool, Value::String(text)) => text.trim().parse::<bool>().is_ok(),
            (ValueShape::Number, Value::Number(_)) => true,
            (ValueShape::Number, Value::String(text)) => text.trim().parse::<f64>().is_ok(),
            (ValueShape::Object, Value::Object(_)) => true,
            _ => false,
        }
    }
}

impl std::fmt::Display for SettingKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A stored value's JSON; text that isn't JSON is that text (the old app saved such values as they were).
pub fn parse_stored_value(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.to_string()))
}

/// A scalar read leniently: as it is, or from its text (`"15"`, `"true"`). None when unset, cleared or another shape.
pub fn read_scalar<T: DeserializeOwned>(value: Option<&Value>) -> Option<T> {
    let value = value.filter(|v| !v.is_null())?;
    if let Ok(scalar) = serde_json::from_value(value.clone()) {
        return Some(scalar);
    }
    let text = value.as_str()?.trim();
    serde_json::from_str(text).ok()
}

/// A stored object read leniently into `T`.
pub fn read_object<T: Serialize + DeserializeOwned + Default>(value: Option<&Value>) -> T {
    let Some(Value::Object(stored)) = value else {
        return T::default();
    };
    // Whole, in one go, when it reads; otherwise field by field over the defaults.
    if let Ok(read) = serde_json::from_value(Value::Object(stored.clone())) {
        return read;
    }
    let Ok(Value::Object(mut merged)) = serde_json::to_value(T::default()) else {
        return T::default();
    };
    for (field, value) in stored {
        let candidates = [Some(value.clone()), as_scalar_text(value)];
        for candidate in candidates.into_iter().flatten() {
            let mut trial: Map<String, Value> = merged.clone();
            trial.insert(field.clone(), candidate);
            if serde_json::from_value::<T>(Value::Object(trial.clone())).is_ok() {
                merged = trial;
                break;
            }
        }
    }
    serde_json::from_value(Value::Object(merged)).unwrap_or_default()
}

/// A scalar saved as text, as the scalar it spells (`"15"` → 15).
fn as_scalar_text(value: &Value) -> Option<Value> {
    let parsed: Value = serde_json::from_str(value.as_str()?.trim()).ok()?;
    (!parsed.is_object() && !parsed.is_array() && !parsed.is_string()).then_some(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(default, rename_all = "camelCase")]
    struct Sample {
        on: bool,
        minutes: u32,
        name: Option<String>,
    }

    // T1: a key's event name drifts from its stored name, so the app never hears the change.
    #[test]
    fn every_key_round_trips_through_its_stored_name() {
        for key in SettingKey::ALL {
            assert_eq!(SettingKey::parse(key.as_str()), Some(key));
            assert_eq!(serde_json::to_value(key).unwrap(), json!(key.as_str()));
        }
        assert_eq!(SettingKey::parse("noSuchKey"), None);
    }

    // T2: old-app text scalars ("15", unquoted text) read as missing.
    #[test]
    fn scalars_are_read_as_saved_or_from_their_text() {
        assert_eq!(read_scalar::<u32>(Some(&json!(15))), Some(15));
        assert_eq!(read_scalar::<u32>(Some(&json!("15"))), Some(15));
        assert_eq!(read_scalar::<bool>(Some(&json!("true"))), Some(true));
        assert_eq!(read_scalar::<u32>(Some(&Value::Null)), None);
        assert_eq!(read_scalar::<u32>(Some(&json!("soon"))), None);
        assert_eq!(parse_stored_value("macos"), json!("macos"));
        assert_eq!(parse_stored_value("\"macos\""), json!("macos"));
    }

    // T3: one bad field in a saved object resets the whole object.
    #[test]
    fn a_wrong_typed_field_takes_its_default_and_the_others_are_read() {
        let read: Sample = read_object(Some(&json!({ "on": "yes", "minutes": "7", "name": "a", "zz": 1 })));
        assert_eq!(
            read,
            Sample {
                on: false,
                minutes: 7,
                name: Some("a".into())
            }
        );
        assert_eq!(read_object::<Sample>(Some(&json!([1]))), Sample::default());
    }

    // T4: a value of the wrong shape is judged readable and overwritten.
    #[test]
    fn readability_follows_each_keys_shape() {
        assert!(SettingKey::ModelIdleMinutes.is_readable(&json!("15")));
        assert!(SettingKey::Notifications.is_readable(&Value::Null));
        assert!(!SettingKey::Notifications.is_readable(&json!("on")));
        assert!(!SettingKey::HideToolCalls.is_readable(&json!(3)));
    }
}
