//! A meeting's transcribe step: run under the meetings store's guard, its transcript saved.

use std::path::Path;

use serde::Serialize;

use super::adapters::SpeechRunner;
use super::describe_error;
use super::echo::make_live_transcript_result;
use super::format::make_stored_transcript;
use super::meeting_live::{FinishedDraft, MeetingLive};
use super::output_check::{cut_loops, find_fault};
use super::pipeline::{CancelToken, NO_SPEECH, Silence, TranscribeOptions, run_transcription};
use super::speakers::label_speakers;
use super::track::LiveEntry;
use super::types::{StoredSegment, TranscriptResult, TranscriptSegment, TranscriptionProgress};
use crate::events::Event;
use crate::library::assets::build_recording_path;
use crate::meetings::records::{MeetingDetail, MeetingStatus, TranscriptRow, find_meeting};
use crate::meetings::steps::{Step, StepEnd};
use crate::meetings::transcripts::TranscriptSaveInput;
use crate::meetings::{self, MeetingId};
use crate::store::Store;
use crate::{Error, Result};

/// Import types by file extension, for a recording's error message.
const AUDIO_TYPES: &[(&str, &str)] = &[
    ("wav", "audio/wav"),
    ("mp3", "audio/mpeg"),
    ("m4a", "audio/mp4"),
    ("webm", "audio/webm"),
    ("ogg", "audio/ogg"),
    ("flac", "audio/flac"),
];

/// Where the transcript comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranscribeFrom {
    /// The recording file (Transcribe, Retry, Redo, or after Stop without an in-call transcript).
    Recording,
    /// Just after Stop: the in-call transcript finishes its last chunks and, when nothing was lost, is the transcript.
    AfterRecording,
    /// Save for later: a whole in-call transcript is kept and nothing is transcribed again.
    KeepForLater,
}

/// How the step ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum StepOutcome {
    /// The transcript is saved; the summary can follow.
    Done,
    /// Another run has this meeting's step; nothing was touched.
    Refused,
    /// Stopped; the meeting waits for Transcribe again.
    Cancelled,
    /// Recorded on the meeting at `transcribe`, with its reason.
    Failed { error: String },
}

/// The step a meeting's status continues from; None when there is nothing to run.
pub fn find_next_step(status: &MeetingStatus) -> Option<Step> {
    match status.status.as_str() {
        "captured" | "transcribing" | "ready" => Some(Step::Transcribe),
        "transcribed" | "summarizing" => Some(Step::Summarize),
        "failed" => match status.failed_step.as_deref() {
            Some("record") => None,
            Some("summarize") => Some(Step::Summarize),
            _ => Some(Step::Transcribe),
        },
        _ => None,
    }
}

/// The step a meeting waits for (Transcribe, Summarize, Retry); none once ready, though Run there still re-transcribes.
pub fn find_waiting_step(status: &MeetingStatus) -> Option<Step> {
    if status.status == "ready" {
        None
    } else {
        find_next_step(status)
    }
}

async fn get_meeting_or_fail(store: &Store, id: &MeetingId) -> Result<MeetingDetail> {
    let target = id.clone();
    store
        .read_blocking(move |conn| find_meeting(conn, &target))
        .await?
        .ok_or_else(|| Error::NotFound("This meeting no longer exists.".into()))
}

/// The recording's bytes and type.
async fn read_recording(app_data: &Path, meeting: &MeetingDetail) -> Result<(Vec<u8>, String)> {
    let Some(file_name) = meeting.recordings.first().map(|r| r.filename.clone()) else {
        return Err(Error::NotFound("This meeting has no recording to transcribe.".into()));
    };
    let path = app_data.join(build_recording_path(&file_name));
    let bytes = tokio::fs::read(&path).await.map_err(|error| {
        tracing::error!(path = %path.display(), "recording unreadable: {error}");
        Error::Io(std::io::Error::other(
            "Couldn't read this meeting's recording file. Try again.",
        ))
    })?;
    let extension = file_name.rsplit('.').next().unwrap_or("wav").to_lowercase();
    let kind = AUDIO_TYPES
        .iter()
        .find(|(ext, _)| *ext == extension)
        .map_or("audio/wav", |(_, kind)| kind);
    Ok((bytes, kind.to_string()))
}

