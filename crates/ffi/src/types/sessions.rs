//! Sessions: the sidebar's meetings and chats, and a chat's messages.

use roci_core::meetings::records as core_records;
use roci_core::search as core_search;
use roci_core::sessions::chats as core_chats;
use roci_core::sessions::items as core_items;

use super::convert_all;

/// Where a page ends: its last item's time and id.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ItemCursor {
    pub at: i64,
    pub id: String,
}

impl From<ItemCursor> for core_items::ItemCursor {
    fn from(cursor: ItemCursor) -> Self {
        Self {
            at: cursor.at,
            id: cursor.id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ItemKind {
    Meeting,
    Chat,
    File,
}

impl From<ItemKind> for core_items::ItemKind {
    fn from(kind: ItemKind) -> Self {
        match kind {
            ItemKind::Meeting => Self::Meeting,
            ItemKind::Chat => Self::Chat,
            ItemKind::File => Self::File,
        }
    }
}

impl From<core_items::ItemKind> for ItemKind {
    fn from(kind: core_items::ItemKind) -> Self {
        match kind {
            core_items::ItemKind::Meeting => Self::Meeting,
            core_items::ItemKind::Chat => Self::Chat,
            core_items::ItemKind::File => Self::File,
        }
    }
}

/// Which items a read covers: both kinds, or one, inside an optional time window and with every word in the title.
#[derive(Debug, Clone, Default, uniffi::Record)]
pub struct ItemFilter {
    pub kind: Option<ItemKind>,
    /// Epoch ms, inclusive.
    pub since: Option<i64>,
    /// Epoch ms, exclusive.
    pub until: Option<i64>,
    pub words: Option<Vec<String>>,
    /// Meetings in one of these statuses (meetings only).
    pub statuses: Option<Vec<String>>,
    /// Meetings recorded from this calendar event (meetings only).
    pub calendar_event: Option<String>,
}

impl From<ItemFilter> for core_items::ItemFilter {
    fn from(filter: ItemFilter) -> Self {
        Self {
            kind: filter.kind.map(Into::into),
            since: filter.since,
            until: filter.until,
            words: filter.words,
            statuses: filter.statuses,
            calendar_event: filter.calendar_event,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ItemCounts {
    pub meetings: i64,
    pub chats: i64,
}

impl From<core_items::ItemCounts> for ItemCounts {
    fn from(counts: core_items::ItemCounts) -> Self {
        Self {
            meetings: counts.meetings,
            chats: counts.chats,
        }
    }
}

/// One sidebar row: a meeting or a chat (the other is None).
#[derive(Debug, Clone, uniffi::Record)]
pub struct SessionItem {
    pub kind: ItemKind,
    pub meeting: Option<MeetingRow>,
    pub chat: Option<ChatIndexRow>,
}

/// Where a meeting is in its pipeline; `failed_step` and `error` are set only when `status` is `failed`.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MeetingStatus {
    pub status: String,
    pub failed_step: Option<String>,
    pub error: Option<String>,
}

impl From<core_records::MeetingStatus> for MeetingStatus {
    fn from(status: core_records::MeetingStatus) -> Self {
        Self {
            status: status.status,
            failed_step: status.failed_step,
            error: status.error,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MeetingRow {
    pub id: String,
    pub title: String,
    pub input_source: Option<String>,
    pub status: MeetingStatus,
    pub calendar_event_id: Option<String>,
    /// The calendar event's participants by name or address, when it was recorded from one.
    pub participants: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub categories: Vec<String>,
    pub recording_filename: Option<String>,
    /// When Keep or Delete All removed its recording.
    pub audio_removed_at: Option<i64>,
}

impl From<core_records::MeetingRow> for MeetingRow {
    fn from(row: core_records::MeetingRow) -> Self {
        Self {
            id: row.id.0,
            title: row.title,
            input_source: row.input_source,
            status: row.status.into(),
            calendar_event_id: row.calendar_event_id,
            participants: roci_core::meetings::calendar_meta::CalendarMeta::read(row.calendar_meta.as_deref())
                .map(|meta| meta.list_participant_labels())
                .unwrap_or_default(),
            created_at: row.created_at,
            updated_at: row.updated_at,
            categories: row.categories,
            recording_filename: row.recording_filename,
            audio_removed_at: row.audio_removed_at,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ChatIndexRow {
    pub id: String,
    pub title: String,
    pub last_message_at: i64,
    pub message_count: i32,
}

impl From<core_items::ChatIndexRow> for ChatIndexRow {
    fn from(row: core_items::ChatIndexRow) -> Self {
        Self {
            id: row.id.0,
            title: row.title,
            last_message_at: row.last_message_at,
            message_count: row.message_count,
        }
    }
}

/// One in-app search result (a meeting or chat, by title or by content).
#[derive(Debug, Clone, uniffi::Record)]
pub struct SessionSearchHit {
    /// `meeting` or `chat`.
    pub source_type: String,
    pub source_id: String,
    pub title: String,
    /// Excerpt with <<MARK>> / <</MARK>> around matched terms; empty for title-only matches.
    pub excerpt: String,
    /// Unix ms.
    pub timestamp: i64,
    /// `title` or `content`.
    pub match_type: String,
}

impl From<core_search::SessionSearchHit> for SessionSearchHit {
    fn from(hit: core_search::SessionSearchHit) -> Self {
        Self {
            source_type: hit.source_type,
            source_id: hit.source_id,
            title: hit.title,
            excerpt: hit.excerpt,
            timestamp: hit.timestamp,
            match_type: hit.match_type,
        }
    }
}

/// A chat with its messages.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ChatSessionResult {
    pub id: String,
    pub title: String,
    pub meeting_id: Option<String>,
    pub last_message_at: i64,
    pub messages: Vec<ChatMessageRow>,
}

impl From<core_chats::ChatSessionResult> for ChatSessionResult {
    fn from(chat: core_chats::ChatSessionResult) -> Self {
        Self {
            id: chat.id.0,
            title: chat.title,
            meeting_id: chat.meeting_id.map(|id| id.0),
            last_message_at: chat.last_message_at,
            messages: convert_all(chat.messages),
        }
    }
}

/// One stored message; `data` is its parts and metadata as JSON text (docs/adr/0015).
#[derive(Debug, Clone, uniffi::Record)]
pub struct ChatMessageRow {
    pub id: String,
    pub seq: i32,
    pub role: String,
    pub text: String,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub data: Option<String>,
    pub created_at: i64,
}

impl From<core_chats::ChatMessageRow> for ChatMessageRow {
    fn from(row: core_chats::ChatMessageRow) -> Self {
        Self {
            id: row.id,
            seq: row.seq,
            role: row.role,
            text: row.text,
            provider: row.provider,
            model: row.model,
            data: row.data,
            created_at: row.created_at,
        }
    }
}

/// A chat saved whole (its messages replace the stored ones).
#[derive(Debug, Clone, uniffi::Record)]
pub struct ChatsUpsertInput {
    pub id: String,
    pub title: String,
    pub meeting_id: Option<String>,
    pub last_message_at: i64,
    pub messages: Vec<ChatMessageInput>,
    pub created_at: Option<i64>,
    /// Every app-data file the messages reference: the chat owns exactly these.
    pub asset_paths: Vec<String>,
}

impl From<ChatsUpsertInput> for core_chats::ChatsUpsertInput {
    fn from(input: ChatsUpsertInput) -> Self {
        Self {
            id: input.id.into(),
            title: input.title,
            meeting_id: input.meeting_id.map(Into::into),
            last_message_at: input.last_message_at,
            messages: convert_all(input.messages),
            created_at: input.created_at,
            asset_paths: input.asset_paths,
        }
    }
}

/// One message to save; `data` as JSON text.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ChatMessageInput {
    pub id: String,
    pub role: String,
    pub text: String,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub data: Option<String>,
    pub created_at: i64,
}

impl From<ChatMessageInput> for core_chats::ChatMessageInput {
    fn from(input: ChatMessageInput) -> Self {
        Self {
            id: input.id,
            role: input.role,
            text: input.text,
            provider: input.provider,
            model: input.model,
            data: input.data,
            created_at: input.created_at,
        }
    }
}
