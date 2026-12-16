//! The one transcription pipeline: audio → 16 kHz mono → speech spans → parts → the engine per part → one result timed
//! on the recording's clock. Only speech reaches the model, so silence can't become invented text.

use std::future::Future;
use std::sync::Arc;

use tokio::sync::watch;

use super::adapters::SpeechRunner;
use super::audio::{SAMPLE_RATE, encode_wav, read_mono_samples};
use super::engine::cut_windows;
use super::types::{TranscriptResult, TranscriptSegment, TranscriptionProgress};
use super::vad::SpeechSpan;
use crate::store::Store;
use crate::{Error, Result};

const RATE: usize = SAMPLE_RATE as usize;
/// A pause this long starts a new paragraph, and a new range in audio of one language.
const PARAGRAPH_PAUSE_MS: usize = 2_000;
/// Ranges shorter than this are extended on both sides with real audio.
const MIN_RANGE_MS: usize = 1_500;
/// The largest recording transcribed.
const MAX_SIZE_MB: usize = 500;
const MAX_SIZE_BYTES: usize = MAX_SIZE_MB * 1024 * 1024;
/// A WAV header is 44 bytes; a file this size or smaller holds no audio.
const WAV_HEADER_BYTES: usize = 44;
/// Header + at least 1 s of 16 kHz 16-bit mono.
const MIN_AUDIO_BYTES: usize = WAV_HEADER_BYTES + RATE * 2;
/// A whole recording with no speech: nothing to summarize.
pub const NO_SPEECH: &str = "No speech detected in this recording — transcription skipped.";

/// How speech is cut into parts for an engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartRule {
    /// Speech spans closer than this are transcribed as one range.
    pub merge_gap_ms: usize,
    pub max_seconds: usize,
}

impl PartRule {
    /// Audio in one language: long parts, up to what the engine takes.
    pub fn of_one_language(max_seconds: usize) -> Self {
        Self {
            merge_gap_ms: PARAGRAPH_PAUSE_MS,
            max_seconds,
        }
    }

    /// Audio whose language a model detects once per 30 s window (Whisper): parts fill that window and no more.
    pub const DETECTED_LANGUAGE: Self = Self {
        merge_gap_ms: PARAGRAPH_PAUSE_MS,
        max_seconds: 30,
    };

    /// Audio that may change language: cut at short pauses, so each part is mostly in one.
    pub const MIXED_LANGUAGES: Self = Self {
        merge_gap_ms: 500,
        max_seconds: 30,
    };

    fn max_samples(self) -> usize {
        self.max_seconds * RATE
    }
}

/// Stops a run: the part in flight is dropped and no more are sent. Cheap to clone; every clone cancels the same run.
#[derive(Clone, Debug)]
pub struct CancelToken {
    sender: Arc<watch::Sender<bool>>,
}

impl Default for CancelToken {
    fn default() -> Self {
        Self {
            sender: Arc::new(watch::channel(false).0),
        }
    }
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.sender.send_replace(true);
    }

    pub fn is_cancelled(&self) -> bool {
        *self.sender.borrow()
    }

    /// Resolves once cancelled.
    pub async fn cancelled(&self) {
        let mut receiver = self.sender.subscribe();
        let _ = receiver.wait_for(|cancelled| *cancelled).await;
    }

    /// `work`, or `Error::Cancelled` as soon as this is cancelled.
    pub async fn run<T>(&self, work: impl Future<Output = Result<T>>) -> Result<T> {
        if self.is_cancelled() {
            return Err(Error::Cancelled);
        }
        tokio::select! {
            result = work => result,
            () = self.cancelled() => Err(Error::Cancelled),
        }
    }
}

/// What silence means: an error for a whole recording (nothing to summarize), nothing at all for a live chunk (a pause
/// in the meeting).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Silence {
    Error,
    Empty,
}

/// How a transcription runs.
#[derive(Default)]
pub struct TranscribeOptions<'a> {
    /// A live meeting chunk: sent whole when it holds speech, not cut into its speech spans.
    pub whole: bool,
    pub cancel: Option<&'a CancelToken>,
    /// Called before each part (long audio is sent in parts).
    pub on_progress: Option<&'a (dyn Fn(TranscriptionProgress) + Send + Sync)>,
}

