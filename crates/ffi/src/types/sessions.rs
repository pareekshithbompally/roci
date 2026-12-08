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
    Dictation,
}

impl From<ItemKind> for core_items::ItemKind {
    fn from(kind: ItemKind) -> Self {
        match kind {
            ItemKind::Meeting => Self::Meeting,
            ItemKind::Chat => Self::Chat,
            ItemKind::File => Self::File,
            ItemKind::Dictation => Self::Dictation,
        }
    }
}

impl From<core_items::ItemKind> for ItemKind {
    fn from(kind: core_items::ItemKind) -> Self {
        match kind {
            core_items::ItemKind::Meeting => Self::Meeting,
            core_items::ItemKind::Chat => Self::Chat,
            core_items::ItemKind::File => Self::File,
            core_items::ItemKind::Dictation => Self::Dictation,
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

/// What a search hit is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum SearchKind {
    Meeting,
    Chat,
    Dictation,
    File,
}

impl From<SearchKind> for core_search::SearchKind {
    fn from(kind: SearchKind) -> Self {
        match kind {
            SearchKind::Meeting => Self::Meeting,
            SearchKind::Chat => Self::Chat,
            SearchKind::Dictation => Self::Dictation,
            SearchKind::File => Self::File,
        }
    }
}

impl From<core_search::SearchKind> for SearchKind {
    fn from(kind: core_search::SearchKind) -> Self {
        match kind {
            core_search::SearchKind::Meeting => Self::Meeting,
            core_search::SearchKind::Chat => Self::Chat,
            core_search::SearchKind::Dictation => Self::Dictation,
            core_search::SearchKind::File => Self::File,
        }
    }
}

/// Where matched words sit in a text: UTF-8 byte offsets, `start` inclusive, `end` exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct TextRange {
    pub start: u32,
    pub end: u32,
}

impl From<core_search::TextRange> for TextRange {
    fn from(range: core_search::TextRange) -> Self {
        Self {
            start: u32::try_from(range.start).unwrap_or(u32::MAX),
            end: u32::try_from(range.end).unwrap_or(u32::MAX),
        }
    }
}

/// One source that matched a search.
#[derive(Debug, Clone, uniffi::Record)]
pub struct TextHit {
    pub kind: SearchKind,
    pub id: String,
    /// The title or file name; empty for a dictation.
    pub title: String,
    /// The best matching passage; empty when only the title matched.
    pub excerpt: String,
    /// Unix ms.
    pub at: i64,
    /// The matched words in `excerpt`.
    pub ranges: Vec<TextRange>,
    /// The matched words in `title`.
    pub title_ranges: Vec<TextRange>,
}

impl From<core_search::TextHit> for TextHit {
    fn from(hit: core_search::TextHit) -> Self {
        Self {
            kind: hit.kind.into(),
            id: hit.id,
            title: hit.title,
            excerpt: hit.excerpt,
            at: hit.at,
            ranges: convert_all(hit.ranges),
            title_ranges: convert_all(hit.title_ranges),
        }
    }
}

/// One page of search hits and the opaque cursor of the next (none at the end).
#[derive(Debug, Clone, uniffi::Record)]
pub struct SearchPage {
    pub hits: Vec<TextHit>,
    pub next: Option<String>,
}

impl From<core_search::SearchPage> for SearchPage {
    fn from(page: core_search::SearchPage) -> Self {
        Self {
            hits: convert_all(page.hits),
            next: page.next,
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
