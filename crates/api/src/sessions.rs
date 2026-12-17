//! Sessions: the sidebar's meetings and chats, and a chat's messages.

use roci_core::library::assets;
use roci_core::meetings::records::MeetingRow;
use roci_core::sessions::chats::{self, ChatsUpsertInput};
use roci_core::sessions::items::{self, ChatIndexRow, Item, ItemCounts, ItemCursor, ItemFilter, ItemKind};
use roci_core::sessions::{self, SessionId};
use serde::Serialize;

use crate::chat_parts::{ChatMessagePage, ChatThread, fixes_model_of};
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
            .read_blocking(move |conn| items::list_items(conn, before.as_ref(), limit, &filter))
            .await?;
        Ok(to_session_items(items))
    }

    /// The rows of these ids, of one kind.
    pub async fn get_items(&self, kind: ItemKind, ids: Vec<String>) -> ApiResult<Vec<SessionItem>> {
        let items = self
            .store()
            .read_blocking(move |conn| items::get_items(conn, kind, &ids))
            .await?;
        Ok(to_session_items(items))
    }

    pub async fn count_items(&self) -> ApiResult<ItemCounts> {
        Ok(self.store().read_blocking(items::count_items).await?)
    }

    /// A chat's header (its row, its model), without its messages.
    pub async fn get_chat(&self, id: String) -> ApiResult<ChatThread> {
        let id = SessionId(id);
        Ok(self
            .store()
            .read_blocking(move |conn| {
                let model = chats::find_chat_reply(conn, &id, fixes_model_of)?;
                Ok(ChatThread::new(chats::get_chat_row(conn, &id)?, model))
            })
            .await?)
    }

    /// Up to `limit` of a chat's messages before `before_seq` (the latest when None), oldest first, as the chat shows them.
    pub async fn get_chat_messages(
        &self,
        id: String,
        before_seq: Option<i64>,
        limit: u32,
    ) -> ApiResult<ChatMessagePage> {
        let id = SessionId(id);
        Ok(self
            .store()
            .read_blocking(move |conn| {
                let mut page = ChatMessagePage::from(chats::get_chat_messages(conn, &id, before_seq, limit)?);
                let present = assets::list_present_paths(conn, &page.list_media_paths())?;
                page.mark_removed_media(&present);
                Ok(page)
            })
            .await?)
    }

    /// Saves a chat whole (its messages replace the stored ones).
    pub async fn save_chat(&self, input: ChatsUpsertInput) -> ApiResult<()> {
        let _writing = self.inner.chat_writes.lock().await;
        Ok(sessions::save_chat(self.store(), input).await?)
    }

    pub async fn rename_chat(&self, id: String, title: String) -> ApiResult<()> {
        let id = SessionId(id);
        // A reply being saved writes its chat whole: never between its read and its write.
        let _writing = self.inner.chat_writes.lock().await;
        Ok(self
            .store()
            .write_blocking(move |conn| chats::rename_chat(conn, &id, &title))
            .await?)
    }

    /// Deletes a chat and everything it owns.
    pub async fn delete_chat(&self, id: String) -> ApiResult<()> {
        let _writing = self.inner.chat_writes.lock().await;
        Ok(sessions::delete_chat(self.store(), SessionId(id)).await?)
    }
}
