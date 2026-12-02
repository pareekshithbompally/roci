//! Chats: a chat's row and its messages, written by change, with the tool calls and files its messages carry.

use std::collections::HashSet;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::library::assets::sync_chat_assets;
use crate::meetings::MeetingId;
use crate::sessions::SessionId;
use crate::store::schema::FILL_TOOL_CALLS;
use crate::{Error, Result, now_ms};

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ChatSessionResult {
    pub id: SessionId,
    pub title: String,
    pub meeting_id: Option<MeetingId>,
    pub last_message_at: i64,
    pub messages: Vec<ChatMessageRow>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ChatMessageInput {
    pub id: String,
    pub role: String,
    pub text: String,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub data: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ChatsUpsertInput {
    pub id: SessionId,
    pub title: String,
    pub meeting_id: Option<MeetingId>,
    pub last_message_at: i64,
    pub messages: Vec<ChatMessageInput>,
    pub created_at: Option<i64>,
    /// Every app-data file the messages reference: the chat owns exactly these.
    pub asset_paths: Vec<String>,
}

/// A chat with its messages, in order.
pub fn get_chat(conn: &Connection, id: &SessionId) -> Result<ChatSessionResult> {
    let chat: (SessionId, String, Option<MeetingId>, i64) = conn
        .query_row(
            "SELECT id, title, meeting_id, last_message_at FROM chats WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .map_err(|_| Error::NotFound("Chat session not found".into()))?;

    let mut stmt = conn.prepare(
        "SELECT id, seq, role, text, provider, model, data, created_at
         FROM chat_messages
         WHERE chat_id = ?1
         ORDER BY seq",
    )?;

    let messages: Vec<ChatMessageRow> = stmt
        .query_map([id], |row| {
            Ok(ChatMessageRow {
                id: row.get(0)?,
                seq: row.get(1)?,
                role: row.get(2)?,
                text: row.get(3)?,
                provider: row.get(4)?,
                model: row.get(5)?,
                data: row.get(6)?,
                created_at: row.get(7)?,
            })
        })?
        // A message that can't be read fails the load: skipping it would lose it for good on the next save.
        .collect::<rusqlite::Result<_>>()?;

    Ok(ChatSessionResult {
        id: chat.0,
        title: chat.1,
        meeting_id: chat.2,
        last_message_at: chat.3,
        messages,
    })
}

/// Saves a chat: its row, its messages by change, its tool calls and the files its messages reference; files it let go
/// are queued.
pub fn save_chat(conn: &Connection, input: &ChatsUpsertInput) -> Result<()> {
    let now = now_ms();

    let tx = conn.unchecked_transaction()?;

    let created_at = input.created_at.unwrap_or(now);

    tx.execute(
        "INSERT INTO chats (id, title, meeting_id, created_at, last_message_at)
         VALUES (?1, ?2, (SELECT id FROM meetings WHERE id = ?3), ?4, ?5)
         ON CONFLICT(id) DO UPDATE SET
            title = excluded.title,
            meeting_id = excluded.meeting_id,
            last_message_at = excluded.last_message_at",
        rusqlite::params![
            input.id,
            input.title,
            input.meeting_id,
            created_at,
            input.last_message_at
        ],
    )?;

    save_chat_messages(&tx, input)?;
    // The chat's tool calls, as its messages now show them.
    tx.execute("DELETE FROM tool_calls WHERE chat_id = ?1", [&input.id])?;
    tx.execute(FILL_TOOL_CALLS, [&input.id])?;

    sync_chat_assets(&tx, &input.id, &input.asset_paths)?;

    tx.commit()?;
    Ok(())
}

/// A chat's messages written by change: removed ones deleted, new ones added, changed ones updated, unchanged ones not touched,
/// so continuing a conversation writes the new turn, not the whole chat again.
fn save_chat_messages(tx: &Connection, input: &ChatsUpsertInput) -> Result<()> {
    let kept: HashSet<&str> = input.messages.iter().map(|m| m.id.as_str()).collect();
    let stored: Vec<String> = tx
        .prepare("SELECT id FROM chat_messages WHERE chat_id = ?1")?
        .query_map([&input.id], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in stored.iter().filter(|id| !kept.contains(id.as_str())) {
        tx.execute("DELETE FROM chat_messages WHERE id = ?1", [id])?;
    }
    let mut upsert = tx.prepare(
        "INSERT INTO chat_messages (id, chat_id, seq, role, text, provider, model, data, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT(id) DO UPDATE SET
            seq = excluded.seq, role = excluded.role, text = excluded.text,
            provider = excluded.provider, model = excluded.model, data = excluded.data
         WHERE chat_messages.seq IS NOT excluded.seq OR chat_messages.text IS NOT excluded.text
            OR chat_messages.data IS NOT excluded.data OR chat_messages.provider IS NOT excluded.provider
            OR chat_messages.model IS NOT excluded.model OR chat_messages.role IS NOT excluded.role",
    )?;
    for (i, msg) in (0_i32..).zip(&input.messages) {
        upsert.execute(rusqlite::params![
            msg.id,
            input.id,
            i,
            msg.role,
            msg.text,
            msg.provider,
            msg.model,
            msg.data,
            msg.created_at,
        ])?;
    }
    Ok(())
}

pub fn rename_chat(conn: &Connection, id: &SessionId, title: &str) -> Result<()> {
    let affected = conn.execute(
        "UPDATE chats SET title = ?2 WHERE id = ?1",
        rusqlite::params![id, title],
    )?;
    if affected == 0 {
        return Err(Error::NotFound("Chat session not found".into()));
    }
    Ok(())
}

/// Deletes a chat and everything it owns in one transaction; its files are queued for `library::assets::drain_files`.
pub fn delete_chat(conn: &Connection, id: &SessionId) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    delete_chat_rows(&tx, id)?;
    tx.commit()?;
    Ok(())
}

/// A chat and everything it owns, inside the caller's transaction; its files are queued for `library::assets::drain_files`.
pub(crate) fn delete_chat_rows(tx: &Connection, id: &SessionId) -> Result<()> {
    // CASCADE removes the chat's messages and assets; a trigger its search pieces.
    tx.execute("DELETE FROM chats WHERE id = ?1", [id])?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::meetings::open_test_db;

    pub(crate) fn msg(id: &str, text: &str) -> ChatMessageInput {
        ChatMessageInput {
            id: id.into(),
            role: "user".into(),
            text: text.into(),
            provider: None,
            model: None,
            data: None,
            created_at: 1,
        }
    }

    pub(crate) fn chat(messages: Vec<ChatMessageInput>) -> ChatsUpsertInput {
        ChatsUpsertInput {
            id: "c1".into(),
            title: "t".into(),
            meeting_id: None,
            asset_paths: vec![],
            last_message_at: 1,
            messages,
            created_at: Some(1),
        }
    }

    /// Counts every insert, update and delete on chat_messages from now on.
    fn count_message_writes(conn: &Connection) {
        conn.execute_batch(
            "CREATE TEMP TABLE writes(n INTEGER);
             CREATE TEMP TRIGGER w_i AFTER INSERT ON chat_messages BEGIN INSERT INTO writes VALUES (1); END;
             CREATE TEMP TRIGGER w_u AFTER UPDATE ON chat_messages BEGIN INSERT INTO writes VALUES (1); END;
             CREATE TEMP TRIGGER w_d AFTER DELETE ON chat_messages BEGIN INSERT INTO writes VALUES (1); END;",
        )
        .unwrap();
    }

    #[test]
    fn a_chat_whose_meeting_was_deleted_still_saves() {
        let conn = open_test_db();
        let input = ChatsUpsertInput {
            id: "c1".into(),
            title: "Chat".into(),
            meeting_id: Some("deleted-meeting".into()),
            asset_paths: vec![],
            last_message_at: 1,
            messages: vec![],
            created_at: None,
        };
        save_chat(&conn, &input).expect("saves without its meeting");
        let meeting: Option<String> = conn
            .query_row("SELECT meeting_id FROM chats WHERE id = 'c1'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(meeting, None);
    }

    #[test]
    fn chats_upsert_get_roundtrip_preserves_order_and_data() {
        let conn = open_test_db();
        let input = ChatsUpsertInput {
            id: "c1".into(),
            title: "My chat".into(),
            meeting_id: None,
            asset_paths: vec![],
            last_message_at: 999,
            messages: vec![
                ChatMessageInput {
                    id: "msg-a".into(),
                    role: "user".into(),
                    text: "first".into(),
                    provider: Some("openai".into()),
                    model: Some("gpt".into()),
                    data: Some("{\"k\":1}".into()),
                    created_at: 1,
                },
                ChatMessageInput {
                    id: "msg-b".into(),
                    role: "model".into(),
                    text: "second".into(),
                    provider: None,
                    model: None,
                    data: None,
                    created_at: 2,
                },
            ],
            created_at: Some(100),
        };
        save_chat(&conn, &input).expect("upsert ok");

        let got = get_chat(&conn, &"c1".into()).expect("get ok");
        assert_eq!(got.title, "My chat");
        assert_eq!(got.last_message_at, 999);
        assert_eq!(got.messages.len(), 2);

        assert_eq!(got.messages[0].seq, 0);
        assert_eq!(got.messages[0].id, "msg-a");
        assert_eq!(got.messages[0].text, "first");
        assert_eq!(got.messages[0].data.as_deref(), Some("{\"k\":1}"));

        assert_eq!(got.messages[1].seq, 1);
        assert_eq!(got.messages[1].id, "msg-b");
        assert_eq!(got.messages[1].role, "model");
        assert!(got.messages[1].data.is_none());
    }

    #[test]
    fn saving_a_chat_records_its_sdk_tool_parts_as_tool_calls() {
        let conn = open_test_db();
        let data = r#"{"parts":[
            {"type":"step-start"},
            {"type":"tool-search_meetings","state":"output-available","output":{"content":"ok","isError":false,"meta":{"executionMs":120}}},
            {"type":"tool-get_meeting","state":"output-available","output":{"content":"gone","isError":true,"meta":{"executionMs":30}}},
            {"type":"dynamic-tool","toolName":"notion:search","state":"output-error","errorText":"boom"},
            {"type":"text","text":"Done."}
        ],"metadata":{"createdAt":5}}"#;
        let input = ChatsUpsertInput {
            id: "c1".into(),
            title: "Chat".into(),
            meeting_id: None,
            asset_paths: vec![],
            last_message_at: 5,
            messages: vec![ChatMessageInput {
                id: "m1".into(),
                role: "model".into(),
                text: "Done.".into(),
                provider: None,
                model: None,
                data: Some(data.into()),
                created_at: 5,
            }],
            created_at: None,
        };
        save_chat(&conn, &input).expect("upsert ok");

        let rows: Vec<(String, bool, Option<f64>)> = conn
            .prepare("SELECT tool, ok, duration_ms FROM tool_calls WHERE chat_id = 'c1' ORDER BY rowid")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(
            rows,
            vec![
                ("search_meetings".into(), true, Some(120.0)),
                ("get_meeting".into(), false, Some(30.0)),
                ("notion:search".into(), false, None),
            ]
        );
    }

    #[test]
    fn continuing_a_chat_writes_only_what_changed() {
        let conn = open_test_db();
        save_chat(&conn, &chat(vec![msg("a", "hi"), msg("b", "hello")])).unwrap();
        count_message_writes(&conn);

        save_chat(
            &conn,
            &chat(vec![msg("a", "hi"), msg("b", "hello, edited"), msg("c", "new")]),
        )
        .unwrap();
        let writes: i64 = conn.query_row("SELECT COUNT(*) FROM writes", [], |r| r.get(0)).unwrap();
        assert_eq!(
            writes, 2,
            "one changed message and one new one; the unchanged one is not touched"
        );

        save_chat(&conn, &chat(vec![msg("a", "hi"), msg("c", "new")])).unwrap();
        let got = get_chat(&conn, &"c1".into()).unwrap();
        assert_eq!(
            got.messages.iter().map(|m| (m.id.as_str(), m.seq)).collect::<Vec<_>>(),
            vec![("a", 0), ("c", 1)]
        );
    }
}
