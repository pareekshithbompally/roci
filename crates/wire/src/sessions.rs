//! Sessions: the sidebar's meetings and chats, and a chat's messages.

use serde::{Deserialize, Serialize};

use crate::MeetingPhase;

/// Where a page ends: its last item's time and id.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct ItemCursor {
    pub at: i64,
    pub id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ItemKind {
    Meeting,
    Chat,
    File,
    Dictation,
}

/// Which items a read covers: both kinds, or one, inside an optional time window.
#[derive(Debug, Clone, Default, Serialize, Deserialize, uniffi::Record)]
pub struct ItemFilter {
    pub kind: Option<ItemKind>,
    /// Epoch ms, inclusive.
    pub since: Option<i64>,
    /// Epoch ms, exclusive.
    pub until: Option<i64>,
    /// Meetings in one of these statuses (meetings only).
    pub statuses: Option<Vec<String>>,
    /// Meetings recorded from this calendar event (meetings only).
    pub calendar_event: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct ItemCounts {
    pub meetings: i64,
    pub chats: i64,
}

/// One sidebar row: a meeting or a chat (the other is None).
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct SessionItem {
    pub kind: ItemKind,
    pub meeting: Option<MeetingRow>,
    pub chat: Option<ChatIndexRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct MeetingRow {
    pub id: String,
    pub title: String,
    pub input_source: Option<String>,
    pub phase: MeetingPhase,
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

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct ChatIndexRow {
    pub id: String,
    pub title: String,
    pub last_message_at: i64,
    pub message_count: i32,
}

/// What a search hit is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum SearchKind {
    Meeting,
    Chat,
    Dictation,
    File,
}

/// Where matched words sit in a text: UTF-8 byte offsets, `start` inclusive, `end` exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct TextRange {
    pub start: u32,
    pub end: u32,
}

/// One source that matched a search.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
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

/// One page of search hits and the opaque cursor of the next (none at the end).
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct SearchPage {
    pub hits: Vec<TextHit>,
    pub next: Option<String>,
}

/// A chat saved whole (its messages replace the stored ones).
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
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

/// One message to save; `data` as JSON text.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct ChatMessageInput {
    pub id: String,
    pub role: String,
    pub text: String,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub data: Option<String>,
    pub created_at: i64,
}
