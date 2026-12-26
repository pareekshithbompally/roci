//! xAI's voices and speech-to-text, and the models its own list leaves out. Its chat takes the OpenAI-compatible wire.

use futures::future::BoxFuture;
use rig_core::audio_generation::{AudioGenerationRequest, AudioGenerationRequestBuilder};
use rig_core::providers::openai::OpenAIConfig;
use rig_core::providers::xai::DIALECT;
use rig_core::providers::xai::audio_generation::TTS_1;
use roci_core::models::catalog::TermsUse;
use roci_core::models::registry::report::ListedModel;
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::speech::{VoiceOption, VoiceOrigin};
use roci_core::transcription::TimedText;
use roci_core::transcription::adapters::{CloudProfile, PartRequest};
use roci_core::transcription::catalog::CLOUD_PART_SECONDS;
use roci_core::transcription::language::find_language_hint;
use roci_core::transcription::types::TranscriptResult;
use serde_json::{Value, json};

use super::speaker::{Speaker, make_voices};
use super::transcriber::{TermLimit, Transcriber, UploadShape, UploadWire, fit_terms, make_heard};
use super::voice_list::{VoiceListWire, VoicePage, read_text, read_voices};
use super::{ListConnection, as_array, openai_compatible, trimmed};
use crate::Result;

const UPLOAD_PATH: &str = "v1/stt";
/// xAI's list has only its chat and image models. Hearing is its documented model; speaking has no model id there, so it goes by Rig's.
const SPEECH_MODELS: &[&str] = &[TTS_1, "grok-voice-transcribe-2.0"];
/// xAI's documented default voice: the rest come from its own list.
const DEFAULT_VOICE: &[(&str, &str)] = &[("eve", "Eve")];
const VOICES_PATH: &str = "v1/tts/voices";
const OWN_VOICES_PATH: &str = "v1/custom-voices";
/// xAI's documented limits: 100 terms of up to 50 characters, so 5,000 in all.
const TERM_LIMIT: TermLimit = TermLimit {
    count: 100,
    each: 50,
    total: 5_000,
};
const LANGUAGES: &[&str] = &[
    "ar", "bs", "bg", "yue", "ca", "zh", "hr", "cs", "da", "nl", "en", "fil", "fi", "fr", "de", "el", "hi", "hu", "id",
    "it", "ja", "ko", "mk", "ms", "nb", "fa", "pl", "pt", "ro", "ru", "sk", "es", "sv", "th", "tr", "uk", "ur", "vi",
];

/// The key for xAI's API, in Rig's own xAI dialect: what its media go through.
pub(crate) fn config(resolved: &ResolvedModel) -> OpenAIConfig {
    OpenAIConfig::with_key(&DIALECT, resolved.api_key.clone())
}

/// Its own list, and its speech models.
pub async fn list_models(connection: &ListConnection) -> Result<Vec<ListedModel>> {
    let mut listed = openai_compatible::list_models(connection).await?;
    let is_missing = |id: &&str| !listed.iter().any(|model| model.id == *id);
    let missing: Vec<&str> = SPEECH_MODELS.iter().copied().filter(is_missing).collect();
    listed.extend(missing.into_iter().map(ListedModel::new));
    Ok(listed)
}

/// xAI's speech models, both ways.
pub(crate) struct Speech;

impl Speaker for Speech {
    fn list_voices(&self, _model_id: &str) -> Vec<VoiceOption> {
        make_voices(DEFAULT_VOICE, None)
    }

    /// The user's own voices are on a list of their own, before xAI's.
    fn make_voice_lists(&self, api_key: &str) -> Vec<VoiceListWire> {
        let config = OpenAIConfig::with_key(&DIALECT, api_key);
        let library = VoiceListWire {
            provider: DIALECT.name,
            url: format!("{}/{VOICES_PATH}", trimmed(&config.base_url)),
            auth: ("Authorization", format!("Bearer {api_key}").into()),
            query: "",
            cursor: "pagination_token",
            read_page: |reply| read_page(reply, VoiceOrigin::Listed),
        };
        let own = VoiceListWire {
            url: format!("{}/{OWN_VOICES_PATH}", trimmed(&config.base_url)),
            query: "limit=1000",
            read_page: |reply| read_page(reply, VoiceOrigin::Own),
            ..library.clone()
        };
        vec![own, library]
    }

