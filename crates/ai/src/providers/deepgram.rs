//! Deepgram's speech-to-text: uploads and live sessions take the same settings, and the same models.

use std::sync::Arc;

use futures::future::BoxFuture;
use roci_core::models::catalog::TermsUse;
use roci_core::models::registry::report::ListedModel;
use roci_core::models::registry::sources::ResolvedModel;
use roci_core::transcription::TimedText;
use roci_core::transcription::adapters::{CloudProfile, PartRequest, SessionRequest};
use roci_core::transcription::audio::SAMPLE_RATE;
use roci_core::transcription::catalog::CLOUD_PART_SECONDS;
use roci_core::transcription::language::find_language_hint;
use roci_core::transcription::types::TranscriptResult;
use serde::Deserialize;
use serde_json::{Value, json};

use super::live::{LiveProtocol, LiveSetup, SESSION_LIMIT, Transcript, make_live_request, parse_message};
use super::transcriber::{TermLimit, Transcriber, UploadShape, UploadWire, fit_terms, make_heard};
use super::{ListConnection, OPENAI_MODELS_PATH, as_array, get_json, trimmed};
use crate::{Error, Result};

const LISTEN_PATH: &str = "listen";
/// Deepgram takes 500 tokens of terms (a character is at most about one) and advises 20 to 50; a term's length is Roci's own cap.
const TERM_LIMIT: TermLimit = TermLimit {
    count: 50,
    each: 50,
    total: 500,
};

/// The languages Nova-3 hears mixed together (`language=multi`).
const MIXED_LANGUAGES: &[&str] = &[
    "af", "ar", "be", "bn", "bs", "bg", "ca", "zh-HK", "zh", "zh-CN", "zh-Hans", "hr", "cs", "da", "nl", "en", "en-US",
    "en-GB", "en-AU", "en-NZ", "en-IN", "en-CA", "et", "fi", "nl-BE", "fr", "gl", "de", "el", "gu", "he", "hi", "hu",
    "id", "it", "ja", "kn", "ko", "lv", "lt", "mk", "ms", "mr", "no", "fa", "pl", "pt", "ro", "ru", "sr", "sk", "sl",
    "es", "sv", "tl", "ta", "te", "th", "tr", "uk", "vi", "xh", "zu",
];

/// Its Nova models: `GET {base}/models` answers anyone, so the key is checked first.
pub async fn list_models(connection: &ListConnection) -> Result<Vec<ListedModel>> {
    let connection = connection.with_key_header("Authorization", "Token ");
    let base = trimmed(&connection.base_url);
    get_json(&format!("{base}/auth/token"), &connection).await?;
    let listing = get_json(&format!("{base}{OPENAI_MODELS_PATH}"), &connection).await?;
    Ok(read_listing(&listing))
}

/// `{ stt: [{ canonical_name, streaming, batch }] }`, a model once for each of its versions.
fn read_listing(listing: &Value) -> Vec<ListedModel> {
    let mut names: Vec<&str> = as_array(listing.get("stt"))
        .iter()
        .filter(|model| model["streaming"] == true && model["batch"] == true)
        .filter_map(|model| model["canonical_name"].as_str())
        .filter(|name| name.starts_with("nova-"))
        .collect();
    names.sort_unstable_by(|a, b| b.cmp(a));
    names.dedup();
    names.into_iter().map(ListedModel::new).collect()
}

/// Only Nova-3 reads terms as they are.
fn reads_terms(model_id: &str) -> bool {
    model_id.starts_with("nova-3")
}

/// What Deepgram is told of a model, the languages spoken and the terms.
fn make_params(model_id: &str, languages: &[String], terms: Vec<String>) -> Vec<(&'static str, String)> {
    let mut params = vec![("model", model_id.to_owned()), ("smart_format", "true".into())];
    let hears_mixed = matches!(model_id, "nova-3" | "nova-3-general");
    let hints = languages.iter().map(|code| find_language_hint(MIXED_LANGUAGES, code));
    match (hints.collect::<Option<Vec<_>>>(), languages) {
        (Some(hints), _) if hears_mixed => {
            params.push(("language", "multi".into()));
            params.extend(hints.into_iter().map(|code| ("language_hint", code)));
        }
        (_, [only]) => params.push(("language", only.clone())),
        _ => params.push(("language", "multi".into())),
    }
    if reads_terms(model_id) {
        let terms = fit_terms(terms, &TERM_LIMIT);
        params.extend(terms.into_iter().map(|term| ("keyterm", term)));
    }
    params
}

/// Deepgram's speech-to-text models.
pub(crate) struct Speech;

impl Transcriber for Speech {
    fn describe(&self, model_id: &str) -> CloudProfile {
        CloudProfile {
            terms: if reads_terms(model_id) {
                TermsUse::Prompted
            } else {
                TermsUse::Corrected
            },
            part_seconds: CLOUD_PART_SECONDS,
            goes_live: true,
            session_limit: Some(SESSION_LIMIT),
        }
    }

