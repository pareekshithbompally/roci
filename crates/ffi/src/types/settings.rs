//! Settings, storage, Hex, and which features run here.

use roci_core::integrations::hex;
use roci_core::settings::values;
use roci_core::store::{retention, usage as storage};

use super::convert_all;

/// One saved setting; `value` is JSON text.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SettingsEntry {
    pub key: String,
    pub value: String,
}

impl From<values::SettingsEntry> for SettingsEntry {
    fn from(entry: values::SettingsEntry) -> Self {
        Self {
            key: entry.key,
            value: entry.value,
        }
    }
}

/// What the app keeps on disk, by kind.
#[derive(Debug, Clone, uniffi::Record)]
pub struct StorageUsage {
    pub meetings: u32,
    pub chats: u32,
    pub dictations: u32,
    /// One entry per asset kind that has any.
    pub assets: Vec<KindUsage>,
    pub database_bytes: u64,
    pub cache_bytes: u64,
    pub models_bytes: u64,
}

impl From<storage::StorageUsage> for StorageUsage {
    fn from(usage: storage::StorageUsage) -> Self {
        Self {
            meetings: usage.meetings,
            chats: usage.chats,
            dictations: usage.dictations,
            assets: convert_all(usage.assets),
            database_bytes: usage.database_bytes,
            cache_bytes: usage.cache_bytes,
            models_bytes: usage.models_bytes,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct KindUsage {
    pub kind: String,
    pub count: u32,
    pub bytes: u64,
}

impl From<storage::KindUsage> for KindUsage {
    fn from(usage: storage::KindUsage) -> Self {
        Self {
            kind: usage.kind,
            count: usage.count,
            bytes: usage.bytes,
        }
    }
}

/// What one purge removed, and when the next item comes due (epoch ms).
#[derive(Debug, Clone, uniffi::Record)]
pub struct PurgeResult {
    pub meetings: u32,
    pub chats: u32,
    pub dictations: u32,
    pub assets: u32,
    /// The chats removed, so an open one is left rather than saved back.
    pub chat_ids: Vec<String>,
    pub next_due_at: Option<i64>,
}

impl From<retention::PurgeResult> for PurgeResult {
    fn from(result: retention::PurgeResult) -> Self {
        Self {
            meetings: result.meetings,
            chats: result.chats,
            dictations: result.dictations,
            assets: result.assets,
            chat_ids: result.chat_ids.into_iter().map(|id| id.0).collect(),
            next_due_at: result.next_due_at,
        }
    }
}

/// Whether Hex is running, and its models.
#[derive(Debug, Clone, uniffi::Record)]
pub struct HexStatus {
    pub running: bool,
    pub models: Vec<HexModel>,
}

impl From<hex::HexStatus> for HexStatus {
    fn from(status: hex::HexStatus) -> Self {
        Self {
            running: status.running,
            models: convert_all(status.models),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct HexModel {
    pub id: String,
    pub name: String,
    pub installed: bool,
}

impl From<hex::HexModel> for HexModel {
    fn from(model: hex::HexModel) -> Self {
        Self {
            id: model.id,
            name: model.name,
            installed: model.installed,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct HexMeeting {
    pub id: String,
    pub title: String,
    pub timestamp_ms: u64,
    pub duration_ms: u64,
    /// starting · recording · transcribing · complete · interrupted · failed
    pub status: String,
    pub in_progress: bool,
}

impl From<hex::HexMeeting> for HexMeeting {
    fn from(meeting: hex::HexMeeting) -> Self {
        Self {
            id: meeting.id,
            title: meeting.title,
            timestamp_ms: meeting.timestamp_ms,
            duration_ms: meeting.duration_ms,
            status: meeting.status,
            in_progress: meeting.in_progress,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct HexMeetingDetail {
    pub meeting: HexMeeting,
    pub notes: Option<HexNotes>,
    pub entries: Vec<HexEntry>,
}

impl From<hex::HexMeetingDetail> for HexMeetingDetail {
    fn from(detail: hex::HexMeetingDetail) -> Self {
        Self {
            meeting: detail.meeting.into(),
            notes: detail.notes.map(Into::into),
            entries: convert_all(detail.entries),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct HexNotes {
    pub title: String,
    pub summary: String,
}

impl From<hex::HexNotes> for HexNotes {
    fn from(notes: hex::HexNotes) -> Self {
        Self {
            title: notes.title,
            summary: notes.summary,
        }
    }
}

/// One transcript line; `source` is `microphone` (you) or `system` (them).
#[derive(Debug, Clone, uniffi::Record)]
pub struct HexEntry {
    pub source: String,
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

impl From<hex::HexEntry> for HexEntry {
    fn from(entry: hex::HexEntry) -> Self {
        Self {
            source: entry.source,
            start_ms: entry.start_ms,
            end_ms: entry.end_ms,
            text: entry.text,
        }
    }
}

/// Which features run here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct Capabilities {
    /// Apple's on-device model (FoundationModels) for chat and summaries.
    pub apple_on_device_model: bool,
    /// Apple speech (SpeechAnalyzer) for transcription.
    pub apple_speech: bool,
    /// PDFs are read for search.
    pub document_reader: bool,
    /// Calendar events.
    pub calendar: bool,
    /// System notifications.
    pub notifications: bool,
    /// Calls are detected.
    pub call_detection: bool,
    /// The app ships llama-server.
    pub llama_server: bool,
    /// Search's local embedding model is downloaded.
    pub local_embedding_model: bool,
    /// The system's audio can be recorded beside the microphone.
    pub system_audio: bool,
    /// MCP servers and coding-agent registrations.
    pub mcp: bool,
}

impl From<roci_api::Capabilities> for Capabilities {
    fn from(capabilities: roci_api::Capabilities) -> Self {
        Self {
            apple_on_device_model: capabilities.apple_on_device_model,
            apple_speech: capabilities.apple_speech,
            document_reader: capabilities.document_reader,
            calendar: capabilities.calendar,
            notifications: capabilities.notifications,
            call_detection: capabilities.call_detection,
            llama_server: capabilities.llama_server,
            local_embedding_model: capabilities.local_embedding_model,
            system_audio: capabilities.system_audio,
            mcp: capabilities.mcp,
        }
    }
}
