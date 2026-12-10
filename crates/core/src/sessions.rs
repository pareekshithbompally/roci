//! Sessions: chats, and the sidebar list of meetings and chats.
//!
//! The submodules' functions take a connection. The ones here take the store, for writes that announce an event
//! (`ChatSaved`, `ChatDeleted`) and remove the files a save or delete let go.

pub mod chats;
pub mod items;

use crate::Result;
use crate::define_id;
use crate::events::Event;
use crate::store::Store;
use chats::ChatsUpsertInput;

define_id!(
    /// One chat: a `chats` row.
    SessionId
);

/// Saves a chat (its messages written by change, its files claimed or let go), then announces it.
pub async fn save_chat(store: &Store, input: ChatsUpsertInput) -> Result<()> {
    let root = store.paths().app_data.clone();
    let id = store
        .write_blocking(move |conn| {
            chats::save_chat(conn, &input)?;
            crate::library::assets::remove_queued_files(conn, &root);
            Ok(input.id)
        })
        .await?;
    store.events().send_event(Event::ChatSaved {
        session_id: id.to_string(),
    });
    Ok(())
}

/// Deletes a chat and everything it owns, then its files.
pub async fn delete_chat(store: &Store, id: SessionId) -> Result<()> {
    let root = store.paths().app_data.clone();
    let deleted = id.clone();
    store
        .write_blocking(move |conn| {
            chats::delete_chat(conn, &deleted)?;
            crate::library::assets::remove_queued_files(conn, &root);
            Ok(())
        })
        .await?;
    store.events().send_event(Event::ChatDeleted {
        session_id: id.to_string(),
    });
    Ok(())
}
