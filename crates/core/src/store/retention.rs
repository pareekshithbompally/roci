//! Keep policies in one transaction by the delete paths; busy meetings, untranscribed meetings' files and unclaimed files stay.

use std::collections::HashMap;

use rusqlite::{Connection, ToSql};
use serde::Serialize;

use crate::events::Event;
use crate::library::assets::remove_queued_files;
use crate::meetings::records::delete_meeting_rows;
use crate::meetings::{MeetingId, announce_todos};
use crate::sessions::SessionId;
use crate::sessions::chats::delete_chat_rows;
use crate::store::Store;
use crate::{Result, now_ms};

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// A meeting not being recorded, transcribed or summarized right now.
const IDLE: &str = "status NOT IN ('recording','transcribing','summarizing')";

/// What one purge removed, and when the next item comes due (epoch ms) so the app arms one timer for it.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct PurgeResult {
    pub meetings: u32,
    pub chats: u32,
    pub dictations: u32,
    pub assets: u32,
    /// The chats removed, so an open one is left rather than saved back.
    pub chat_ids: Vec<SessionId>,
    pub next_due_at: Option<i64>,
}

/// What a purge removed that screens follow, announced as the single deletes announce it.
#[derive(Debug, Default, PartialEq)]
pub struct Removed {
    pub meetings: Vec<MeetingId>,
    /// The to-dos that went with those meetings.
    pub todo_ids: Vec<String>,
    pub dictations: Vec<String>,
    /// Each file kind that lost a file.
    pub asset_kinds: Vec<String>,
}

/// One class's eligible rows: table, the time they age by, and the filter (`:kind` is the asset kind where there is one).
fn find_eligible(class: &str) -> (&'static str, &'static str, String) {
    match class {
        "meetings" => ("meetings", "created_at", IDLE.to_string()),
        "chats" => ("chats", "last_message_at", "1".into()),
        "dictations" => ("dictations", "created_at", "1".into()),
        _ => (
            "assets",
            "created_at",
            format!(
                "kind = :kind AND (chat_id IS NOT NULL OR meeting_id IN (
                     SELECT id FROM meetings WHERE {IDLE} AND id IN (SELECT meeting_id FROM transcripts)))"
            ),
        ),
    }
}

