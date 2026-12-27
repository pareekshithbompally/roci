//! The one event stream: everything core announces goes out as an `Event` on a tokio broadcast channel.

use serde::Serialize;
use tokio::sync::broadcast;

use crate::settings::SettingKey;

/// How many events a slow subscriber may fall behind before it misses some.
const CHANNEL_CAPACITY: usize = 1024;

/// Every event core sends. Variants are named in the past tense: they say what happened.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    // store
    /// The database opened and is ready.
    StoreOpened,

    // meetings
    /// A meeting was created or changed; read it again.
    MeetingUpdated { meeting_id: String },
    /// A meeting was deleted.
    MeetingDeleted { meeting_id: String },
    /// A call app started using the microphone and looks like a call.
    CallDetected { app_name: String, bundle_id: String },
    /// To-dos were added, changed or deleted (any source: the app, a summary, chat, Reminders); read them again.
    TodosChanged { todo_ids: Vec<String> },
    /// People, organizations, projects or what is remembered about them changed other than with a meeting; read them again.
    EntitiesChanged,
    /// Skills were added, changed or deleted; read them again.
    SkillsChanged,
    /// Routines were added, changed or deleted; read them again.
    RoutinesChanged,
    /// A run was queued, took a step, ended, was opened or had a proposal answered; read it and its routine again.
    RunChanged { run_id: String, routine_id: String },
    /// A meeting has its first summary.
    SummaryReady { meeting_id: String },

    // sessions
    /// A chat's messages were saved.
    ChatSaved { session_id: String },
    /// A reply to a question typed in a chat began: whoever shows the chat can join it.
    ReplyStarted { session_id: String },
    /// A chat was deleted.
    ChatDeleted { session_id: String },

    // dictations
    /// A dictation was kept for the Dictations list.
    DictationSaved { id: String },
    /// A dictation was deleted.
    DictationDeleted { id: String },

    // library
    /// A file was added to the library or to a chat.
    FileAdded { asset_id: String },
    /// A kept PDF was marked up: its own words are as they were, its notes may not be.
    FileMarked { asset_id: String },
    /// A kept file of `kind` (image, speech, file …) was added or deleted: the Gallery reloads that folder.
    AssetsChanged { kind: String },

    // search
    /// The indexer moved on: `done` of `total` sources indexed.
    IndexProgressed { done: u64, total: u64 },
    /// One source's vectors came on: `done` of `total` passages, after each batch.
    SourceProgressed {
        owner_kind: String,
        owner_id: String,
        done: u64,
        total: u64,
    },
    /// One source's index state changed.
    SourceIndexed {
        owner_kind: String,
        owner_id: String,
        state: String,
    },
    /// A rebuild finished: every source in its scope was indexed again.
    IndexRebuilt,

    // providers
    /// A provider's saved row changed (Settings › Providers): read the providers again.
    ProvidersChanged { provider: String },

    // models
    /// A model download moved on.
    ModelDownloadProgressed {
        model_id: String,
        downloaded_bytes: u64,
        total_bytes: u64,
    },
    /// A model download finished, failed or was cancelled.
    ModelDownloadFinished {
        model_id: String,
        error: Option<String>,
        /// The user cancelled it: not a failure (the partial file stays for a resume).
        cancelled: bool,
    },
    /// A local model was loaded or unloaded.
    ModelLoadChanged { model_id: String, loaded: bool },
    /// The in-process engine started loading a local model; `ModelLoadChanged` follows with the outcome.
    ModelLoadStarted { model_id: String },
    /// A fresh models.dev catalog replaced the one in use: model facts and prices may have changed; read them again.
    ModelFactsUpdated,

    // recording
    /// A recording started.
    RecordingStarted { meeting_id: String },
    /// A recording stopped.
    RecordingStopped { meeting_id: String },
    /// A recording was paused or resumed.
    RecordingPauseChanged { meeting_id: String, paused: bool },
    /// One level-meter frame of what the recording writes, about every 80 ms; also the capture's heartbeat.
    LevelFrameMeasured {
        levels: Vec<u8>,
        level: f32,
        peak: f32,
        /// Loud enough to be speech (`SPEECH_LEVEL`): the one rule the check and the apps both read.
        speaking: bool,
    },
    /// A recording's capture source stopped delivering audio (the other keeps recording) or came back.
    RecordingSourceChanged {
        meeting_id: String,
        source: crate::recording::MeetingSource,
        state: crate::recording::CaptureState,
    },
    /// The call offered by `CallDetected` (same `bundle_id`) ended, was muted or its snooze ran out: withdraw the offer.
    CallOfferWithdrawn { bundle_id: String },

    // transcription
    /// A live transcript moved on.
    LiveTextUpdated {
        meeting_id: Option<String>,
        committed: String,
        tentative: String,
    },
    /// A meeting's transcription moved on to its `current`th of `total` parts (long recordings are sent in parts).
    TranscriptionProgressed {
        meeting_id: String,
        current: u64,
        total: u64,
    },
    /// A dictation moved to `state` at `changed_at`.
    DictationStateChanged {
        id: String,
        state: crate::transcription::dictation_session::DictationState,
        changed_at: i64,
    },
    /// A dictation's live text moved on: settled words, then the ones still being revised.
    DictationTextChanged {
        id: String,
        committed: String,
        tentative: String,
    },
    /// A dictation's live text stopped; its recording will be transcribed whole at Stop.
    DictationLiveLost { id: String },
    /// The other device asked to write dictation `id` can't: this one writes it.
    /// `is_midway`: after some of it was written there.
    DictationTakenOver { id: String, is_midway: bool },
    /// A dictation ended: how, why when it `Failed` (only then), and its text (empty unless it ended `Box` or `Send`).
    DictationEnded {
        id: String,
        ending: crate::transcription::dictation_session::DictationEnding,
        failure: Option<crate::transcription::dictation_session::DictationFailure>,
        text: String,
    },

    // speech
    /// Read-aloud started a chunk of text: the `index`th chunk (`text`) of the reply the caller numbered `request_id`.
    SpeechChunkStarted { request_id: u64, index: u32, text: String },
    /// Read-aloud reached a mark (a sentence, a word) of chunk `chunk` of reply `request_id`: what to highlight now.
    SpeechMarkStarted {
        request_id: u64,
        chunk: u32,
        mark: crate::speech::SpeechMark,
    },
    /// The chosen voice failed while reading reply `request_id`: a system voice reads the rest.
    SpeechVoiceChanged { request_id: u64 },
    /// Read-aloud of reply `request_id` finished, was stopped or failed.
    SpeechFinished { request_id: u64 },

    // integrations
    /// Hex reported a finished meeting.
    HexMeetingFinished { hex_meeting_id: String },
    /// The Hex meeting watcher's state changed.
    HexWatchChanged {
        state: crate::integrations::hex::HexWatchState,
    },
    /// The user answered a notification: an action id, `open` (clicked the banner) or `dismiss`.
    NotificationAnswered {
        notice_id: String,
        action: String,
        user_info: std::collections::BTreeMap<String, String>,
    },

    // settings
    /// A setting changed: read it again.
    SettingChanged { key: SettingKey },
    /// Permissions changed (a prompt was answered).
    PermissionsChanged,

    // mcp
    /// A connected MCP server connected, disconnected, reconnected or changed its tools.
    McpServerUpdated { server: String },
    /// Our own MCP server's state changed (listening, or an agent connected or left): read its status again.
    McpHostChanged,
}

