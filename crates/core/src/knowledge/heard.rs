//! The names a meeting's summary heard: kept with the meeting, whoever they are. Hearing one never adds anyone to People.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::entities::{MeetingRef, list_meetings_by_id};
use super::graph::query_rows;
use super::meetings::{MeetingKnowledge, RelationRef, link_meeting};
use super::names::{SELF_NAME, find_current_id, find_full_name, normalize_name, restore_name};
use super::pages::{OwnedTodo, list_owned_todos};
use super::profiles::{EntityEdit, EntityProfile, SavedEntity, read_kind, save_card};
use super::{EntityId, EntityRef, MAX_MEETING_ENTITIES, MAX_NAME_CHARS, PERSON, check_text, find_label};
use crate::meetings::MeetingId;
use crate::transcription::respell_name;
use crate::{Error, Result, collapse_spaces};

/// Most relations kept from one meeting; the rest of a runaway answer is dropped.
const MAX_RELATIONS: usize = 24;
/// Most names one list returns.
const MAX_HEARD: usize = 500;

/// A name a meeting heard, and what the user said about it.
#[derive(Debug, Clone)]
pub(super) struct HeardRow {
    pub(super) kind: String,
    pub(super) key: String,
    pub(super) name: String,
    /// Who the user said it is; none with `by_user`: no one of theirs.
    pub(super) entity_id: Option<EntityId>,
    pub(super) by_user: bool,
}

/// A name that is in no one's card, over the meetings that heard it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct HeardName {
    pub name: String,
    pub entity_type: String,
    pub meetings: i64,
    pub last_meeting: MeetingRef,
    /// Open to-dos that name them as the owner.
    pub open_todos: i64,
}

