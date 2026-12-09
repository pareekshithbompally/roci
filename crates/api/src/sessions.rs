//! Sessions: the sidebar's meetings and chats, and a chat's messages.

use roci_core::library::assets;
use roci_core::meetings::records::MeetingRow;
use roci_core::sessions::chats::{self, ChatsUpsertInput};
use roci_core::sessions::items::{self, ChatIndexRow, Item, ItemCounts, ItemCursor, ItemFilter, ItemKind};
use roci_core::sessions::{self, SessionId};
use serde::Serialize;

use crate::chat_parts::ChatThread;
use crate::{ApiResult, Backend};

/// One sidebar row: a meeting or a chat (the other is None), name, time and status only.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct SessionItem {
    pub kind: ItemKind,
    pub meeting: Option<MeetingRow>,
    pub chat: Option<ChatIndexRow>,
}

impl From<Item> for SessionItem {
    fn from(item: Item) -> Self {
        match item {
            Item::Meeting(meeting) => SessionItem {
                kind: ItemKind::Meeting,
                meeting: Some(*meeting),
                chat: None,
            },
            Item::Chat(chat) => SessionItem {
                kind: ItemKind::Chat,
                meeting: None,
                chat: Some(chat),
            },
        }
    }
}

fn to_session_items(items: Vec<Item>) -> Vec<SessionItem> {
    items.into_iter().map(SessionItem::from).collect()
}

impl Backend {
    /// Meetings and chats, newest first, `limit` at a time after `before` (the last row of the previous page).
    pub async fn list_items(
        &self,
        before: Option<ItemCursor>,
        limit: u32,
        filter: ItemFilter,
    ) -> ApiResult<Vec<SessionItem>> {
        let items = self
            .store()
            .run_blocking(move |conn| items::list_items(conn, before.as_ref(), limit, &filter))
            .await?;
        Ok(to_session_items(items))
    }

    /// The rows of these ids, of one kind.
    pub async fn get_items(&self, kind: ItemKind, ids: Vec<String>) -> ApiResult<Vec<SessionItem>> {
        let items = self
            .store()
            .run_blocking(move |conn| items::get_items(conn, kind, &ids))
            .await?;
        Ok(to_session_items(items))
    }

    pub async fn count_items(&self) -> ApiResult<ItemCounts> {
        Ok(self.store().run_blocking(|conn| items::count_items(conn)).await?)
    }

    /// A chat with its messages, as the chat shows them.
    pub async fn get_chat(&self, id: String) -> ApiResult<ChatThread> {
        let id = SessionId(id);
        let mut thread = self
            .store()
            .run_blocking(move |conn| {
                let mut thread = ChatThread::from(chats::get_chat(conn, &id)?);
                let present = assets::list_present_paths(conn, &thread.list_media_paths())?;
                thread.mark_removed_media(&present);
                Ok(thread)
            })
            .await?;
        thread.proposals = self.inner.approvals.list_waiting(&thread.id);
        Ok(thread)
    }

    /// Saves a chat whole (its messages replace the stored ones).
    pub async fn save_chat(&self, input: ChatsUpsertInput) -> ApiResult<()> {
        Ok(sessions::save_chat(self.store(), input).await?)
    }

    pub async fn rename_chat(&self, id: String, title: String) -> ApiResult<()> {
        let id = SessionId(id);
        Ok(self
            .store()
            .run_blocking(move |conn| chats::rename_chat(conn, &id, &title))
            .await?)
    }

    /// Deletes a chat and everything it owns.
    pub async fn delete_chat(&self, id: String) -> ApiResult<()> {
        Ok(sessions::delete_chat(self.store(), SessionId(id)).await?)
    }
}
