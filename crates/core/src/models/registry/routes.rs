//! How a record runs a job: the adapter chosen from what the model is, not from a curated list.

use serde::{Deserialize, Serialize};

use super::records::fits_job;
use super::sources::is_local_provider;
use super::spine::{Modality, ModelJob};

/// How a speech model runs: an API family (OpenAI-compatible, Deepgram, ElevenLabs), a chat model hearing audio
/// (multimodal), or an engine on this Mac.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TranscriptionAdapter {
    OpenaiCompatible,
    Deepgram,
    Elevenlabs,
    Multimodal,
    Hex,
    AppleSpeech,
    OnDevice,
}

/// Each provider's own speech endpoint.
const SPEECH_ENDPOINT_BY_PROVIDER: &[(&str, TranscriptionAdapter)] = &[
    ("openai", TranscriptionAdapter::OpenaiCompatible),
    ("groq", TranscriptionAdapter::OpenaiCompatible),
    ("deepgram", TranscriptionAdapter::Deepgram),
    ("elevenlabs", TranscriptionAdapter::Elevenlabs),
    ("hex", TranscriptionAdapter::Hex),
    ("apple-intelligence", TranscriptionAdapter::AppleSpeech),
    ("on-device", TranscriptionAdapter::OnDevice),
];

/// Audio in, text out, nothing else: a dedicated speech-to-text model.
pub fn is_speech_only(input: &[Modality], output: &[Modality]) -> bool {
    input.len() == 1 && output.len() == 1 && fits_job(input, output, ModelJob::Transcribe)
}

fn find_speech_endpoint(provider: &str) -> Option<TranscriptionAdapter> {
    if is_local_provider(provider) {
        return Some(TranscriptionAdapter::OpenaiCompatible);
    }
    SPEECH_ENDPOINT_BY_PROVIDER
        .iter()
        .find(|(p, _)| *p == provider)
        .map(|(_, adapter)| *adapter)
}

/// Speech-only models use their provider's speech endpoint when it has one; any other audio model is prompted. None when
/// the model can't take audio.
pub fn find_transcribe_adapter(
    provider: &str,
    input: &[Modality],
    output: &[Modality],
) -> Option<TranscriptionAdapter> {
    if !fits_job(input, output, ModelJob::Transcribe) {
        return None;
    }
    match find_speech_endpoint(provider) {
        Some(endpoint) if is_speech_only(input, output) => Some(endpoint),
        _ => Some(TranscriptionAdapter::Multimodal),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Modality::*;
    use TranscriptionAdapter as A;

    #[test]
    fn a_speech_only_model_uses_its_providers_speech_endpoint() {
        assert_eq!(
            find_transcribe_adapter("openai", &[Audio], &[Text]),
            Some(A::OpenaiCompatible)
        );
        assert_eq!(
            find_transcribe_adapter("deepgram", &[Audio], &[Text]),
            Some(A::Deepgram)
        );
        assert_eq!(
            find_transcribe_adapter("on-device", &[Audio], &[Text]),
            Some(A::OnDevice)
        );
        assert_eq!(
            find_transcribe_adapter("local:ollama", &[Audio], &[Text]),
            Some(A::OpenaiCompatible)
        );
    }

    #[test]
    fn no_speech_endpoint_or_a_model_that_also_chats_goes_through_the_multimodal_prompt() {
        assert_eq!(
            find_transcribe_adapter("gemini", &[Audio], &[Text]),
            Some(A::Multimodal)
        );
        assert_eq!(
            find_transcribe_adapter("openai", &[Text, Audio], &[Text]),
            Some(A::Multimodal)
        );
    }

    #[test]
    fn a_model_that_cannot_take_audio_has_no_route() {
        assert_eq!(find_transcribe_adapter("openai", &[Text], &[Text]), None);
        assert_eq!(find_transcribe_adapter("openai", &[], &[]), None);
    }
}