/// The names a meeting's current summary heard, in its order.
pub(super) fn list_heard(conn: &Connection, meeting_id: &MeetingId) -> Result<Vec<HeardRow>> {
    Ok(conn
        .prepare_cached(
            "SELECT kind, name_key, name, entity_id, by_user FROM meeting_names
             WHERE meeting_id = ?1 AND heard = 1 ORDER BY rowid",
        )?
        .query_map([meeting_id], |row| {
            Ok(HeardRow {
                kind: row.get(0)?,
                key: row.get(1)?,
                name: row.get(2)?,
                entity_id: row.get(3)?,
                by_user: row.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

/// The relations a meeting stated between its names (each end as `normalize_name` has it).
pub(super) fn list_heard_relations(conn: &Connection, meeting_id: &MeetingId) -> Result<Vec<RelationRef>> {
    Ok(conn
        .prepare_cached(
            "SELECT from_key, relation, to_key FROM meeting_relations WHERE meeting_id = ?1 ORDER BY rowid",
        )?
        .query_map([meeting_id], |row| {
            Ok(RelationRef {
                from: row.get(0)?,
                relation: row.get(1)?,
                to: row.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

/// What a meeting's current summary heard, as a kept version stores it.
pub(crate) fn read_meeting_knowledge(conn: &Connection, meeting_id: &MeetingId) -> Result<MeetingKnowledge> {
    let entities = list_heard(conn, meeting_id)?.into_iter().map(|row| EntityRef {
        name: row.name,
        entity_type: row.kind,
    });
    Ok(MeetingKnowledge {
        entities: entities.collect(),
        relations: list_heard_relations(conn, meeting_id)?,
    })
}

/// Replaces what a meeting heard; what the user said about a name outlasts the summary that heard it.
pub(super) fn save_heard(conn: &Connection, meeting_id: &MeetingId, knowledge: &MeetingKnowledge) -> Result<()> {
    conn.execute("DELETE FROM meeting_relations WHERE meeting_id = ?1", [meeting_id])?;
    conn.execute(
        "DELETE FROM meeting_names WHERE meeting_id = ?1 AND by_user = 0",
        [meeting_id],
    )?;
    conn.execute("UPDATE meeting_names SET heard = 0 WHERE meeting_id = ?1", [meeting_id])?;
    let mut keys = HashSet::new();
    for entity in knowledge.entities.iter().take(MAX_MEETING_ENTITIES) {
        // A model's slip mustn't lose its summary.
        let (Ok(name), Ok(_)) = (
            check_text(&entity.name, MAX_NAME_CHARS, "name"),
            find_label(&entity.entity_type),
        ) else {
            continue;
        };
        let key = normalize_name(&name);
        conn.execute(
            "INSERT INTO meeting_names (meeting_id, kind, name_key, name) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (meeting_id, kind, name_key) DO UPDATE SET name = excluded.name, heard = 1",
            rusqlite::params![meeting_id, entity.entity_type, key, collapse_spaces(&name)],
        )?;
        keys.insert(key);
    }
    for relation in knowledge.relations.iter().take(MAX_RELATIONS) {
        let (from, to) = (normalize_name(&relation.from), normalize_name(&relation.to));
        let Ok(name) = check_text(&relation.relation, MAX_NAME_CHARS, "relation") else {
            continue;
        };
        if from != to && keys.contains(&from) && keys.contains(&to) {
            conn.execute(
                "INSERT OR IGNORE INTO meeting_relations (meeting_id, from_key, relation, to_key) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![meeting_id, from, name, to],
            )?;
        }
    }
    Ok(())
}

/// The full name in the same meeting that this row's first name stands for.
pub(super) fn find_full_row<'a>(rows: &'a [HeardRow], row: &HeardRow) -> Option<&'a HeardRow> {
    let people = || rows.iter().filter(|other| other.kind == PERSON);
    let full = find_full_name(&row.key, people().map(|other| other.key.as_str())).filter(|_| row.kind == PERSON)?;
    people().find(|other| other.key == full)
}

/// The meetings whose summary heard one of `keys` as a `kind`.
pub(super) fn list_meetings_hearing(conn: &Connection, kind: &str, keys: &[String]) -> Result<Vec<MeetingId>> {
    if keys.is_empty() {
        return Ok(Vec::new());
    }
    Ok(conn
        .prepare_cached(
            "SELECT DISTINCT meeting_id FROM meeting_names
             WHERE kind = ?1 AND heard = 1 AND name_key IN (SELECT value FROM json_each(?2))",
        )?
        .query_map([kind, &serde_json::to_string(keys)?], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

/// Writes who the user said a name is, in this meeting only.
fn choose(conn: &Connection, meeting_id: &MeetingId, kind: &str, key: &str, id: Option<&EntityId>) -> Result<()> {
    let changed = conn.execute(
        "UPDATE meeting_names SET entity_id = ?4, by_user = 1
         WHERE meeting_id = ?1 AND kind = ?2 AND name_key = ?3 AND heard = 1",
        rusqlite::params![meeting_id, kind, key, id],
    )?;
    if changed == 0 {
        return Err(Error::NotFound("That name is no longer in this meeting".into()));
    }
    Ok(())
}

/// A name as one meeting heard it, with what the user said about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct HeardIn {
    pub name: String,
    pub meeting: MeetingRef,
    /// The user said who it is here: `entity_id`, or no one.
    pub by_user: bool,
    pub entity_id: Option<EntityId>,
}

/// `heard` as the meeting has it now; none when the meeting is gone or didn't hear it.
pub fn find_heard_in(conn: &Connection, meeting_id: &MeetingId, heard: &EntityRef) -> Result<Option<HeardIn>> {
    let key = normalize_name(&heard.name);
    let Some(meeting) = list_meetings_by_id(conn, std::slice::from_ref(&meeting_id.0))?.pop() else {
        return Ok(None);
    };
    let row = list_heard(conn, meeting_id)?
        .into_iter()
        .find(|row| row.kind == heard.entity_type && row.key == key);
    Ok(row.map(|row| HeardIn {
        name: row.name,
        meeting,
        by_user: row.by_user,
        entity_id: row.entity_id,
    }))
}

/// Says who a name in one meeting is: `target`, or a new card by that name. Elsewhere the same name may be someone else.
pub fn link_name(
    conn: &Connection,
    meeting_id: &MeetingId,
    heard: &EntityRef,
    target: Option<&EntityId>,
    now: i64,
) -> Result<EntityId> {
    let (kind, key) = (heard.entity_type.as_str(), normalize_name(&heard.name));
    let tx = conn.unchecked_transaction()?;
    let row = list_heard(&tx, meeting_id)?
        .into_iter()
        .find(|row| row.kind == kind && row.key == key)
        .ok_or_else(|| Error::NotFound("That name is no longer in this meeting".into()))?;
    let id = match target {
        Some(id) => find_current_id(&tx, id)?,
        None => add_card(&tx, &row, now)?,
    };
    if read_kind(&tx, &id)? != kind {
        return Err(Error::InvalidInput("A name links to a card of its own kind".into()));
    }
    choose(&tx, meeting_id, kind, &key, Some(&id))?;
    restore_name(&tx, kind, &key)?;
    link_meeting(&tx, meeting_id)?;
    tx.commit()?;
    Ok(id)
}

/// A card by a heard name, or the one that goes by it already.
fn add_card(conn: &Connection, row: &HeardRow, now: i64) -> Result<EntityId> {
    let edit = EntityEdit {
        id: None,
        entity_type: row.kind.clone(),
        profile: EntityProfile {
            name: row.name.clone(),
            ..EntityProfile::default()
        },
        is_self: false,
        combine: false,
    };
    match save_card(conn, edit, now)? {
        SavedEntity::Saved(id) => Ok(id),
        SavedEntity::Known(known) => known
            .into_iter()
            .next()
            .map(|hit| hit.id)
            .ok_or_else(|| Error::Internal("Card not saved".into())),
    }
}

/// Says the names a meeting links to `id` are no one of the user's there.
pub fn unlink_entity(conn: &Connection, meeting_id: &MeetingId, id: &EntityId) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    let id = find_current_id(&tx, id)?;
    let linked = list_linked_names(&tx, Some(meeting_id))?;
    let rows = list_heard(&tx, meeting_id)?;
    for row in &rows {
        let means = linked.get(&(meeting_id.clone(), row.kind.clone(), row.key.clone()));
        // A first name follows the full name it stands for, unless the user said who it is.
        if means == Some(&id) && (row.by_user || find_full_row(&rows, row).is_none()) {
            choose(&tx, meeting_id, &row.kind, &row.key, None)?;
        }
    }
    link_meeting(&tx, meeting_id)?;
    tx.commit()?;
    Ok(())
}

/// A name as a link writes it: the meeting, the kind and the name.
type LinkedNames = HashMap<(MeetingId, String, String), EntityId>;

/// The names linked to an entity, in one meeting or in all of them.
fn list_linked_names(conn: &Connection, meeting_id: Option<&MeetingId>) -> Result<LinkedNames> {
    #[derive(Deserialize)]
    struct Linked {
        meeting: MeetingId,
        kind: String,
        name: String,
        id: EntityId,
    }
    let meeting = if meeting_id.is_some() {
        "(m:Meeting {id: $id})"
    } else {
        "(m:Meeting)"
    };
    let links: Vec<Linked> = query_rows(
        conn,
        &format!(
            "MATCH {meeting}-[r:DISCUSSED]->(e) RETURN m.id AS meeting, e.kind AS kind, r.name AS name, e.id AS id"
        ),
        json!({ "id": meeting_id }),
    )?;
    Ok(links
        .into_iter()
        .map(|link| ((link.meeting, link.kind, link.name), link.id))
        .collect())
}

/// The names one meeting heard that are in no one's card; a first name shows as the full name it stands for.
pub(super) fn list_mentioned(conn: &Connection, meeting_id: &MeetingId) -> Result<Vec<EntityRef>> {
    let linked = list_linked_names(conn, Some(meeting_id))?;
    let rows = list_heard(conn, meeting_id)?;
    let unlinked = rows.iter().filter(|row| {
        row.key != SELF_NAME
            && !linked.contains_key(&(meeting_id.clone(), row.kind.clone(), row.key.clone()))
            && find_full_row(&rows, row).is_none()
    });
    Ok(unlinked
        .map(|row| EntityRef {
            name: row.name.clone(),
            entity_type: row.kind.clone(),
        })
        .collect())
}

/// A name with the meeting it was heard in.
struct Heard {
    meeting: MeetingRef,
    row: HeardRow,
    /// The user removed someone by this name.
    is_dismissed: bool,
}

/// Every name every meeting heard, the newest meeting's first.
fn list_heard_everywhere(conn: &Connection) -> Result<Vec<Heard>> {
    Ok(conn
        .prepare(
            "SELECT m.id, m.title, m.created_at, n.kind, n.name_key, n.name, n.entity_id, n.by_user,
                    EXISTS (SELECT 1 FROM dismissed_names d WHERE d.kind = n.kind AND d.name_key = n.name_key)
             FROM meeting_names n JOIN meetings m ON m.id = n.meeting_id
             WHERE n.heard = 1 AND n.name_key <> ?1
             ORDER BY m.created_at DESC, n.rowid",
        )?
        .query_map([SELF_NAME], |row| {
            Ok(Heard {
                meeting: MeetingRef {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    created_at: row.get(2)?,
                },
                row: HeardRow {
                    kind: row.get(3)?,
                    key: row.get(4)?,
                    name: row.get(5)?,
                    entity_id: row.get(6)?,
                    by_user: row.get(7)?,
                },
                is_dismissed: row.get(8)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

/// The names in the user's meetings that are in no one's card, matching `query`: most open to-dos, then most meetings, then newest.
pub fn list_heard_names(conn: &Connection, query: &str, limit: usize) -> Result<Vec<HeardName>> {
    let linked = list_linked_names(conn, None)?;
    let mut by_meeting: HashMap<MeetingId, Vec<HeardRow>> = HashMap::new();
    let heard = list_heard_everywhere(conn)?;
    for name in &heard {
        by_meeting
            .entry(name.meeting.id.clone())
            .or_default()
            .push(name.row.clone());
    }
    let mut names: HashMap<(String, String), HeardName> = HashMap::new();
    let mut short_for: HashMap<(MeetingId, String), String> = HashMap::new();
    for Heard {
        meeting,
        row,
        is_dismissed,
    } in heard
    {
        if linked.contains_key(&(meeting.id.clone(), row.kind.clone(), row.key.clone())) {
            continue;
        }
        let rows = by_meeting.get(&meeting.id).map(Vec::as_slice).unwrap_or_default();
        if let Some(full) = find_full_row(rows, &row) {
            short_for.insert((meeting.id, row.key), full.key.clone());
            continue;
        }
        if row.by_user || is_dismissed {
            continue;
        }
        let known = names.entry((row.kind.clone(), row.key)).or_insert_with(|| HeardName {
            name: row.name,
            entity_type: row.kind,
            meetings: 0,
            last_meeting: meeting,
            open_todos: 0,
        });
        known.meetings += 1;
    }
    for owned in list_owned_todos(conn)?.iter().filter(|owned| owned.owner.is_none()) {
        if let Some(name) = names.get_mut(&(PERSON.to_string(), find_owner_key(owned, &short_for))) {
            name.open_todos += 1;
        }
    }
    let query = normalize_name(query);
    let mut names: Vec<HeardName> = names
        .into_iter()
        .filter(|((_, key), _)| key.contains(&query))
        .map(|(_, name)| name)
        .collect();
    names.sort_by(|a, b| {
        let rank = |name: &HeardName| (name.open_todos, name.meetings, name.last_meeting.created_at);
        rank(b).cmp(&rank(a)).then_with(|| a.name.cmp(&b.name))
    });
    names.truncate(limit.min(MAX_HEARD));
    Ok(names)
}

/// The name a to-do's owner goes by: the full name its meeting's first name stands for, else as written.
fn find_owner_key(owned: &OwnedTodo, short_for: &HashMap<(MeetingId, String), String>) -> String {
    let key = normalize_name(owned.todo.owner.as_deref().unwrap_or_default());
    let full = owned
        .todo
        .meeting_id
        .clone()
        .and_then(|id| short_for.get(&(id, key.clone())));
    full.cloned().unwrap_or(key)
}

/// Writes `wrong` as `right` in the names a meeting heard, then links them again. What the user said about one holds for both spellings.
pub(crate) fn respell_heard(conn: &Connection, meeting_id: &MeetingId, wrong: &str, right: &str) -> Result<()> {
    let rows: Vec<(i64, HeardRow)> = conn
        .prepare("SELECT rowid, kind, name_key, name, entity_id, by_user FROM meeting_names WHERE meeting_id = ?1")?
        .query_map([meeting_id], |row| {
            let heard = HeardRow {
                kind: row.get(1)?,
                key: row.get(2)?,
                name: row.get(3)?,
                entity_id: row.get(4)?,
                by_user: row.get(5)?,
            };
            Ok((row.get(0)?, heard))
        })?
        .collect::<rusqlite::Result<_>>()?;
    for (row, old) in rows {
        let (name, count) = respell_name(&old.name, wrong, right);
        if count == 0 {
            continue;
        }
        let new_key = normalize_name(&name);
        if new_key != old.key {
            join_heard(conn, meeting_id, &old.kind, row, &new_key)?;
            for end in ["from_key", "to_key"] {
                conn.execute(
                    &format!("UPDATE OR REPLACE meeting_relations SET {end} = ?3 WHERE meeting_id = ?1 AND {end} = ?2"),
                    rusqlite::params![meeting_id, old.key, new_key],
                )?;
            }
        }
        conn.execute(
            "UPDATE meeting_names SET name_key = ?2, name = ?3 WHERE rowid = ?1",
            rusqlite::params![row, new_key, name],
        )?;
        if new_key != old.key && old.by_user {
            // Restored or made again, a summary may hear the old spelling.
            conn.execute(
                "INSERT INTO meeting_names (meeting_id, kind, name_key, name, entity_id, by_user, heard)
                 VALUES (?1, ?2, ?3, ?4, ?5, 1, 0)",
                rusqlite::params![meeting_id, old.kind, old.key, old.name, old.entity_id],
            )?;
        }
    }
    conn.execute(
        "DELETE FROM meeting_relations WHERE meeting_id = ?1 AND from_key = to_key",
        [meeting_id],
    )?;
    link_meeting(conn, meeting_id)
}

/// Takes the row that has `key` already into `row`, with what the user said about it unless `row` is heard and has its own.
fn join_heard(conn: &Connection, meeting_id: &MeetingId, kind: &str, row: i64, key: &str) -> Result<()> {
    let same: Option<(i64, Option<EntityId>, bool, bool)> = conn
        .query_row(
            "SELECT rowid, entity_id, by_user, heard FROM meeting_names
             WHERE meeting_id = ?1 AND kind = ?2 AND name_key = ?3",
            rusqlite::params![meeting_id, kind, key],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?;
    let Some((other, entity_id, by_user, heard)) = same else {
        return Ok(());
    };
    if by_user {
        conn.execute(
            "UPDATE meeting_names SET entity_id = ?2, by_user = 1 WHERE rowid = ?1 AND (by_user = 0 OR heard = 0)",
            rusqlite::params![row, entity_id],
        )?;
    }
    conn.execute(
        "UPDATE meeting_names SET heard = max(heard, ?2) WHERE rowid = ?1",
        rusqlite::params![row, heard],
    )?;
    conn.execute("DELETE FROM meeting_names WHERE rowid = ?1", [other])?;
    Ok(())
}