/// A run's result, and the audio sent to the engine in seconds (all of it, or the parts before a failure or cancel;
/// skipped silence isn't sent).
#[derive(Debug)]
pub struct Transcribed {
    pub result: Result<TranscriptResult>,
    pub audio_seconds: f64,
}

/// One transcription unit: speech samples with their offset on the recording clock.
struct Chunk<'a> {
    samples: &'a [f32],
    start_second: f64,
    /// The speech in it follows a long pause.
    starts_paragraph: bool,
}

fn shift_segments(spans: &[TranscriptSegment], by: f64) -> Vec<TranscriptSegment> {
    spans
        .iter()
        .map(|s| TranscriptSegment {
            start_second: s.start_second + by,
            end_second: s.end_second + by,
            ..s.clone()
        })
        .collect()
}

/// A part's segments shifted to the recording's clock; a part without segments becomes one.
fn place_segments(result: &TranscriptResult, text: &str, start_second: f64, end_second: f64) -> Vec<TranscriptSegment> {
    if result.segments.is_empty() {
        return vec![TranscriptSegment::new(text, start_second, end_second)];
    }
    shift_segments(&result.segments, start_second)
}

/// Strips the leading "." Whisper-style engines emit for pre-roll silence.
fn clean_text(text: &str) -> String {
    text.trim().trim_start_matches('.').trim().to_string()
}

/// Speech spans → chunks: merge short pauses, extend stubs to a minimum length, split what the engine can't take.
fn split_into_chunks<'a>(spans: &[SpeechSpan], samples: &'a [f32], rule: PartRule) -> Vec<Chunk<'a>> {
    let merge_gap = (rule.merge_gap_ms * RATE / 1000) as i64;
    let min_range = MIN_RANGE_MS * RATE / 1000;
    let len = samples.len() as i64;

    let mut sorted: Vec<(i64, i64)> = spans
        .iter()
        .map(|s| (s.start_sample.max(0), s.end_sample.min(len)))
        .filter(|(start, end)| end > start)
        .collect();
    sorted.sort_by_key(|(start, _)| *start);

    let mut merged: Vec<(i64, i64)> = Vec::new();
    for (start, end) in sorted {
        match merged.last_mut() {
            Some(last) if start - last.1 <= merge_gap => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }

    let mut chunks = Vec::new();
    for (index, &(start, end)) in merged.iter().enumerate() {
        let (mut start, mut end) = (start as usize, end as usize);
        // A stub grows into the pause around it, never into its neighbours' speech.
        let previous_end = index.checked_sub(1).map_or(0, |i| merged[i].1 as usize);
        let next_start = merged.get(index + 1).map_or(samples.len(), |next| next.0 as usize);
        if end - start < min_range {
            let pad = (min_range - (end - start)).div_ceil(2);
            start = start.saturating_sub(pad).max(previous_end);
            end = (end + pad).min(next_start);
        }
        // Measured between the speech itself, before a stub took some of the pause.
        let paused = merged[index].0 as usize - previous_end >= PARAGRAPH_PAUSE_MS * RATE / 1000;
        for window in cut_windows(&samples[start..end], rule.max_samples()) {
            chunks.push(Chunk {
                samples: &samples[start + window.start..start + window.end],
                start_second: (start + window.start) as f64 / RATE as f64,
                starts_paragraph: paused && window.start == 0,
            });
        }
    }
    chunks
}

/// Only speech reaches the model; a detector failure sends all the audio. A whole chunk goes as it is when it holds any
/// speech, and not at all when it holds none.
async fn find_speech_chunks<'a, R: SpeechRunner>(
    runner: &R,
    samples: &'a [f32],
    rule: PartRule,
    whole: bool,
) -> Vec<Chunk<'a>> {
    match runner.find_speech(samples).await {
        Ok(spans) if whole => {
            if spans.is_empty() {
                Vec::new()
            } else {
                vec![Chunk {
                    samples,
                    start_second: 0.0,
                    starts_paragraph: false,
                }]
            }
        }
        Ok(spans) => split_into_chunks(&spans, samples, rule),
        Err(error) => {
            tracing::error!("speech detection failed, transcribing the full audio: {error}");
            cut_windows(samples, rule.max_samples())
                .into_iter()
                .map(|window| Chunk {
                    start_second: window.start as f64 / RATE as f64,
                    samples: &samples[window],
                    starts_paragraph: false,
                })
                .collect()
        }
    }
}

