//! Highlight each word: a chunk's words timed by transcribing its audio on this Mac, for voices that don't time them.

use std::sync::Arc;

use super::marks::{SpeechMark, align_words};
use crate::models::ModelId;
use crate::transcription::audio::{SAMPLE_RATE, encode_wav, resample};
use crate::transcription::language::SpeechLanguage;
use crate::transcription::{Transcription, list_terms};
use crate::{Paths, Result};

/// Times words with one on-device speech model; api chooses it (Settings › Default Models › Speech).
#[derive(Clone)]
pub struct WordTimer {
    transcription: Transcription,
    paths: Arc<Paths>,
    model: ModelId,
    language: SpeechLanguage,
}

impl WordTimer {
    pub fn new(transcription: Transcription, paths: Arc<Paths>, model: ModelId, language: SpeechLanguage) -> Self {
        Self {
            transcription,
            paths,
            model,
            language,
        }
    }

    /// The chunk's words with when each is spoken (none when the model times none); runs on a blocking thread.
    pub(super) fn time_words(
        &self,
        runtime: &tokio::runtime::Handle,
        text: &str,
        samples: &[f32],
        rate: u32,
    ) -> Result<Vec<SpeechMark>> {
        let wav = encode_wav(&resample(samples, rate, SAMPLE_RATE)?)?;
        let heard = runtime.block_on(self.transcription.transcribe_audio(
            &self.paths,
            &self.model,
            &self.language,
            &wav,
            list_terms(&[]),
        ))?;
        Ok(if heard.words.is_empty() {
            Vec::new()
        } else {
            align_words(text, &heard.words)
        })
    }
}