/// The sending side of the event stream. Cheap to clone; every clone sends to the same subscribers.
#[derive(Debug, Clone)]
pub struct Events {
    sender: broadcast::Sender<Event>,
}

impl Default for Events {
    fn default() -> Self {
        Self::new()
    }
}

impl Events {
    pub fn new() -> Self {
        let (sender, _) = broadcast::channel(CHANNEL_CAPACITY);
        Self { sender }
    }

    /// Sends an event to every subscriber. With none, it is dropped.
    pub fn send_event(&self, event: Event) {
        let _ = self.sender.send(event);
    }

    /// A new subscriber, which sees every event sent from now on.
    pub fn subscribe_events(&self) -> broadcast::Receiver<Event> {
        self.sender.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn every_subscriber_sees_events_sent_after_it_subscribed() {
        let events = Events::new();
        events.send_event(Event::StoreOpened);
        let mut first = events.subscribe_events();
        let mut second = events.subscribe_events();
        events.send_event(Event::MeetingUpdated {
            meeting_id: "m1".into(),
        });
        let expected = Event::MeetingUpdated {
            meeting_id: "m1".into(),
        };
        assert_eq!(first.recv().await.unwrap(), expected);
        assert_eq!(second.recv().await.unwrap(), expected);
    }

    #[test]
    fn events_serialize_with_a_snake_case_type() {
        let json = serde_json::to_value(Event::IndexProgressed { done: 1, total: 2 }).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "type": "index_progressed", "done": 1, "total": 2 })
        );
    }
}