/// The named parameters a query over `class` takes: its kind (assets only) and, when given, the cutoff.
fn build_params<'a>(class: &'a &'a str, cutoff: Option<&'a i64>) -> Vec<(&'static str, &'a dyn ToSql)> {
    let mut params: Vec<(&'static str, &dyn ToSql)> = Vec::new();
    if find_eligible(class).0 == "assets" {
        params.push((":kind", class));
    }
    if let Some(cutoff) = cutoff {
        params.push((":cutoff", cutoff));
    }
    params
}

fn list_expired_ids(tx: &Connection, class: &str, cutoff: i64) -> Result<Vec<String>> {
    let (table, time, filter) = find_eligible(class);
    let mut stmt = tx.prepare(&format!("SELECT id FROM {table} WHERE {time} < :cutoff AND {filter}"))?;
    let rows = stmt
        .query_map(build_params(&class, Some(&cutoff)).as_slice(), |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// When the oldest eligible item of `class` comes due; with none, a keep period from now so new items are still caught.
fn find_next_due(conn: &Connection, class: &str, keep_ms: i64, now: i64) -> Result<i64> {
    let (table, time, filter) = find_eligible(class);
    let oldest: Option<i64> = conn.query_row(
        &format!("SELECT MIN({time}) FROM {table} WHERE {filter}"),
        build_params(&class, None).as_slice(),
        |row| row.get(0),
    )?;
    Ok(oldest.unwrap_or(now) + keep_ms)
}

/// Removes one class's expired rows inside `tx`; returns their ids, adding the to-dos that went with a meeting.
fn purge_class(tx: &Connection, class: &str, cutoff: i64, todo_ids: &mut Vec<String>) -> Result<Vec<String>> {
    let ids = list_expired_ids(tx, class, cutoff)?;
    for id in &ids {
        match class {
            "meetings" => todo_ids.extend(delete_meeting_rows(tx, &MeetingId::from(id.as_str()))?),
            "chats" => delete_chat_rows(tx, &SessionId::from(id.as_str()))?,
            "dictations" => {
                tx.execute("DELETE FROM dictations WHERE id = ?1", [id])?;
            }
            _ => {
                tx.execute("DELETE FROM assets WHERE id = ?1", [id])?;
            }
        }
    }
    Ok(ids)
}

/// Applies `keep_days` (absent class = forever) at `now`; returns the result and what to announce.
pub fn purge_expired(conn: &Connection, keep_days: &HashMap<String, u32>, now: i64) -> Result<(PurgeResult, Removed)> {
    let mut result = PurgeResult::default();
    let mut removed = Removed::default();
    let tx = conn.unchecked_transaction()?;
    for (class, days) in keep_days {
        let ids = purge_class(&tx, class, now - i64::from(*days) * DAY_MS, &mut removed.todo_ids)?;
        let count = u32::try_from(ids.len()).unwrap_or(u32::MAX);
        match class.as_str() {
            "meetings" => {
                result.meetings += count;
                removed.meetings.extend(ids.into_iter().map(MeetingId));
            }
            "chats" => {
                result.chats += count;
                result.chat_ids.extend(ids.into_iter().map(SessionId));
            }
            "dictations" => {
                result.dictations += count;
                removed.dictations.extend(ids);
            }
            kind => {
                result.assets += count;
                if count > 0 {
                    removed.asset_kinds.push(kind.to_string());
                }
            }
        }
    }
    tx.commit()?;
    for (class, days) in keep_days {
        let due = find_next_due(conn, class, i64::from(*days) * DAY_MS, now)?;
        result.next_due_at = Some(result.next_due_at.map_or(due, |at| at.min(due)));
    }
    Ok((result, removed))
}

/// Applies the keep policies now, removes the files they let go, and announces everything it deleted.
pub async fn purge_storage(store: &Store, keep_days: HashMap<String, u32>) -> Result<PurgeResult> {
    let root = store.paths().app_data.clone();
    let (result, removed) = store
        .write_blocking(move |conn| {
            let purged = purge_expired(conn, &keep_days, now_ms())?;
            remove_queued_files(conn, &root);
            Ok(purged)
        })
        .await?;
    announce_removed(store, removed, &result.chat_ids);
    Ok(result)
}

/// Sends the events each single delete sends, so every screen drops what the purge removed.
fn announce_removed(store: &Store, removed: Removed, chat_ids: &[SessionId]) {
    let events = store.events();
    for id in removed.meetings {
        events.send_event(Event::MeetingDeleted {
            meeting_id: id.to_string(),
        });
    }
    announce_todos(store, removed.todo_ids);
    for id in chat_ids {
        events.send_event(Event::ChatDeleted {
            session_id: id.to_string(),
        });
    }
    for id in removed.dictations {
        events.send_event(Event::DictationDeleted { id });
    }
    for kind in removed.asset_kinds {
        events.send_event(Event::AssetsChanged { kind });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meetings::open_test_db;

    const NOW: i64 = 1_000 * DAY_MS;

    fn seed(conn: &Connection) {
        let old = NOW - 40 * DAY_MS;
        let new = NOW - 5 * DAY_MS;
        conn.execute_batch(&format!(
            "INSERT INTO meetings (id, title, status, created_at, updated_at) VALUES
                 ('old', 'Old', 'ready', {old}, 0), ('new', 'New', 'ready', {new}, 0), ('busy', 'Busy', 'transcribing', {old}, 0),
                 ('raw', 'Not transcribed', 'captured', {old}, 0);
             INSERT INTO transcripts (meeting_id, text, created_at) VALUES ('old', 't', 0), ('new', 't', 0), ('busy', 't', 0);
             INSERT INTO assets (id, kind, path, meeting_id, created_at) VALUES
                 ('r-old', 'recording', 'recordings/old.wav', 'old', {old}),
                 ('r-new', 'recording', 'recordings/new.wav', 'new', {old}),
                 ('r-busy', 'recording', 'recordings/busy.wav', 'busy', {old}),
                 ('r-raw', 'recording', 'recordings/raw.wav', 'raw', {old});
             INSERT INTO assets (id, kind, path, created_at) VALUES ('unclaimed', 'image', 'images/u.png', {old});
             INSERT INTO chats (id, title, created_at, last_message_at) VALUES ('c-old', 'C', 0, {old}), ('c-new', 'C', 0, {new});
             INSERT INTO dictations (id, text, created_at) VALUES ('d-old', 'x', {old}), ('d-new', 'y', {new});
             INSERT INTO todos (id, meeting_id, text, source, created_at) VALUES ('t-old', 'old', 'Send it', 'ai', 0);"
        ))
        .unwrap();
    }

    fn ids(conn: &Connection, table: &str) -> Vec<String> {
        conn.prepare(&format!("SELECT id FROM {table} ORDER BY id"))
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    #[test]
    fn expired_items_go_and_busy_meetings_stay_while_idle_untranscribed_ones_go() {
        let conn = open_test_db();
        seed(&conn);
        let keep = HashMap::from([
            ("meetings".to_string(), 30),
            ("chats".to_string(), 30),
            ("dictations".to_string(), 30),
        ]);
        let (result, mut removed) = purge_expired(&conn, &keep, NOW).unwrap();
        removed.meetings.sort();
        assert_eq!(ids(&conn, "meetings"), vec!["busy", "new"]);
        assert_eq!(ids(&conn, "chats"), vec!["c-new"]);
        assert_eq!(ids(&conn, "dictations"), vec!["d-new"]);
        assert_eq!(removed.meetings, vec![MeetingId::from("old"), MeetingId::from("raw")]);
        assert_eq!(removed.dictations, vec!["d-old"]);
        assert_eq!(
            removed.todo_ids,
            vec!["t-old"],
            "a meeting's to-dos are announced with it"
        );
        assert_eq!(result.chat_ids, vec![SessionId::from("c-old")]);
        assert_eq!((result.meetings, result.chats, result.dictations), (2, 1, 1));
        // The next to come due: the new meeting, chat and dictation, all made 5 days ago, kept 30.
        assert_eq!(result.next_due_at, Some(NOW + 25 * DAY_MS));
    }

    #[test]
    fn a_tail_cut_removes_audio_but_keeps_its_meeting_and_never_touches_busy_untranscribed_or_unclaimed_files() {
        let conn = open_test_db();
        seed(&conn);
        let keep = HashMap::from([("recording".to_string(), 30), ("image".to_string(), 0)]);
        let (result, removed) = purge_expired(&conn, &keep, NOW).unwrap();
        assert_eq!(ids(&conn, "assets"), vec!["r-busy", "r-raw", "unclaimed"]);
        assert_eq!(
            removed.asset_kinds,
            vec!["recording"],
            "only a kind that lost a file is announced"
        );
        assert_eq!(ids(&conn, "meetings"), vec!["busy", "new", "old", "raw"]);
        assert_eq!(result.assets, 2);
        let queued: i64 = conn
            .query_row("SELECT COUNT(*) FROM purge_queue WHERE kind = 'file'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(queued, 2, "each removed recording queues its file");
        let stamped: Vec<String> = conn
            .prepare("SELECT id FROM meetings WHERE audio_removed_at IS NOT NULL ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(stamped, vec!["new", "old"], "a meeting whose audio went says so");
    }

    #[test]
    fn an_empty_class_still_arms_a_timer_a_keep_period_out() {
        let conn = open_test_db();
        let (result, _) = purge_expired(&conn, &HashMap::from([("chats".to_string(), 30)]), NOW).unwrap();
        assert_eq!(result.next_due_at, Some(NOW + 30 * DAY_MS));
    }

    #[test]
    fn keeping_forever_removes_nothing_and_arms_no_timer() {
        let conn = open_test_db();
        seed(&conn);
        let (result, removed) = purge_expired(&conn, &HashMap::new(), NOW).unwrap();
        assert_eq!(removed, Removed::default());
        assert_eq!(result.next_due_at, None);
        assert_eq!(ids(&conn, "meetings").len(), 4);
    }
}
