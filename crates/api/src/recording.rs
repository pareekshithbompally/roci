//! Recording: Record and Stop, with the in-call transcript fed from the recording's live audio, and what follows Stop
//! (the old `meetingPipeline.recorded`).

use std::sync::Arc;

use roci_core::integrations::calendar::CalendarEvent;
use roci_core::meetings::MeetingId;
use roci_core::meetings::calendar_meta::make_calendar_meta;
use roci_core::meetings::steps::Step;
use roci_core::recording::permissions::{
    PermissionKind, PermissionRow, PermissionState, find_missing_permission, get_permission_state, request_permission,
};
use roci_core::recording::{self, CaptureSource, MeetingSource, RecorderState, RecordingOptions, RecordingStart};
use roci_core::settings::general::{Transcribe, read_general};
use roci_core::settings::read_settings;
use roci_core::transcription::meeting::TranscribeFrom;
use roci_core::transcription::meeting_live::{ChunkTranscriber, JobTranscriber, LiveDraft};
use serde::Deserialize;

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

    /// Starts recording a new meeting (capturing `input.source`, else Settings › General's). While Transcribe is Live
    /// and a speech model can run, its live audio is transcribed as it is recorded (frames for a model that streams,
    /// chunks otherwise). A missing permission is an outcome, not an error, checked before anything is claimed.
    pub async fn start_recording(&self, input: RecordInput) -> ApiResult<RecordingStart> {
        let plan = self.read_recording_plan(input.source).await?;
        if let Some(PermissionRow { kind, state }) =
            find_missing_permission(plan.source.list_needed_permissions(), read_permission)
        {
            return Ok(RecordingStart::MissingPermission { kind, state });
        }
        let live = &self.inner.meeting_live;
        let job = if plan.transcribe.is_live() {
            self.prepare_speech_job()
                .await
                .inspect_err(|error| tracing::info!("recording without an in-call transcript: {error}"))
                .ok()
        } else {
            None
        };
        let transcriber: Option<Arc<dyn ChunkTranscriber>> = job.clone().map(|job| {
            Arc::new(JobTranscriber {
                job,
                store: self.store().clone(),
            }) as Arc<dyn ChunkTranscriber>
        });
        let streaming = match &transcriber {
            Some(transcriber) => {
                live.prepare_live_streams(transcriber.as_ref(), list_sides(plan.source))
                    .await
            }
            None => false,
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
            calendar_meta: input
                .calendar_event
                .as_ref()
                .map(|event| make_calendar_meta(event).to_json()),
            live_streaming: streaming,
        };
        let started = recording::start_recording(self.store(), options, sender).await;
        match (&started, transcriber, receiver) {
            (Ok(meeting_id), Some(transcriber), Some(receiver)) => {
                live.start_live_transcript(meeting_id.as_str(), transcriber, receiver, streaming);
                // Chunks: the model loads in the background so the first finds it warm (streams opened it already).
                if let Some(job) = job.filter(|_| !streaming) {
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

    /// Stops the recording; returns its meeting's id (None when none was running). Then, as before: with an in-call
    /// transcript the meeting is transcribed from it at once, without one only when Transcribe isn't Manual; the summary
    /// follows once the transcript is saved. `save_for_later` keeps a whole in-call transcript and runs nothing more.
    pub async fn stop_recording(&self, save_for_later: bool) -> ApiResult<Option<String>> {
        let Some(id) = recording::stop_recording(self.store()).await? else {
            return Ok(None);
        };
        let live = self.inner.meeting_live.is_live_transcript_active(id.as_str());
        let auto_transcribe = self.read_recording_plan(None).await?.transcribe.transcribes_on_stop();
        let backend = self.clone();
        let meeting = id.clone();
        if save_for_later {
            if live {
                tokio::spawn(async move { backend.keep_for_later(meeting).await });
            }
        } else if live || auto_transcribe {
            let from = if live {
                TranscribeFrom::AfterRecording
            } else {
                TranscribeFrom::Recording
            };
            tokio::spawn(async move {
                if let Err(error) = backend.run_meeting_from(meeting.clone(), Step::Transcribe, from).await {
                    tracing::error!(%meeting, "after recording: {error}");
                }
            });
        }
        Ok(Some(id.0))
    }

    /// Save for later: only the transcribe step, keeping the in-call transcript.
    async fn keep_for_later(&self, id: MeetingId) {
        let cancel = self.begin_running(&id);
        if let Err(error) = self
            .run_transcribe_step(&id, TranscribeFrom::KeepForLater, &cancel)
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

    /// At launch: recordings a quit or crash cut off are mixed, and the meetings left mid-step run that step again
    /// (in the background). Returns those meetings.
    pub async fn recover_meetings(&self) -> ApiResult<Vec<String>> {
        let ids = recording::recover_recordings(self.store()).await?;
        for id in &ids {
            let backend = self.clone();
            let id = id.0.clone();
            tokio::spawn(async move {
                if let Err(error) = backend.run_meeting(id.clone()).await {
                    tracing::error!(%id, "resuming the meeting failed: {error}");
                }
            });
        }
        Ok(ids.into_iter().map(|id| id.0).collect())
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

    // T1 (B10): a microphone not asked for yet or refused comes back from Dictate and Record as the same missing
    // permission with how it stands, before anything is claimed or any id made (the app couldn't tell asking from
    // System Settings, and a refused dictation still took the microphone).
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