/// The meeting's own labelled transcript segments, as stored.
pub(crate) fn read_stored_segments(meeting: &MeetingDetail) -> Vec<TranscriptSegment> {
    meeting.transcript.as_ref().map(read_row_segments).unwrap_or_default()
}

/// A transcript row's labelled segments, as stored.
pub(crate) fn read_row_segments(transcript: &TranscriptRow) -> Vec<TranscriptSegment> {
    transcript.segments.as_deref().map(read_segments).unwrap_or_default()
}

/// Stored segments read back; none when they can't be.
fn read_segments(json: &str) -> Vec<TranscriptSegment> {
    serde_json::from_str::<Vec<StoredSegment>>(json)
        .map(|segments| segments.into_iter().map(TranscriptSegment::from).collect())
        .unwrap_or_default()
}

/// Who spoke when, for labelling a new transcript: as the recording's own audio showed it, else as its transcript says.
fn find_speaker_reference(meeting: &MeetingDetail) -> Vec<TranscriptSegment> {
    match meeting.spoken.as_deref().map(read_segments) {
        Some(spoken) if !spoken.is_empty() => spoken,
        _ => read_stored_segments(meeting),
    }
}

/// Finishes the in-call transcript and saves who spoke when, so labels outlast this run of the app.
pub async fn finish_live(
    store: &Store,
    live: &MeetingLive,
    id: &MeetingId,
    cancel: Option<&CancelToken>,
) -> Result<Option<FinishedDraft>> {
    let Some(draft) = live.finish_live_transcript(id.as_str(), cancel).await else {
        return Ok(None);
    };
    let heard: Vec<LiveEntry> = draft.entries.iter().chain(&draft.spoken).cloned().collect();
    let spoken: Vec<StoredSegment> = make_live_transcript_result(&heard)
        .segments
        .iter()
        .map(|segment| StoredSegment {
            text: String::new(),
            ..StoredSegment::from(segment)
        })
        .collect();
    if !spoken.is_empty() {
        meetings::save_spoken(store, id.clone(), serde_json::to_string(&spoken)?).await?;
    }
    Ok(Some(draft))
}

/// Saves a transcript (the meeting moves to `transcribed`), its segments as the column keeps them.
async fn save_meeting_transcript<R: SpeechRunner>(
    store: &Store,
    runner: &R,
    id: &MeetingId,
    result: &TranscriptResult,
) -> Result<()> {
    meetings::save_transcript(
        store,
        TranscriptSaveInput {
            meeting_id: id.clone(),
            transcript: make_stored_transcript(result, Some(runner.selection().key()))?,
        },
    )
    .await
}

/// Transcribes the recording and saves the transcript, its lines labelled by who spoke.
async fn transcribe_recording<R: SpeechRunner>(
    store: &Store,
    runner: &R,
    id: &MeetingId,
    cancel: &CancelToken,
) -> Result<()> {
    let meeting = get_meeting_or_fail(store, id).await?;
    let reference = find_speaker_reference(&meeting);
    let (audio, kind) = read_recording(&store.paths().app_data, &meeting).await?;
    let events = store.events().clone();
    let meeting_id = id.to_string();
    let on_progress = move |part: TranscriptionProgress| {
        events.send_event(Event::TranscriptionProgressed {
            meeting_id: meeting_id.clone(),
            current: part.current as u64,
            total: part.total as u64,
        });
    };
    let options = TranscribeOptions {
        whole: false,
        cancel: Some(cancel),
        on_progress: Some(&on_progress),
    };
    let result = run_transcription(
        runner,
        store,
        &audio,
        &kind,
        Some(id.as_str()),
        Silence::Error,
        &options,
    )
    .await?;
    save_meeting_transcript(store, runner, id, &label_speakers(result, &reference)).await
}