    fn transcribe<'a>(
        &'a self,
        resolved: &'a ResolvedModel,
        part: PartRequest,
    ) -> BoxFuture<'a, Result<TranscriptResult>> {
        Box::pin(async move {
            let wire = make_upload_wire(resolved, &part.languages, part.terms)?;
            wire.transcribe(part.wav).await
        })
    }

    fn make_live_setup(&self, resolved: &ResolvedModel, request: SessionRequest) -> Result<LiveSetup> {
        let mut params = make_params(&resolved.model_id, &request.languages, request.terms);
        params.extend([
            ("encoding", "linear16".into()),
            ("sample_rate", SAMPLE_RATE.to_string()),
            ("interim_results", "true".into()),
        ]);
        let key = format!("Token {}", resolved.api_key);
        Ok(LiveSetup {
            request: make_live_request(&resolved.base_url, LISTEN_PATH, &params, ("Authorization", &key))?,
            protocol: Arc::new(DeepgramLive),
        })
    }
}

/// Deepgram's upload. Its own wire, as Rig has no Deepgram: the settings are in the address, and the body is the audio.
pub(super) fn make_upload_wire(
    resolved: &ResolvedModel,
    languages: &[String],
    terms: Vec<String>,
) -> Result<UploadWire> {
    let address = format!("{}/{LISTEN_PATH}", trimmed(&resolved.base_url));
    let params = make_params(&resolved.model_id, languages, terms);
    let address =
        reqwest::Url::parse_with_params(&address, params).map_err(|error| Error::InvalidInput(error.to_string()))?;
    Ok(UploadWire {
        provider: "deepgram",
        model: resolved.model_id.clone(),
        url: address.into(),
        headers: vec![("Authorization", format!("Token {}", resolved.api_key).into())],
        shape: UploadShape::Audio,
        read_heard: |reply| {
            let heard = &reply["results"]["channels"][0]["alternatives"][0];
            let words = as_array(heard.get("words")).iter().filter_map(read_word).collect();
            make_heard(heard["transcript"].as_str(), words)
        },
    })
}

fn read_word(word: &Value) -> Option<TimedText> {
    let text = word["punctuated_word"].as_str().or_else(|| word["word"].as_str())?;
    Some(TimedText {
        text: text.to_owned(),
        start: word["start"].as_f64()?,
        end: word["end"].as_f64()?,
    })
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum ServerEvent {
    Results {
        #[serde(default)]
        is_final: bool,
        channel: Channel,
    },
    Error {
        #[serde(default)]
        description: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct Channel {
    alternatives: Vec<Alternative>,
}

#[derive(Deserialize)]
struct Alternative {
    transcript: String,
}

/// Its settings are in the address, and it is ready once connected.
struct DeepgramLive;

impl LiveProtocol for DeepgramLive {
    fn greets(&self) -> bool {
        false
    }

    fn make_turn_end(&self) -> Value {
        json!({ "type": "Finalize" })
    }

    /// A turn's words may come in any number of final pieces, so only the end says there are no more.
    fn make_goodbye(&self) -> Option<Value> {
        Some(json!({ "type": "CloseStream" }))
    }

    fn read_message(&self, message: &str, transcript: &mut Transcript) -> Result<()> {
        match parse_message(message)? {
            ServerEvent::Results { is_final, channel } => {
                let words = channel.alternatives.into_iter().next().map(|heard| heard.transcript);
                let words = words.unwrap_or_default();
                if is_final {
                    transcript.settle_turn(None, words);
                } else {
                    transcript.replace_words(words);
                }
                Ok(())
            }
            ServerEvent::Error { description } => Err(Error::Provider(description)),
            ServerEvent::Other => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A language Nova-3 can't hear mixed makes Deepgram refuse the whole session.
    #[test]
    fn languages_are_mixed_only_when_the_model_hears_them_all_so() {
        let send = |model: &str, languages: &[&str]| {
            let languages: Vec<String> = languages.iter().map(|code| (*code).to_owned()).collect();
            let params = make_params(model, &languages, vec!["Roci".into()]);
            let sent = params
                .into_iter()
                .skip(2)
                .map(|(name, value)| format!("{name}={value}"));
            sent.collect::<Vec<_>>().join("&")
        };
        assert_eq!(
            send("nova-3-general", &["hi", "en-IN"]),
            "language=multi&language_hint=hi&language_hint=en-IN&keyterm=Roci"
        );
        assert_eq!(send("nova-3-general", &["sq"]), "language=sq&keyterm=Roci");
        assert_eq!(send("nova-2-general", &["hi"]), "language=hi");
    }

    // Every version of a model is offered as its own, or models that only take files are.
    #[test]
    fn the_list_names_each_nova_model_once() {
        let model =
            |name: &str, streaming: bool| json!({ "canonical_name": name, "streaming": streaming, "batch": true });
        let listed = read_listing(&json!({ "stt": [
            model("nova-2-general", true), model("nova-3-general", true), model("nova-3-general", true),
            model("nova-3-batch", false), model("whisper-large", true),
        ] }));
        let ids: Vec<&str> = listed.iter().map(|model| model.id.as_str()).collect();
        assert_eq!(ids, ["nova-3-general", "nova-2-general"]);
    }
}
