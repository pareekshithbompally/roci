//! What a voice model or a cloud voice answers (WAV) read as samples.

use crate::transcription::audio::read_wav;
use crate::{Error, Result};

/// A WAV's samples as mono floats in [-1, 1], with its rate (what every voice answers).
pub fn samples_of(wav: &[u8]) -> Result<(Vec<f32>, u32)> {
    read_wav(wav)
        .map(|(samples, spec)| (samples, spec.sample_rate))
        .map_err(|e| Error::Internal(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::LocalEngine;
    use crate::transcription::Hints;
    use crate::transcription::audio::{SAMPLE_RATE, resample};
    use crate::transcription::engine::Engine;
    use crate::transcription::language::SpeechLanguage;
    use std::path::Path;
    use std::sync::Arc;

    /// Real models: each voice in `ROCI_VOICE_DIRS` speaks a sentence the model in `ROCI_STT_DIR` transcribes back.
    #[test]
    #[ignore = "needs downloaded voice models and Parakeet"]
    fn each_voice_model_speaks_intelligibly() {
        let dirs = std::env::var("ROCI_VOICE_DIRS").unwrap();
        let parakeet = Path::new(&std::env::var("ROCI_STT_DIR").unwrap()).join("parakeet-unified-en-0.6b-Q8_0.gguf");
        let scratch = std::env::temp_dir();
        let paths = crate::Paths {
            app_data: scratch.clone(),
            database: scratch.join("unused.db"),
            resources: scratch.clone(),
            logs: scratch.clone(),
            downloads: scratch,
            llama_server: None,
        };
        let voices = LocalEngine::new(Arc::new(paths), crate::events::Events::new());
        let stt = Engine::default();
        for dir in dirs.split(',') {
            let ggufs: Vec<_> = std::fs::read_dir(dir)
                .unwrap()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "gguf"))
                .collect();
            let projector = ggufs.iter().find(|p| p.to_string_lossy().contains("mmproj")).unwrap();
            let model = ggufs.iter().find(|p| !p.to_string_lossy().contains("mmproj")).unwrap();
            let wav = voices
                .speak_text(
                    dir,
                    model,
                    projector,
                    "The quarterly review is on Friday morning.",
                    None,
                )
                .unwrap();
            let (pcm, rate) = samples_of(&wav).unwrap();
            assert!(pcm.len() > rate as usize, "{dir}: under a second of audio");
            let pcm = resample(&pcm, rate, SAMPLE_RATE).unwrap();
            let heard: String = stt
                .transcribe(
                    "parakeet-unified-en",
                    &parakeet,
                    &pcm,
                    &SpeechLanguage::told("en"),
                    Hints::Given,
                )
                .unwrap()
                .segments
                .into_iter()
                .map(|t| t.text)
                .collect();
            println!("{dir}: {heard}");
            let heard = heard.to_lowercase();
            assert!(
                heard.contains("quarterly") && heard.contains("friday"),
                "{dir} was heard as {heard:?}"
            );
        }
    }
}
