//! From the backend's sessions types to the wire's, and back.

use roci_core::meetings::records as core_records;
use roci_core::search as core_search;
use roci_core::sessions::chats as core_chats;
use roci_core::sessions::items as core_items;

use super::*;
use crate::*;

impl From<ItemCursor> for core_items::ItemCursor {
    fn from(cursor: ItemCursor) -> Self {
        Self {
            at: cursor.at,
            id: cursor.id,
        }
    }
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

impl From<ItemFilter> for core_items::ItemFilter {
    fn from(filter: ItemFilter) -> Self {
        Self {
            kind: filter.kind.map(Into::into),
            since: filter.since,
            until: filter.until,
            statuses: filter.statuses,
            calendar_event: filter.calendar_event,
        }
    }
}

impl From<core_items::ItemCounts> for ItemCounts {
    fn from(counts: core_items::ItemCounts) -> Self {
        Self {
            meetings: counts.meetings,
            chats: counts.chats,
        }
    }
}

impl From<core_records::MeetingRow> for MeetingRow {
    fn from(row: core_records::MeetingRow) -> Self {
        Self {
            id: row.id.0,
            title: row.title,
            input_source: row.input_source,
            phase: row.status.phase().into(),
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

impl From<core_search::TextRange> for TextRange {
    fn from(range: core_search::TextRange) -> Self {
        Self {
            start: u32::try_from(range.start).unwrap_or(u32::MAX),
            end: u32::try_from(range.end).unwrap_or(u32::MAX),
        }
    }
}

impl From<TextRange> for core_search::TextRange {
    fn from(range: TextRange) -> Self {
        Self {
            start: usize::try_from(range.start).unwrap_or(usize::MAX),
            end: usize::try_from(range.end).unwrap_or(usize::MAX),
        }
    }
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

impl From<core_search::SearchPage> for SearchPage {
    fn from(page: core_search::SearchPage) -> Self {
        Self {
            hits: convert_all(page.hits),
            next: page.next,
        }
    }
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
            run_id: None,
            asset_paths: input.asset_paths,
        }
    }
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