/// Sends the parts in order and joins them into one result. What was sent is counted however the run ends, so a part
/// that failed or a cancel never hides the parts already sent.
async fn transcribe_chunks<R: SpeechRunner>(
    runner: &R,
    chunks: &[Chunk<'_>],
    options: &TranscribeOptions<'_>,
    audio_seconds: &mut f64,
) -> Result<TranscriptResult> {
    let mut text = String::new();
    let mut spoken_parts = 0;
    let mut starts_paragraph = false;
    let mut segments: Vec<TranscriptSegment> = Vec::new();
    let mut words: Vec<TranscriptSegment> = Vec::new();
    let mut engine_timed = false;

    for (index, chunk) in chunks.iter().enumerate() {
        if options.cancel.is_some_and(CancelToken::is_cancelled) {
            return Err(Error::Cancelled);
        }
        if let Some(on_progress) = options.on_progress {
            on_progress(TranscriptionProgress {
                current: index + 1,
                total: chunks.len(),
            });
        }
        let wav = encode_wav(chunk.samples)?;
        let part = runner.transcribe_part(wav);
        let result = match options.cancel {
            Some(cancel) => cancel.run(part).await?,
            None => part.await?,
        };
        let seconds = chunk.samples.len() as f64 / RATE as f64;
        *audio_seconds += seconds;
        // A part with no words passes its pause on to the next.
        starts_paragraph |= chunk.starts_paragraph;
        let cleaned = clean_text(&result.text);
        if cleaned.is_empty() {
            continue;
        }
        engine_timed |= !result.segments.is_empty();
        segments.extend(place_segments(
            &result,
            &cleaned,
            chunk.start_second,
            chunk.start_second + seconds,
        ));
        words.extend(shift_segments(&result.words, chunk.start_second));
        if !text.is_empty() {
            text.push_str(if starts_paragraph { "\n\n" } else { " " });
        }
        text.push_str(&cleaned);
        starts_paragraph = false;
        spoken_parts += 1;
    }

    // Timestamps when the engine gave them or the audio was split; one untimed part stays plain text.
    let timed = engine_timed || spoken_parts > 1;
    Ok(TranscriptResult {
        text,
        segments: if timed { segments } else { Vec::new() },
        words,
    })
}

/// 16 kHz mono samples → one result on their clock, through `runner`'s engine.
pub async fn transcribe_samples<R: SpeechRunner>(
    runner: &R,
    samples: &[f32],
    options: &TranscribeOptions<'_>,
) -> Transcribed {
    let chunks = find_speech_chunks(runner, samples, runner.part_rule(), options.whole).await;
    let mut audio_seconds = 0.0;
    if chunks.is_empty() {
        return Transcribed {
            result: Ok(TranscriptResult::default()),
            audio_seconds,
        };
    }
    let result = transcribe_chunks(runner, &chunks, options, &mut audio_seconds).await;
    Transcribed { result, audio_seconds }
}

/// A whole recording must hold real audio; a live chunk may be short (the tail at Stop): only the size limit applies.
fn check_audio_size(bytes: usize, silence: Silence) -> Result<()> {
    if bytes > MAX_SIZE_BYTES {
        return Err(Error::InvalidInput(format!(
            "Recording is too large ({:.2}MB). Limit is {MAX_SIZE_MB}MB.",
            bytes as f64 / (1024.0 * 1024.0)
        )));
    }
    if silence == Silence::Empty {
        return Ok(());
    }
    if bytes <= WAV_HEADER_BYTES {
        return Err(Error::InvalidInput(
            "Recording contains no audio data — the file is empty. This usually means audio capture failed silently. \
             Please check your audio permissions in System Settings → Privacy & Security → Screen & System Audio \
             Recording and try again."
                .into(),
        ));
    }
    if bytes < MIN_AUDIO_BYTES {
        return Err(Error::InvalidInput(format!(
            "Recording is too short to process ({bytes} bytes). Please ensure audio is being captured before stopping."
        )));
    }
    Ok(())
}

/// Records what was sent (however the run ended) and applies what silence means.
async fn finish_run<R: SpeechRunner>(
    runner: &R,
    store: &Store,
    session_id: Option<&str>,
    silence: Silence,
    transcribed: Transcribed,
) -> Result<TranscriptResult> {
    if transcribed.audio_seconds > 0.0 {
        runner
            .record_usage(store, session_id.map(str::to_string), transcribed.audio_seconds)
            .await;
    }
    let result = transcribed.result?;
    // No speech in a whole recording is an error, so the summary can't invent a meeting from silence.
    if silence == Silence::Error && result.text.trim().is_empty() {
        return Err(Error::InvalidInput(NO_SPEECH.into()));
    }
    Ok(result)
}

/// The one way an audio file becomes text: checks its size, transcribes it and records usage against `session_id` (a
/// meeting or dictation). `kind` names the audio's type for an error.
pub async fn run_transcription<R: SpeechRunner>(
    runner: &R,
    store: &Store,
    audio: &[u8],
    kind: &str,
    session_id: Option<&str>,
    silence: Silence,
    options: &TranscribeOptions<'_>,
) -> Result<TranscriptResult> {
    check_audio_size(audio.len(), silence)?;
    let samples = read_mono_samples(audio, kind)?;
    let transcribed = transcribe_samples(runner, &samples, options).await;
    finish_run(runner, store, session_id, silence, transcribed).await
}

/// The same for audio already in 16 kHz mono samples (a live chunk, a dictation's clip).
pub async fn run_sample_transcription<R: SpeechRunner>(
    runner: &R,
    store: &Store,
    samples: &[f32],
    session_id: Option<&str>,
    silence: Silence,
    options: &TranscribeOptions<'_>,
) -> Result<TranscriptResult> {
    check_audio_size(WAV_HEADER_BYTES + samples.len() * 2, silence)?;
    let transcribed = transcribe_samples(runner, samples, options).await;
    finish_run(runner, store, session_id, silence, transcribed).await
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use parking_lot::Mutex;

    use super::*;
    use crate::transcription::types::SpeechSelection;

    /// A stand-in engine: the spans it detects, and each part's answer in turn (the last repeats).
    pub(crate) struct FakeRunner {
        pub selection: SpeechSelection,
        pub spans: Result<Vec<SpeechSpan>, String>,
        pub answers: Mutex<Vec<Result<TranscriptResult, String>>>,
        pub parts: Mutex<Vec<usize>>,
        pub usage: Mutex<Vec<(Option<String>, f64)>>,
        pub detects: AtomicUsize,
    }

    impl FakeRunner {
        pub(crate) fn new(
            spans: Result<Vec<SpeechSpan>, String>,
            answers: Vec<Result<TranscriptResult, String>>,
        ) -> Self {
            Self {
                selection: SpeechSelection::new("hex", "test-model"),
                spans,
                answers: Mutex::new(answers),
                parts: Mutex::new(Vec::new()),
                usage: Mutex::new(Vec::new()),
                detects: AtomicUsize::new(0),
            }
        }
    }

    impl SpeechRunner for FakeRunner {
        fn selection(&self) -> &SpeechSelection {
            &self.selection
        }

        fn part_rule(&self) -> PartRule {
            PartRule::of_one_language(900)
        }

        async fn find_speech(&self, _samples: &[f32]) -> Result<Vec<SpeechSpan>> {
            self.detects.fetch_add(1, Ordering::SeqCst);
            self.spans
                .as_ref()
                .map(|spans| {
                    spans
                        .iter()
                        .map(|s| SpeechSpan {
                            start_sample: s.start_sample,
                            end_sample: s.end_sample,
                        })
                        .collect()
                })
                .map_err(|e| Error::Internal(e.clone()))
        }

        async fn transcribe_part(&self, wav: Vec<u8>) -> Result<TranscriptResult> {
            self.parts.lock().push(wav.len());
            let mut answers = self.answers.lock();
            let answer = if answers.len() > 1 {
                answers.remove(0)
            } else {
                answers[0].clone()
            };
            answer.map_err(Error::Network)
        }

        async fn record_usage(&self, _store: &Store, session_id: Option<String>, audio_seconds: f64) {
            self.usage.lock().push((session_id, audio_seconds));
        }
    }

    pub(crate) fn text(text: &str) -> Result<TranscriptResult, String> {
        Ok(TranscriptResult::from_text(text))
    }

    /// 1 s of loud sine (speech stand-in), then digital silence.
    fn mixed_audio(seconds: usize) -> Vec<f32> {
        let mut samples = vec![0.0; RATE * seconds];
        for (i, sample) in samples.iter_mut().take(RATE).enumerate() {
            *sample = 0.3 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / RATE as f32).sin();
        }
        samples
    }

    fn span(start: usize, end: usize) -> SpeechSpan {
        SpeechSpan {
            start_sample: start as i64,
            end_sample: end as i64,
        }
    }

    #[tokio::test]
    async fn never_calls_the_engine_and_returns_empty_when_no_speech_is_found() {
        let runner = FakeRunner::new(Ok(vec![]), vec![text("hello")]);
        let out = transcribe_samples(&runner, &mixed_audio(3), &TranscribeOptions::default()).await;
        assert_eq!(runner.detects.load(Ordering::SeqCst), 1);
        assert!(runner.parts.lock().is_empty());
        assert_eq!(out.result.unwrap(), TranscriptResult::default());
    }

    #[tokio::test]
    async fn transcribes_only_speech_ranges_with_recording_clock_offsets() {
        let timed = TranscriptResult {
            text: "hi".into(),
            segments: vec![TranscriptSegment::new("hi", 0.0, 0.5)],
            words: vec![],
        };
        // Speech covers 1..2 s of 3 s; ranges under the 1.5 s minimum extend symmetrically to 0.75..2.25 s.
        let runner = FakeRunner::new(Ok(vec![span(RATE, RATE * 2)]), vec![Ok(timed)]);
        let out = transcribe_samples(&runner, &mixed_audio(3), &TranscribeOptions::default()).await;
        assert_eq!(*runner.parts.lock(), vec![44 + (RATE * 3 / 2) * 2]);
        assert_eq!(
            out.result.unwrap().segments,
            vec![TranscriptSegment::new("hi", 0.75, 1.25)]
        );
    }

    #[tokio::test]
    async fn falls_back_to_the_full_audio_when_speech_detection_fails() {
        let runner = FakeRunner::new(Err("no model".into()), vec![text("hello")]);
        let out = transcribe_samples(&runner, &mixed_audio(3), &TranscribeOptions::default()).await;
        assert_eq!(runner.parts.lock().len(), 1);
        assert_eq!(out.result.unwrap().text, "hello");
    }

    /// Two speech ranges further apart than the merge gap: two parts.
    fn two_ranges() -> Vec<SpeechSpan> {
        vec![span(0, RATE * 2), span(RATE * 6, RATE * 8)]
    }

    #[test]
    fn mixed_languages_are_cut_at_short_pauses_without_repeating_speech() {
        let samples = vec![0.0; RATE * 60];
        // A 0.6 s pause, then a 0.2 s word 0.6 s after that.
        let spans = [
            span(0, RATE * 2),
            span(RATE * 26 / 10, RATE * 28 / 10),
            span(RATE * 34 / 10, RATE * 50),
        ];
        let parts = |rule| {
            split_into_chunks(&spans, &samples, rule)
                .iter()
                .map(|c| ((c.start_second * 10.0).round() as usize, c.samples.len() * 10 / RATE))
                .collect::<Vec<_>>()
        };
        assert_eq!(parts(PartRule::of_one_language(900)), [(0, 500)]);
        let mixed = parts(PartRule::MIXED_LANGUAGES);
        assert_eq!(
            mixed[..2],
            [(0, 20), (20, 14)],
            "the word grows only into the pauses beside it"
        );
        assert!(mixed[2..].iter().all(|(_, tenths)| *tenths <= 300));
    }

    #[tokio::test]
    async fn counts_the_audio_sent_across_parts() {
        let runner = FakeRunner::new(Ok(two_ranges()), vec![text("hi")]);
        let out = transcribe_samples(&runner, &mixed_audio(8), &TranscribeOptions::default()).await;
        assert_eq!(runner.parts.lock().len(), 2);
        assert_eq!(out.audio_seconds, 4.0);
        let result = out.result.unwrap();
        assert_eq!(result.text, "hi\n\nhi");
        assert_eq!(result.segments.len(), 2, "split audio is timed");
    }

    #[tokio::test]
    async fn still_counts_the_parts_sent_before_one_fails() {
        let runner = FakeRunner::new(Ok(two_ranges()), vec![text("hi"), Err("429".into())]);
        let out = transcribe_samples(&runner, &mixed_audio(8), &TranscribeOptions::default()).await;
        assert_eq!(out.result.unwrap_err().to_string(), "network: 429");
        assert_eq!(out.audio_seconds, 2.0);
    }

    #[tokio::test]
    async fn a_whole_chunk_goes_as_it_is_when_it_holds_speech() {
        let runner = FakeRunner::new(Ok(vec![span(100, 200)]), vec![text("whole")]);
        let options = TranscribeOptions {
            whole: true,
            ..Default::default()
        };
        let out = transcribe_samples(&runner, &mixed_audio(3), &options).await;
        assert_eq!(*runner.parts.lock(), vec![44 + RATE * 3 * 2]);
        assert_eq!(
            out.result.unwrap().segments,
            vec![],
            "one untimed part stays plain text"
        );
    }

    #[tokio::test]
    async fn a_cancelled_run_sends_nothing_more() {
        let runner = FakeRunner::new(Ok(two_ranges()), vec![text("hi")]);
        let cancel = CancelToken::new();
        cancel.cancel();
        let options = TranscribeOptions {
            cancel: Some(&cancel),
            ..Default::default()
        };
        let out = transcribe_samples(&runner, &mixed_audio(8), &options).await;
        assert!(matches!(out.result, Err(Error::Cancelled)));
        assert!(runner.parts.lock().is_empty());
    }

    #[test]
    fn the_leading_dots_of_pre_roll_silence_go() {
        assert_eq!(clean_text("  .. hello "), "hello");
        assert_eq!(clean_text("..."), "");
    }

    #[tokio::test]
    async fn a_whole_recording_without_speech_is_an_error_and_usage_is_recorded_only_when_audio_was_sent() {
        let store = crate::search::testing::open_test_store();
        let runner = FakeRunner::new(Ok(vec![span(0, RATE)]), vec![text("  \n\n  ")]);
        let error = run_sample_transcription(
            &runner,
            &store,
            &mixed_audio(2),
            Some("mtg-1"),
            Silence::Error,
            &TranscribeOptions::default(),
        )
        .await
        .unwrap_err();
        assert!(error.to_string().contains("No speech detected"));
        assert_eq!(*runner.usage.lock(), vec![(Some("mtg-1".to_string()), 1.25)]);

        let silent = FakeRunner::new(Ok(vec![]), vec![text("hello")]);
        let result = run_sample_transcription(
            &silent,
            &store,
            &mixed_audio(2),
            None,
            Silence::Empty,
            &TranscribeOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(result.text, "");
        assert!(silent.usage.lock().is_empty());
    }

    #[test]
    fn a_whole_recording_must_hold_real_audio() {
        assert!(check_audio_size(44, Silence::Error).is_err());
        assert!(
            check_audio_size(1_000, Silence::Error)
                .unwrap_err()
                .to_string()
                .contains("too short")
        );
        assert!(check_audio_size(1_000, Silence::Empty).is_ok());
        assert!(check_audio_size(MAX_SIZE_BYTES + 1, Silence::Empty).is_err());
    }
}