async fn run_work<R: SpeechRunner>(
    store: &Store,
    runner: &R,
    live: &MeetingLive,
    id: &MeetingId,
    from: TranscribeFrom,
    cancel: &CancelToken,
) -> Result<()> {
    match from {
        TranscribeFrom::Recording => {
            // A recording without live text just stopped: who spoke is noted to its end.
            finish_live(store, live, id, Some(cancel)).await?;
            transcribe_recording(store, runner, id, cancel).await
        }
        TranscribeFrom::AfterRecording => {
            let draft = finish_live(store, live, id, Some(cancel)).await?;
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            match draft {
                Some(draft) if draft.complete => {
                    if draft.entries.is_empty() {
                        return Err(Error::InvalidInput(NO_SPEECH.into()));
                    }
                    let result = make_live_transcript_result(&draft.entries);
                    // A stream's words are checked only now: faulty ones are heard again from the recording.
                    if find_fault(&result, 0.0, runner.list_spoken_languages()).is_some() {
                        return transcribe_recording(store, runner, id, cancel).await;
                    }
                    save_meeting_transcript(store, runner, id, &result).await
                }
                _ => transcribe_recording(store, runner, id, cancel).await,
            }
        }
        TranscribeFrom::KeepForLater => {
            let draft = finish_live(store, live, id, Some(cancel)).await?;
            match draft {
                Some(draft) if draft.complete && !draft.entries.is_empty() => {
                    let result = cut_loops(make_live_transcript_result(&draft.entries));
                    save_meeting_transcript(store, runner, id, &result).await
                }
                // no whole transcript to keep: the step ends as cancelled, and the meeting waits for Transcribe
                _ => {
                    cancel.cancel();
                    Err(Error::Cancelled)
                }
            }
        }
    }
}

/// Records how the step ended; a store that can't be written is logged (the meeting resumes at the next launch).
async fn end_transcribe_step(store: &Store, id: &MeetingId, end: StepEnd) {
    if let Err(error) = meetings::end_step(store, id.clone(), Step::Transcribe, end).await {
        tracing::error!(%id, "ending the transcribe step failed: {error}");
    }
}

