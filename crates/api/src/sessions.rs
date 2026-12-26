//! Sessions: the sidebar's meetings and chats, and a chat's messages.

use roci_core::events::Event;
use roci_core::library::assets;
use roci_core::meetings::records::MeetingRow;
use roci_core::models::registry::keys::{make_model_key, parse_model_key};
use roci_core::routines::runs::find_chat_run;
use roci_core::sessions::chats::{self, ChatsUpsertInput};
use roci_core::sessions::items::{self, ChatIndexRow, Item, ItemCounts, ItemCursor, ItemFilter, ItemKind};
use roci_core::sessions::{self, SessionId};
use serde::Serialize;

use crate::chat_parts::{ChatMessagePage, ChatThread, read_answering_model};
use crate::{ApiError, ApiResult, Backend};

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

    /// A chat's header, without its messages.
    pub async fn get_chat(&self, id: String) -> ApiResult<ChatThread> {
        let id = SessionId(id);
        Ok(self
            .store()
            .read_blocking(move |conn| {
                let row = chats::get_chat_row(conn, &id)?;
                let model = match row.model.as_deref().and_then(parse_model_key) {
                    Some(picked) => Some(picked),
                    None => chats::find_chat_reply(conn, &id, read_answering_model)?,
                };
                let run = find_chat_run(conn, &id)?;
                Ok(ChatThread::new(row, model, run))
            })
            .await?)
    }

    /// Picks the model chat `id` goes on with: any its provider offers.
    pub async fn set_chat_model(&self, id: String, model: String) -> ApiResult<()> {
        let _writing = self.inner.chat_writes.lock().await;
        let Some(now) = self.get_chat(id.clone()).await?.model else {
            return Err(ApiError::new(
                "invalid_input",
                "a chat not answered yet uses the chat model setting",
            ));
        };
        let picked = parse_model_key(&model).filter(|picked| picked.provider == now.provider);
        let (settings, providers) = self.read_settings_and_providers().await?;
        let Some(picked) = picked else {
            return Err(ApiError::new("invalid_input", "a chat stays with its provider"));
        };
        if self
            .resolve_reply_model(Some(&picked), &settings, &providers)
            .await?
            .is_none()
        {
            return Err(ApiError::new("setup_required", "that model isn't available now"));
        }
        let id = SessionId(id);
        self.store()
            .write_blocking(move |conn| chats::set_chat_model(conn, &id, &make_model_key(&picked)))
            .await?;
        Ok(())
    }

    /// Up to `limit` of a chat's messages before `before_seq` (the latest when None), oldest first, as the chat shows them.
    pub async fn get_chat_messages(
        &self,
        id: String,
        before_seq: Option<i64>,
        limit: u32,
    ) -> ApiResult<ChatMessagePage> {
        // The run at work there writes nothing until it ends: what it did so far comes from it.
        let running = self.read_running_run(&id).filter(|_| before_seq.is_none());
        let id = SessionId(id);
        let mut page = self
            .store()
            .read_blocking(move |conn| {
                let mut page = ChatMessagePage::from(chats::get_chat_messages(conn, &id, before_seq, limit)?);
                let present = assets::list_present_paths(conn, &page.list_media_paths())?;
                page.mark_removed_media(&present);
                page.messages.extend(running);
                Ok(page)
            })
            .await?;
        self.mark_references(&mut page).await?;
        Ok(page)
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
        let renamed = id.clone();
        self.store()
            .write_blocking(move |conn| chats::rename_chat(conn, &renamed, &title))
            .await?;
        // Another device may be showing it.
        self.store().events().send_event(Event::ChatSaved { session_id: id.0 });
        Ok(())
    }

    /// Deletes a chat and everything it owns.
    pub async fn delete_chat(&self, id: String) -> ApiResult<()> {
        let _writing = self.inner.chat_writes.lock().await;
        Ok(sessions::delete_chat(self.store(), SessionId(id)).await?)
    }
}
