//! Recording: Record and Stop, with the in-call transcript fed from the recording's live audio, and what follows Stop.

use std::sync::Arc;

use roci_core::integrations::calendar::CalendarEvent;
use roci_core::meetings::MeetingId;
use roci_core::meetings::calendar_meta::{CalendarMeta, make_calendar_meta};
use roci_core::meetings::steps::Step;
use roci_core::recording::permissions::{
    PermissionKind, PermissionRow, PermissionState, find_missing_permission, get_permission_state, request_permission,
};
use roci_core::recording::{self, CaptureSource, MeetingSource, RecorderState, RecordingOptions, RecordingStart};
use roci_core::settings::general::{Transcribe, read_general};
use roci_core::settings::read_settings;
use roci_core::transcription::adapters::SpeechJob;
use roci_core::transcription::meeting::{TranscribeFrom, finish_live};
use roci_core::transcription::meeting_live::{ChunkTranscriber, JobTranscriber, LiveDraft};
use serde::Deserialize;

use crate::meetings::RunChoices;
use crate::{ApiResult, Backend};

#[cfg(test)]
pub(crate) use crate::testing::read_permission;
/// How a permission stands now, as Record and Dictate check it: the system's answer (a test's, in tests).
#[cfg(not(test))]
pub(crate) use roci_core::recording::permissions::get_permission_state as read_permission;

/// What Record needs.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RecordInput {
    /// None: Settings › General's capture source.
    pub source: Option<CaptureSource>,
    pub title: String,
    /// The calendar event it records, when there is one: its id and details are kept with the meeting.
    pub calendar_event: Option<CalendarEvent>,
}

fn list_sides(source: CaptureSource) -> &'static [MeetingSource] {
    match source {
        CaptureSource::System => &[MeetingSource::System],
        CaptureSource::Microphone => &[MeetingSource::Microphone],
        CaptureSource::SystemAndMicrophone => &[MeetingSource::Microphone, MeetingSource::System],
    }
}

/// What Record and Stop do, from Settings › General.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RecordingPlan {
    /// What is captured: the caller's choice, else the setting's.
    pub source: CaptureSource,
    /// Live: an in-call transcript while recording; After: transcribed once it stops; Manual: only when asked.
    pub transcribe: Transcribe,
}

impl Backend {
    /// What Record does with `source` (None: the setting's) and Settings › General.
    pub(crate) async fn read_recording_plan(&self, source: Option<CaptureSource>) -> ApiResult<RecordingPlan> {
        let general = read_general(&read_settings(self.store()).await?);
        Ok(RecordingPlan {
            source: source.unwrap_or(general.capture_source),
            transcribe: general.transcribe,
        })
    }

    /// Starts recording a new meeting (capturing `input.source`, else Settings › General's).
    pub async fn start_recording(&self, input: RecordInput) -> ApiResult<RecordingStart> {
        let plan = self.read_recording_plan(input.source).await?;
        if let Some(PermissionRow { kind, state }) =
            find_missing_permission(plan.source.list_needed_permissions(), read_permission)
        {
            return Ok(RecordingStart::MissingPermission { kind, state });
        }
        self.inner.device_writing.give_way().await;
        let live = &self.inner.meeting_live;
        let calendar = input.calendar_event.as_ref().map(make_calendar_meta);
        let job = self
            .prepare_speech_job(&RunChoices::default())
            .await
            .inspect_err(|error| tracing::info!("recording without an in-call transcript: {error}"))
            .ok()
            .map(|job| job.with_names(calendar.as_ref().map(CalendarMeta::list_names).unwrap_or_default()));
        let goes_live = plan.transcribe.is_live() && job.as_ref().is_some_and(SpeechJob::goes_live);
        let transcriber: Option<Arc<dyn ChunkTranscriber>> = job.clone().map(|job| {
            Arc::new(JobTranscriber {
                job,
                goes_live,
                store: self.store().clone(),
            }) as Arc<dyn ChunkTranscriber>
        });
        let streaming = match &transcriber {
            Some(transcriber) if goes_live => {
                live.prepare_live_streams(transcriber.as_ref(), list_sides(plan.source))
                    .await
            }
            _ => false,
        };
        let (sender, receiver) = match transcriber {
            Some(_) => {
                let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
                (Some(sender), Some(receiver))
            }
            None => (None, None),
        };
        let options = RecordingOptions {
            source: plan.source,
            title: input.title,
            calendar_event_id: input.calendar_event.as_ref().map(|event| event.event_id.clone()),
            calendar_meta: calendar.as_ref().map(CalendarMeta::to_json),
            live_streaming: streaming,
        };
        let started = recording::start_recording(self.store(), options, sender).await;
        match (&started, transcriber, receiver) {
            (Ok(meeting_id), Some(transcriber), Some(receiver)) => {
                live.start_live_transcript(meeting_id.as_str(), transcriber, receiver, streaming);
                // Chunks: the model loads in the background so the first finds it warm (streams opened it already).
                if let Some(job) = job.filter(|_| goes_live && !streaming) {
                    tokio::spawn(async move {
                        if let Err(error) = job.warm_model().await {
                            tracing::info!("the speech model didn't load ahead: {error}");
                        }
                    });
                }
            }
            _ => live.release_live_streams(),
        }
        Ok(RecordingStart::Started { meeting_id: started? })
    }