/// Runs a meeting's transcribe step with `runner`'s speech model: begun under the store's guard, its transcript saved.
pub async fn transcribe_meeting<R: SpeechRunner>(
    store: &Store,
    runner: &R,
    live: &MeetingLive,
    id: &MeetingId,
    from: TranscribeFrom,
    cancel: &CancelToken,
) -> Result<StepOutcome> {
    if !meetings::begin_step(store, id.clone(), Step::Transcribe).await? {
        return Ok(StepOutcome::Refused);
    }
    match run_work(store, runner, live, id, from, cancel).await {
        Ok(()) => {
            end_transcribe_step(store, id, StepEnd::Done).await;
            Ok(StepOutcome::Done)
        }
        Err(_) if cancel.is_cancelled() => {
            end_transcribe_step(store, id, StepEnd::Cancelled).await;
            Ok(StepOutcome::Cancelled)
        }
        Err(error) => {
            let mut message = describe_error(&error);
            if message.is_empty() {
                message = "Something went wrong".into();
            }
            tracing::error!(%id, "transcribe step failed: {error}");
            let needs_setup = error.recovery().is_some_and(|recovery| recovery.is_setup());
            end_transcribe_step(
                store,
                id,
                StepEnd::Failed {
                    error: message.clone(),
                    needs_setup,
                },
            )
            .await;
            Ok(StepOutcome::Failed { error: message })
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;
    use crate::events::Events;
    use crate::meetings::records::{MeetingCreateInput, NewTranscript, get_meeting};
    use crate::recording::MeetingSource;
    use crate::search::testing::open_test_store_at;
    use crate::transcription::audio::encode_wav;
    use crate::transcription::pipeline::tests::{FakeRunner, text};
    use crate::transcription::vad::SpeechSpan;

    struct Fixture {
        store: Store,
        _dir: tempfile::TempDir,
        id: MeetingId,
    }

    /// A captured meeting with 3 s of recording.
    async fn captured_meeting() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let store = open_test_store_at(dir.path().to_path_buf());
        let id = MeetingId::new_random();
        meetings::create_meeting(
            &store,
            MeetingCreateInput {
                id: id.clone(),
                title: "Recording".into(),
                status: "captured".into(),
                input_source: Some("microphone".into()),
                recording_filename: Some("m1.wav".into()),
                calendar_event_id: None,
                calendar_meta: None,
                created_at: None,
                transcript: None,
            },
        )
        .await
        .unwrap();
        std::fs::create_dir_all(dir.path().join("assets")).unwrap();
        let mut file = std::fs::File::create(dir.path().join("assets/m1.wav")).unwrap();
        file.write_all(&encode_wav(&vec![0.1; 16_000 * 3]).unwrap()).unwrap();
        Fixture { store, _dir: dir, id }
    }

    fn speech_everywhere() -> Result<Vec<SpeechSpan>, String> {
        Ok(vec![SpeechSpan {
            start_sample: 0,
            end_sample: 48_000,
        }])
    }

    fn stored(fixture: &Fixture) -> MeetingDetail {
        fixture.store.write_now(|conn| get_meeting(conn, &fixture.id)).unwrap()
    }

    #[tokio::test]
    async fn takes_a_captured_recording_to_transcribed_naming_its_model() {
        let fixture = captured_meeting().await;
        let runner = FakeRunner::new(speech_everywhere(), vec![text("hello")]);
        let live = MeetingLive::new(Events::new());
        let outcome = transcribe_meeting(
            &fixture.store,
            &runner,
            &live,
            &fixture.id,
            TranscribeFrom::Recording,
            &CancelToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(outcome, StepOutcome::Done);
        let meeting = stored(&fixture);
        assert_eq!(meeting.status.status, "transcribed");
        let transcript = meeting.transcript.unwrap();
        assert_eq!(transcript.text, "hello");
        assert_eq!(transcript.model.as_deref(), Some("hex::test-model"));
        assert_eq!(runner.usage.lock().len(), 1, "the audio sent is a usage row");
    }

    #[tokio::test]
    async fn re_transcribing_without_a_draft_keeps_the_speakers_of_the_meetings_own_transcript() {
        let fixture = captured_meeting().await;
        let old = serde_json::json!([{ "text": "old", "startSecond": 0.0, "endSecond": 3.0, "speaker": "Others" }]);
        meetings::save_transcript(
            &fixture.store,
            TranscriptSaveInput {
                meeting_id: fixture.id.clone(),
                transcript: NewTranscript {
                    text: "old".into(),
                    language: None,
                    model: None,
                    segments: Some(old.to_string()),
                },
            },
        )
        .await
        .unwrap();
        let timed = TranscriptResult {
            text: "Friday works.".into(),
            segments: vec![TranscriptSegment::new("Friday works.", 0.5, 2.5)],
            words: vec![],
        };
        let runner = FakeRunner::new(speech_everywhere(), vec![Ok(timed)]);
        let live = MeetingLive::new(Events::new());
        transcribe_meeting(
            &fixture.store,
            &runner,
            &live,
            &fixture.id,
            TranscribeFrom::Recording,
            &CancelToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(
            stored(&fixture).transcript.unwrap().text,
            "[00:00] Others: Friday works."
        );
    }

    #[tokio::test]
    async fn records_a_speech_failure_at_transcribe_with_nothing_saved() {
        let fixture = captured_meeting().await;
        let runner = FakeRunner::new(speech_everywhere(), vec![Err("Hex isn't running.".into())]);
        let live = MeetingLive::new(Events::new());
        let outcome = transcribe_meeting(
            &fixture.store,
            &runner,
            &live,
            &fixture.id,
            TranscribeFrom::Recording,
            &CancelToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(
            outcome,
            StepOutcome::Failed {
                error: "Hex isn't running.".into()
            }
        );
        let meeting = stored(&fixture);
        assert!(meeting.transcript.is_none());
        assert_eq!(
            meeting.status,
            MeetingStatus::failed("transcribe", "Hex isn't running.")
        );
    }

    #[tokio::test]
    async fn cancel_puts_the_meeting_back_to_waiting() {
        let fixture = captured_meeting().await;
        let runner = FakeRunner::new(speech_everywhere(), vec![text("hello")]);
        let live = MeetingLive::new(Events::new());
        let cancel = CancelToken::new();
        cancel.cancel();
        let outcome = transcribe_meeting(
            &fixture.store,
            &runner,
            &live,
            &fixture.id,
            TranscribeFrom::Recording,
            &cancel,
        )
        .await
        .unwrap();
        assert_eq!(outcome, StepOutcome::Cancelled);
        assert_eq!(stored(&fixture).status.status, "captured");
    }

    fn live_with_draft(entries: Vec<(MeetingSource, f64, f64, &str)>, id: &str) -> MeetingLive {
        let live = MeetingLive::new(Events::new());
        let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
        let texts = entries.iter().map(|(_, _, _, t)| t.to_string()).collect();
        let transcriber = std::sync::Arc::new(DraftTranscriber(parking_lot::Mutex::new(texts)));
        live.start_live_transcript(id, transcriber, receiver, false);
        for (seq, (source, start, end, _)) in entries.into_iter().enumerate() {
            sender
                .send(crate::recording::LiveChunk {
                    source,
                    start_ms: start as u64,
                    end_ms: end as u64,
                    overlap_ms: 0,
                    tail_ms: 0,
                    samples: vec![0.0; 4],
                    seq: if source == MeetingSource::Microphone {
                        seq as u64
                    } else {
                        0
                    },
                })
                .unwrap();
        }
        live
    }

    /// Answers each live chunk with the next text.
    struct DraftTranscriber(parking_lot::Mutex<std::collections::VecDeque<String>>);

    impl crate::transcription::meeting_live::ChunkTranscriber for DraftTranscriber {
        fn goes_live(&self) -> bool {
            true
        }

        fn find_speech(&self, _samples: Vec<f32>) -> futures::future::BoxFuture<'static, Result<Vec<SpeechSpan>>> {
            Box::pin(async { Ok(Vec::new()) })
        }

        fn transcribe_chunk(
            &self,
            _samples: Vec<f32>,
            _meeting_id: String,
            _cancel: CancelToken,
        ) -> futures::future::BoxFuture<'static, Result<TranscriptResult>> {
            let text = self.0.lock().pop_front().unwrap_or_default();
            Box::pin(async move { Ok(TranscriptResult::from_text(&text)) })
        }

        fn open_stream(
            &self,
            _session_of: crate::transcription::streaming::SessionOf,
        ) -> futures::future::BoxFuture<'static, Result<std::sync::Arc<dyn crate::transcription::streaming::LiveStream>>>
        {
            Box::pin(async { Err(Error::InvalidInput("no stream".into())) })
        }

        fn try_streams(
            &self,
            _count: usize,
            _session_of: crate::transcription::streaming::SessionOf,
        ) -> futures::future::BoxFuture<
            'static,
            Option<Vec<std::sync::Arc<dyn crate::transcription::streaming::LiveStream>>>,
        > {
            Box::pin(async { None })
        }
    }

    #[tokio::test]
    async fn after_stop_a_whole_in_call_transcript_is_the_meetings_transcript() {
        let fixture = captured_meeting().await;
        let runner = FakeRunner::new(speech_everywhere(), vec![text("never")]);
        let live = live_with_draft(
            vec![
                (MeetingSource::Microphone, 0.0, 3_000.0, "We ship Friday?"),
                (MeetingSource::System, 3_000.0, 6_000.0, "Friday works."),
            ],
            fixture.id.as_str(),
        );
        // the recording stopped: its channel is closed once the sender above is dropped
        let outcome = transcribe_meeting(
            &fixture.store,
            &runner,
            &live,
            &fixture.id,
            TranscribeFrom::AfterRecording,
            &CancelToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(outcome, StepOutcome::Done);
        assert!(runner.parts.lock().is_empty(), "nothing is transcribed again");
        assert_eq!(
            stored(&fixture).transcript.unwrap().text,
            "[00:00] You: We ship Friday?\n[00:03] Others: Friday works."
        );
    }

    // A meeting transcribed after Roci was quit, or once another recording began, loses who spoke.
    #[tokio::test]
    async fn who_spoke_is_saved_at_stop_for_a_later_transcript() {
        let fixture = captured_meeting().await;
        let live = live_with_draft(
            vec![(MeetingSource::System, 0.0, 3_000.0, "Friday")],
            fixture.id.as_str(),
        );
        finish_live(&fixture.store, &live, &fixture.id, None).await.unwrap();
        let timed = TranscriptResult {
            text: "Friday works.".into(),
            segments: vec![TranscriptSegment::new("Friday works.", 0.5, 2.5)],
            words: vec![],
        };
        let runner = FakeRunner::new(speech_everywhere(), vec![Ok(timed)]);
        let relaunched = MeetingLive::new(Events::new());
        let from = TranscribeFrom::Recording;
        transcribe_meeting(
            &fixture.store,
            &runner,
            &relaunched,
            &fixture.id,
            from,
            &CancelToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(
            stored(&fixture).transcript.unwrap().text,
            "[00:00] Others: Friday works."
        );
    }

    // A stream stuck in a loop becomes the meeting's transcript, though the recording is there to hear again.
    #[tokio::test]
    async fn after_stop_a_looping_draft_is_heard_again_from_the_recording() {
        let fixture = captured_meeting().await;
        let runner = FakeRunner::new(speech_everywhere(), vec![text("We ship Friday.")]);
        let stuck = "it is good it is good it is good it is good";
        let live = live_with_draft(vec![(MeetingSource::System, 0.0, 3_000.0, stuck)], fixture.id.as_str());
        let from = TranscribeFrom::AfterRecording;
        transcribe_meeting(&fixture.store, &runner, &live, &fixture.id, from, &CancelToken::new())
            .await
            .unwrap();
        assert!(stored(&fixture).transcript.unwrap().text.contains("We ship Friday."));
    }

    #[tokio::test]
    async fn after_stop_a_whole_draft_with_no_words_is_no_speech() {
        let fixture = captured_meeting().await;
        let runner = FakeRunner::new(speech_everywhere(), vec![text("never")]);
        let live = live_with_draft(vec![], fixture.id.as_str());
        let outcome = transcribe_meeting(
            &fixture.store,
            &runner,
            &live,
            &fixture.id,
            TranscribeFrom::AfterRecording,
            &CancelToken::new(),
        )
        .await
        .unwrap();
        assert!(matches!(outcome, StepOutcome::Failed { .. }));
        assert!(runner.parts.lock().is_empty());
    }

    #[tokio::test]
    async fn after_stop_without_an_in_call_transcript_the_recording_is_transcribed() {
        let fixture = captured_meeting().await;
        let runner = FakeRunner::new(speech_everywhere(), vec![text("hello")]);
        let live = MeetingLive::new(Events::new());
        transcribe_meeting(
            &fixture.store,
            &runner,
            &live,
            &fixture.id,
            TranscribeFrom::AfterRecording,
            &CancelToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(runner.parts.lock().len(), 1);
        assert_eq!(stored(&fixture).transcript.unwrap().text, "hello");
    }

    #[tokio::test]
    async fn save_for_later_keeps_a_whole_draft_and_without_one_waits_for_transcribe() {
        let fixture = captured_meeting().await;
        let runner = FakeRunner::new(speech_everywhere(), vec![text("never")]);
        let live = live_with_draft(
            vec![(MeetingSource::Microphone, 0.0, 3_000.0, "Ship Friday.")],
            fixture.id.as_str(),
        );
        let outcome = transcribe_meeting(
            &fixture.store,
            &runner,
            &live,
            &fixture.id,
            TranscribeFrom::KeepForLater,
            &CancelToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(outcome, StepOutcome::Done);
        assert_eq!(stored(&fixture).transcript.unwrap().text, "[00:00] You: Ship Friday.");

        let fixture = captured_meeting().await;
        let live = MeetingLive::new(Events::new());
        let outcome = transcribe_meeting(
            &fixture.store,
            &runner,
            &live,
            &fixture.id,
            TranscribeFrom::KeepForLater,
            &CancelToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(outcome, StepOutcome::Cancelled);
        assert_eq!(stored(&fixture).status.status, "captured");
        assert!(runner.parts.lock().is_empty());
    }

    #[test]
    fn a_meeting_continues_from_its_status() {
        assert_eq!(find_next_step(&MeetingStatus::at("captured")), Some(Step::Transcribe));
        assert_eq!(find_next_step(&MeetingStatus::at("transcribed")), Some(Step::Summarize));
        assert_eq!(find_next_step(&MeetingStatus::failed("record", "no audio")), None);
        assert_eq!(
            find_next_step(&MeetingStatus::failed("summarize", "quota")),
            Some(Step::Summarize)
        );
        assert_eq!(find_next_step(&MeetingStatus::at("recording")), None);
        // What a meeting waits for: nothing once ready, though Run there re-transcribes.
        assert_eq!(find_waiting_step(&MeetingStatus::at("ready")), None);
        assert_eq!(
            find_waiting_step(&MeetingStatus::at("captured")),
            Some(Step::Transcribe)
        );
    }
}