    /// xAI names the format in `output_format`; `auto`, as Rig says English unless told.
    fn make_speech_request(&self, text: &str, voice: &str) -> AudioGenerationRequest {
        AudioGenerationRequestBuilder::new(text, voice)
            .additional_params(json!({ "language": "auto", "output_format": { "codec": "wav" } }))
            .build()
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

    fn transcribe<'a>(
        &'a self,
        resolved: &'a ResolvedModel,
        part: PartRequest,
    ) -> BoxFuture<'a, Result<TranscriptResult>> {
        Box::pin(make_upload_wire(resolved, &part.languages, part.terms).transcribe(part.wav))
    }
}

/// xAI's upload. Its own wire, as Rig sends xAI's to `/v1/audio/transcriptions`, which xAI doesn't have.
pub(super) fn make_upload_wire(resolved: &ResolvedModel, languages: &[String], terms: Vec<String>) -> UploadWire {
    let mut fields = vec![("model".to_owned(), resolved.model_id.clone())];
    if let [only] = languages {
        fields.extend(find_language_hint(LANGUAGES, only).map(|code| ("language".to_owned(), code)));
    }
    let terms = fit_terms(terms, &TERM_LIMIT);
    fields.extend(terms.into_iter().map(|term| ("keyterm".to_owned(), term)));
    UploadWire {
        provider: DIALECT.name,
        model: resolved.model_id.clone(),
        url: format!("{}/{UPLOAD_PATH}", trimmed(&config(resolved).base_url)),
        headers: vec![("Authorization", format!("Bearer {}", resolved.api_key).into())],
        shape: UploadShape::Fields(fields),
        read_heard: |reply| {
            let words = as_array(reply.get("words")).iter().filter_map(read_word).collect();
            make_heard(reply["text"].as_str(), words)
        },
    }
}

/// A page of voices that came to be as `origin` says.
fn read_page(reply: &Value, origin: VoiceOrigin) -> Option<VoicePage> {
    let mut voices = read_voices(reply, "voices", read_voice)?;
    voices.iter_mut().for_each(|voice| voice.origin = origin);
    Some(VoicePage {
        voices,
        next: read_text(&reply["pagination_token"]),
    })
}

fn read_voice(voice: &Value) -> Option<VoiceOption> {
    let id = read_text(&voice["voice_id"])?;
    Some(VoiceOption {
        name: read_text(&voice["name"]).unwrap_or_else(|| id.clone()),
        id,
        languages: read_text(&voice["language"]).into_iter().collect(),
        ..VoiceOption::default()
    })
}

fn read_word(word: &Value) -> Option<TimedText> {
    Some(TimedText {
        text: word["text"].as_str()?.to_owned(),
        start: word["start"].as_f64()?,
        end: word["end"].as_f64()?,
    })
}

#[cfg(test)]
mod tests {
    use super::super::speaker::list_model_voices;
    use super::super::test_server::{Reply, serve};
    use super::*;
    use roci_core::models::registry::{ModelProvider, SavedModel};
    use roci_core::transcription::Timed;

    fn resolve(model: &str) -> ResolvedModel {
        ResolvedModel {
            model_id: model.into(),
            provider: "xai".into(),
            api_key: "k".into(),
            base_url: "https://api.x.ai/v1".into(),
            model: SavedModel::new(model),
            provider_config: ModelProvider::default(),
        }
    }

    // T1: Grok's voices and speech-to-text can't be chosen, as xAI's own list leaves them out; or one shows twice.
    #[tokio::test]
    async fn its_speech_models_join_its_list_once() {
        let listing = json!({ "data": [{ "id": "grok-4" }, { "id": "tts-1" }] });
        let server = serve(vec![Reply::json(200, listing)]).await;
        let connection = ListConnection {
            base_url: server.base_url(),
            ..ListConnection::default()
        };
        let listed = list_models(&connection).await.unwrap();
        let ids: Vec<&str> = listed.iter().map(|model| model.id.as_str()).collect();
        assert_eq!(ids, ["grok-4", "tts-1", "grok-voice-transcribe-2.0"]);
    }

