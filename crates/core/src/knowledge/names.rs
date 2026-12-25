//! Names: the one way a name becomes an entity, and the other names an entity goes by.

use rusqlite::{Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::json;

use super::graph::{query_ids, query_rows, run_cypher};
use super::{EntityId, EntityRef, MAX_NAME_CHARS, PERSON, check_text, find_label};
use crate::{Error, Result, collapse_spaces, new_id};

/// What a summary calls the user: never an entity of its own, only another name of the person the user said they are.
pub(super) const SELF_NAME: &str = "you";

/// A name (normalized) and the entity it means.
#[derive(Deserialize)]
pub(super) struct NamedId {
    pub name: String,
    pub id: EntityId,
}

/// A name as every lookup compares it: single spaces, lower case.
pub(crate) fn normalize_name(name: &str) -> String {
    collapse_spaces(name).to_lowercase()
}

/// The entity of `kind` that also goes by `name`.
pub(super) fn find_by_other_name(conn: &Connection, kind: &str, name: &str) -> Result<Option<EntityId>> {
    Ok(conn
        .query_row(
            "SELECT entity_id FROM entity_names WHERE kind = ?1 AND name_key = ?2",
            [kind, &normalize_name(name)],
            |row| row.get(0),
        )
        .optional()?)
}

/// The entity of `kind` this name already means: by its other names, then its own. The one lookup of a name.
pub(super) fn find_entity(conn: &Connection, kind: &str, name: &str) -> Result<Option<EntityId>> {
    if let Some(id) = find_by_other_name(conn, kind, name)? {
        return Ok(Some(id));
    }
    let found = query_ids(
        conn,
        "MATCH (e {key: $key, kind: $kind}) RETURN e.id AS id",
        json!({ "key": normalize_name(name), "kind": kind }),
    )?;
    Ok(found.into_iter().next().map(EntityId))
}

/// The entity `id` is now: itself, or the one it was merged into (a saved reply still cites the id it had).
pub(super) fn find_current_id(conn: &Connection, id: &EntityId) -> Result<EntityId> {
    let merged = conn
        .query_row("SELECT entity_id FROM merged_entities WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .optional()?;
    Ok(merged.unwrap_or_else(|| id.clone()))
}

/// Whether this names the user, whom a memory is about when it names no one.
pub(crate) fn is_self(entity: &EntityRef) -> bool {
    entity.entity_type == PERSON && normalize_name(&entity.name) == SELF_NAME
}

/// The person the user said they are.
pub(super) fn find_self(conn: &Connection) -> Result<Option<EntityId>> {
    find_by_other_name(conn, PERSON, SELF_NAME)
}

/// The other names an entity goes by, as they were written (that it is the user is no name).
pub(super) fn list_other_names(conn: &Connection, id: &EntityId) -> Result<Vec<String>> {
    Ok(conn
        .prepare(
            "SELECT COALESCE(name, name_key) FROM entity_names WHERE entity_id = ?1 AND name_key <> ?2 ORDER BY name_key",
        )?
        .query_map([id.as_str(), SELF_NAME], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

/// Every name that means a person; where two do, the other name comes last and wins.
pub(super) fn list_person_names(conn: &Connection) -> Result<Vec<NamedId>> {
    let mut names: Vec<NamedId> = query_rows(conn, "MATCH (p:Person) RETURN p.key AS name, p.id AS id", json!({}))?;
    let other = conn
        .prepare("SELECT name_key, entity_id FROM entity_names WHERE kind = ?1")?
        .query_map([PERSON], |row| {
            Ok(NamedId {
                name: row.get(0)?,
                id: row.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    names.extend(other);
    Ok(names)
}

/// Makes `name` another name of the entity; it stops being anyone else's.
pub(super) fn add_other_name(conn: &Connection, kind: &str, name: &str, id: &EntityId) -> Result<()> {
    conn.execute(
        "INSERT INTO entity_names (kind, name_key, entity_id, name) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (kind, name_key) DO UPDATE SET entity_id = excluded.entity_id, name = COALESCE(name, excluded.name)",
        rusqlite::params![kind, normalize_name(name), id, collapse_spaces(name)],
    )?;
    Ok(())
}

/// Whether the user removed who goes by `name` from People.
pub(super) fn is_dismissed(conn: &Connection, kind: &str, name: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM dismissed_names WHERE kind = ?1 AND name_key = ?2)",
        [kind, &normalize_name(name)],
        |row| row.get(0),
    )?)
}

/// Notes that the user removed who goes by `name`: an invitation doesn't bring them back.
pub(super) fn dismiss_name(conn: &Connection, kind: &str, name: &str) -> Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO dismissed_names (kind, name_key) VALUES (?1, ?2)",
        [kind, &normalize_name(name)],
    )?;
    Ok(())
}

/// Forgets that `name` was removed: the user wants it again.
pub(super) fn restore_name(conn: &Connection, kind: &str, name: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM dismissed_names WHERE kind = ?1 AND name_key = ?2",
        [kind, &normalize_name(name)],
    )?;
    Ok(())
}

/// Makes "you" mean this person.
pub(super) fn name_self(conn: &Connection, person: &EntityId) -> Result<()> {
    if query_ids(
        conn,
        "MATCH (p:Person {id: $id}) RETURN p.id AS id",
        json!({ "id": person }),
    )?
    .is_empty()
    {
        return Err(Error::NotFound("That person is no longer there".into()));
    }
    add_other_name(conn, PERSON, SELF_NAME, person)
}

/// Notes that an entity came up at `now`, so lists put it among the recent.
pub(super) fn mark_seen(conn: &Connection, id: EntityId, now: i64) -> Result<EntityId> {
    run_cypher(
        conn,
        "MATCH (e {id: $id}) SET e.updated_at = $now",
        json!({ "id": id, "now": now }),
    )?;
    Ok(id)
}

/// The entity this name means (`find_entity`), created when new; `admit_entity` is the way in that links its meetings too.
pub(crate) fn resolve_entity(conn: &Connection, entity: &EntityRef, now: i64) -> Result<EntityId> {
    let name = check_text(&entity.name, MAX_NAME_CHARS, "name")?;
    let kind = entity.entity_type.as_str();
    let label = find_label(kind)?;
    if let Some(id) = find_entity(conn, kind, &name)? {
        return mark_seen(conn, id, now);
    }
    let key = normalize_name(&name);
    if key == SELF_NAME {
        return Err(Error::InvalidInput("\"You\" isn't a name".into()));
    }
    query_ids(
        conn,
        &format!(
            "MERGE (e:{label} {{key: $key}})
             ON CREATE SET e.id = $id, e.name = $name, e.kind = $kind, e.created_at = $now
             SET e.updated_at = $now
             RETURN e.id AS id"
        ),
        json!({ "key": key, "id": new_id(), "name": name, "kind": kind, "now": now }),
    )?
    .into_iter()
    .next()
    .map(EntityId)
    .ok_or_else(|| Error::Internal("Entity not saved".into()))
}

/// The one full name among `names` (normalized) that the first name `first` stands for; none when several do.
pub(super) fn find_full_name<'a>(first: &str, names: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let mut full =
        names.filter(|name| first != SELF_NAME && name.split_once(' ').is_some_and(|(given, _)| given == first));
    let found = full.next()?;
    full.all(|other| other == found).then_some(found)
}
