//! Groq through Rig's own client, its voices and speech-to-text too; its web search is its own `browser_search` tool.

use rig_core::driver::Model;
use rig_core::providers::openai::OpenAIConfig;
use rig_core::providers::openai::wire::{Chat, GROQ};
use roci_core::models::catalog::TermsUse;
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::speech::VoiceOption;
use roci_core::transcription::adapters::CloudProfile;
use roci_core::transcription::catalog::CLOUD_PART_SECONDS;

use super::speaker::{Speaker, make_voices};
use super::transcriber::Transcriber;

/// Its English Orpheus's voices, then its Arabic one's: Groq has no list to ask for, so docs/release.md checks these.
const ENGLISH_VOICES: &[(&str, &str)] = &[
    ("autumn", "Autumn"),
    ("diana", "Diana"),
    ("hannah", "Hannah"),
    ("austin", "Austin"),
    ("daniel", "Daniel"),
    ("troy", "Troy"),
];
const ARABIC_VOICES: &[(&str, &str)] = &[
    ("abdullah", "Abdullah"),
    ("fahad", "Fahad"),
    ("sultan", "Sultan"),
    ("lulwa", "Lulwa"),
    ("noura", "Noura"),
    ("aisha", "Aisha"),
];
/// The most characters Orpheus is documented to take in one request; past it Groq refuses it.
const MAX_SPOKEN_CHARACTERS: usize = 200;

/// The key for Groq's API: chat connects it through `http()`, media through Rig's own client.
pub(crate) fn config(resolved: &ResolvedModel) -> OpenAIConfig {
    OpenAIConfig::with_key(&GROQ, resolved.api_key.clone())
}

/// The resolved model on Groq's API.
pub fn create_model(resolved: &ResolvedModel) -> Model<Chat> {
    config(resolved).connect(super::http()).chat(resolved.model_id.clone())
}

/// Groq's speech models: Orpheus speaks, and Whisper, which cuts long audio into windows itself, hears.
pub(crate) struct Speech;

impl Speaker for Speech {
    fn list_voices(&self, model_id: &str) -> Vec<VoiceOption> {
        if model_id.contains("arabic") {
            make_voices(ARABIC_VOICES, Some("ar"))
        } else {
            make_voices(ENGLISH_VOICES, Some("en"))
        }
    }

    fn max_characters(&self) -> Option<usize> {
        Some(MAX_SPOKEN_CHARACTERS)
    }
}

impl Transcriber for Speech {
    fn describe(&self, _model_id: &str) -> CloudProfile {
        CloudProfile {
            terms: TermsUse::Prompted,
            part_seconds: CLOUD_PART_SECONDS,
            goes_live: true,
            session_limit: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_server::{Reply, serve};
    use super::*;
    use roci_core::models::registry::{ModelProvider, SavedModel};
    use serde_json::json;

    // T1: Groq refuses a voice it doesn't have, or a model is offered the other language's voices.
    #[tokio::test]
    async fn each_orpheus_speaks_in_its_own_voices() {
        let first = |model: &str| Speech.list_voices(model).remove(0).id;
        assert_eq!(first("canopylabs/orpheus-arabic-saudi"), "abdullah");
        let model = "canopylabs/orpheus-v1-english";
        let resolved = ResolvedModel {
            model_id: model.into(),
            provider: "groq".into(),
            api_key: "k".into(),
            base_url: String::new(),
            model: SavedModel::new(model),
            provider_config: ModelProvider::default(),
        };
        let server = serve(vec![Reply::json(200, json!("sound"))]).await;
        let client = config(&resolved).with_base_url(server.base_url()).client();
        let request = Speech.make_speech_request("Hello.", &first(model));
        client.audio_generation(model).call(request).await.unwrap();
        let sent = server.requests().remove(0);
        assert_eq!(sent.path(), "/v1/audio/speech");
        let body = sent.json();
        assert_eq!((&body["model"], &body["input"]), (&json!(model), &json!("Hello.")));
        assert_eq!(
            (&body["voice"], &body["response_format"]),
            (&json!("autumn"), &json!("wav"))
        );
    }
}