    // T1: a voice the user made at xAI never shows, or a default xAI dropped still does.
    #[tokio::test]
    async fn its_voices_come_from_its_own_lists_the_default_first() {
        let listing = json!({ "voices": [
            { "voice_id": "ara", "name": "Ara", "language": "en" },
            { "voice_id": "eve", "name": "Eve", "language": "en" },
        ] });
        let own = json!({ "voices": [{ "voice_id": "k17hrosg", "name": "Mine" }], "pagination_token": "p2" });
        let own_end = json!({ "voices": [], "pagination_token": null });
        let server = serve(vec![
            Reply::json(200, own),
            Reply::json(200, own_end),
            Reply::json(200, listing),
        ])
        .await;
        let lists = Speech.make_voice_lists("k");
        let addresses: Vec<&str> = lists.iter().map(|list| list.url.as_str()).collect();
        assert_eq!(
            addresses,
            ["https://api.x.ai/v1/custom-voices", "https://api.x.ai/v1/tts/voices"]
        );
        let mut fetched = Vec::new();
        for mut list in lists {
            list.url = list.url.replace("https://api.x.ai", &server.root());
            fetched.extend(list.fetch().await.unwrap());
        }
        let voices = list_model_voices(&Speech, TTS_1, fetched.clone());
        let shown: Vec<_> = voices.iter().map(|v| (v.name.as_str(), v.origin)).collect();
        assert_eq!(
            shown,
            [
                ("Eve", VoiceOrigin::Listed),
                ("Mine", VoiceOrigin::Own),
                ("Ara", VoiceOrigin::Listed)
            ]
        );
        let sent = server.requests();
        assert_eq!(sent[1].path(), "/v1/custom-voices?limit=1000&pagination_token=p2");
        assert_eq!(sent[2].header("authorization"), Some("Bearer k"));

        fetched.retain(|voice| voice.id != "eve");
        let left = list_model_voices(&Speech, TTS_1, fetched);
        assert!(
            left.iter().all(|voice| voice.id != "eve"),
            "a default xAI dropped isn't listed"
        );
    }

    // T1: a part goes to Rig's address for xAI, which doesn't exist, or its fields come after the audio and are ignored.
    #[tokio::test]
    async fn an_upload_takes_xais_own_address_with_the_audio_last() {
        let words = json!([{ "text": "Hi.", "start": 0.5, "end": 1.0 }]);
        let server = serve(vec![Reply::json(200, json!({ "text": "Hi.", "words": words }))]).await;
        let mut wire = make_upload_wire(&resolve(SPEECH_MODELS[1]), &["en-IN".into()], vec!["Roci".into()]);
        assert_eq!(wire.url, "https://api.x.ai/v1/stt");
        wire.url = format!("{}/v1/stt", server.root());
        let heard = wire.transcribe(b"RIFF".to_vec()).await.unwrap();
        let word = || TimedText {
            text: "Hi.".into(),
            start: 0.5,
            end: 1.0,
        };
        let timed = Timed {
            segments: vec![word()],
            words: vec![word()],
        };
        assert_eq!(heard, TranscriptResult::from_timed(timed));
        let sent = server.requests().remove(0);
        assert_eq!(sent.header("authorization"), Some("Bearer k"));
        let values: Vec<String> = sent.parts().into_iter().map(|(_, value)| value).collect();
        assert_eq!(values, ["grok-voice-transcribe-2.0", "en", "Roci", "RIFF"]);
    }

    // T1: xAI answers in MP3, its default, which nothing here can play, or in English whatever the words are.
    #[tokio::test]
    async fn a_voice_is_asked_for_wav_in_the_words_own_language() {
        let server = serve(vec![Reply::json(200, json!("sound"))]).await;
        let client = config(&resolve(TTS_1)).with_base_url(server.root()).client();
        let request = Speech.make_speech_request("Hola.", "ara");
        client.audio_generation(TTS_1).call(request).await.unwrap();
        let sent = server.requests().remove(0);
        assert_eq!(sent.path(), "/v1/tts");
        let body =
            json!({ "text": "Hola.", "voice_id": "ara", "language": "auto", "output_format": { "codec": "wav" } });
        assert_eq!(sent.json(), body);
    }
}