    /// Stops the recording; returns its meeting's id (None when none was running).
    pub async fn stop_recording(&self, save_for_later: bool) -> ApiResult<Option<String>> {
        let Some(id) = recording::stop_recording(self.store()).await? else {
            return Ok(None);
        };
        let live = self.inner.meeting_live.is_live_transcript_active(id.as_str());
        let auto_transcribe = self.read_recording_plan(None).await?.transcribe.transcribes_on_stop();
        let backend = self.clone();
        let meeting = id.clone();
        if save_for_later && live {
            tokio::spawn(async move { backend.keep_for_later(meeting).await });
        } else if save_for_later || !(live || auto_transcribe) {
            // Transcribed when asked, maybe after a quit: who spoke is saved now.
            tokio::spawn(async move {
                let kept = finish_live(backend.store(), &backend.inner.meeting_live, &meeting, None).await;
                if let Err(error) = kept {
                    tracing::error!(%meeting, "saving who spoke: {error}");
                }
            });
        } else {
            let from = if live {
                TranscribeFrom::AfterRecording
            } else {
                TranscribeFrom::Recording
            };
            tokio::spawn(async move {
                if let Err(error) = backend
                    .run_meeting_from(meeting.clone(), Step::Transcribe, from, &RunChoices::default())
                    .await
                {
                    tracing::error!(%meeting, "after recording: {error}");
                }
            });
        }
        Ok(Some(id.0))
    }

    /// Save for later: only the transcribe step, keeping the in-call transcript.
    async fn keep_for_later(&self, id: MeetingId) {
        let Some(cancel) = self.begin_running(&id) else {
            return;
        };
        if let Err(error) = self
            .run_transcribe_step(&id, TranscribeFrom::KeepForLater, &RunChoices::default(), &cancel)
            .await
        {
            tracing::error!(%id, "save for later: {error}");
        }
        self.end_running(&id);
    }

    pub async fn pause_recording(&self) {
        recording::pause_recording(self.store()).await;
    }

    pub async fn resume_recording(&self) -> ApiResult<()> {
        Ok(recording::resume_recording(self.store()).await?)
    }

    pub async fn get_recorder_state(&self) -> ApiResult<RecorderState> {
        Ok(recording::get_recorder_state().await?)
    }

    /// The in-call transcript as the screen shows it.
    pub fn get_live_draft(&self) -> LiveDraft {
        self.inner.meeting_live.get_live_draft()
    }

    /// At launch: recordings a quit or crash cut off are mixed, and the meetings left mid-step run that step again in turn.
    pub async fn recover_meetings(&self) -> ApiResult<Vec<String>> {
        let ids: Vec<String> = recording::recover_recordings(self.store())
            .await?
            .into_iter()
            .map(|id| id.0)
            .collect();
        // The user's own recordings: started at once, one after another, never behind an import.
        self.run_meetings_in_turn(ids.clone(), false, "a resumed meeting");
        Ok(ids)
    }

    pub fn get_permission_state(&self, kind: PermissionKind) -> PermissionState {
        get_permission_state(kind)
    }

    /// Asks for `kind` if it was never decided (macOS's own prompt) and waits for the answer; how it stands then.
    pub async fn request_permission(&self, kind: PermissionKind) -> PermissionState {
        tokio::task::spawn_blocking(move || request_permission(kind))
            .await
            .unwrap_or_else(|_| get_permission_state(kind))
    }
}

#[cfg(test)]
mod tests {
    use roci_core::recording::is_recording;
    use roci_core::transcription::dictation_session::DictationStart;

    use super::*;
    use crate::testing::{set_permissions, start_test_backend};

    // T1 (B10): Dictate and Record report a missing microphone permission the same way, before anything is claimed.
    #[tokio::test]
    async fn a_missing_microphone_permission_starts_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_test_backend(dir.path()).await;
        for state in [PermissionState::NeedsRequest, PermissionState::NeedsSettings] {
            set_permissions(state);
            let kind = PermissionKind::Microphone;
            assert_eq!(
                backend.start_dictation().await.unwrap(),
                DictationStart::MissingPermission { kind, state }
            );
            let input = RecordInput {
                source: Some(CaptureSource::Microphone),
                title: "Standup".into(),
                calendar_event: None,
            };
            assert_eq!(
                backend.start_recording(input).await.unwrap(),
                RecordingStart::MissingPermission { kind, state }
            );
            assert_eq!(backend.get_dictation_state(), None);
            assert_eq!(backend.get_recorder_state().await.unwrap(), RecorderState::Idle);
            assert!(!is_recording());
        }
        backend.shutdown().await;
    }
}
