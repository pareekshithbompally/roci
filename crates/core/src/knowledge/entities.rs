//! Entities: found or created by name, removed with their last link, and read with everything known about them.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::graph::{query_ids, query_rows, run_cypher};
use super::{EntityId, EntityRef, MAX_NAME_CHARS, check_text, find_label};
use crate::meetings::MeetingId;
use crate::{Error, Result, new_id};

/// Most entities one find returns.
const MAX_FOUND: i64 = 50;

/// The entity's name (trimmed) and graph label, when it is a valid one.
pub(super) fn check_entity(entity: &EntityRef) -> Result<(String, &'static str)> {
    Ok((
        check_text(&entity.name, MAX_NAME_CHARS, "name")?,
        find_label(&entity.entity_type)?,
    ))
}

/// The entity's id: the one of this kind with this name (any case), or a new one.
pub(crate) fn find_or_create_entity(conn: &Connection, entity: &EntityRef, now: i64) -> Result<EntityId> {
    let (name, label) = check_entity(entity)?;
    merge_entity(conn, &name, label, &entity.entity_type, now)
}

/// The id of the entity `label` + `name` (any case), created when new; `name` and `label` already checked.
pub(super) fn merge_entity(conn: &Connection, name: &str, label: &str, kind: &str, now: i64) -> Result<EntityId> {
    let found = query_ids(
        conn,
        &format!(
            "MERGE (e:{label} {{key: $key}})
             ON CREATE SET e.id = $id, e.name = $name, e.kind = $kind, e.created_at = $now
             SET e.updated_at = $now
             RETURN e.id AS id"
        ),
        json!({ "key": name.to_lowercase(), "id": new_id(), "name": name, "kind": kind, "now": now }),
    )?;
    found
        .into_iter()
        .next()
        .map(EntityId)
        .ok_or_else(|| Error::Internal("Entity not saved".into()))
}

/// The entities among `among` that nothing links to any more (only those a change touched are looked at).
pub(crate) fn delete_orphans(conn: &Connection, among: &[String]) -> Result<()> {
    if among.is_empty() {
        return Ok(());
    }
    run_cypher(
        conn,
        "MATCH (e) WHERE e.id IN $ids AND e.kind IS NOT NULL AND NOT (e)--() DELETE e",
        json!({ "ids": among }),
    )?;
    Ok(())
}

/// An entity as find lists it: what it is, and how many meetings discussed it.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct EntityHit {
    pub id: EntityId,
    pub name: String,
    pub entity_type: String,
    pub meetings: i64,
}

/// A relation of an entity's, seen from it: `outgoing` when it is the subject ("Priya leads Q3 Launch").
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct EntityRelation {
    pub relation: String,
    pub other: String,
    pub other_type: String,
    pub outgoing: bool,
    /// The meeting that stated it.
    pub meeting_id: MeetingId,
}

/// A meeting that discussed an entity, as `meetings` has it now.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct MeetingRef {
    pub id: MeetingId,
    pub title: String,
    pub created_at: i64,
}

/// Everything the graph holds about one entity: the user's approved facts, its relations, the meetings that discussed it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct EntityDetail {
    pub entity: EntityHit,
    pub facts: Vec<String>,
    pub relations: Vec<EntityRelation>,
    /// Newest first.
    pub meetings: Vec<MeetingRef>,
}

/// Entities whose name contains `query` (any case; all when empty), most discussed first, then the most recent.
pub fn find_entities(conn: &Connection, query: &str, limit: i64) -> Result<Vec<EntityHit>> {
    query_rows(
        conn,
        "MATCH (e) WHERE e.kind IS NOT NULL AND e.key CONTAINS $query
         OPTIONAL MATCH (m:Meeting)-[:DISCUSSED]->(e)
         RETURN e.id AS id, e.name AS name, e.kind AS entity_type, count(m) AS meetings, e.updated_at AS updated_at
         ORDER BY meetings DESC, updated_at DESC LIMIT $limit",
        json!({ "query": query.trim().to_lowercase(), "limit": limit.clamp(1, MAX_FOUND) }),
    )
}

/// The meetings with these ids, newest first, read from `meetings` (titles there are current; the graph holds only ids).
pub(super) fn list_meetings_by_id(conn: &Connection, ids: &[String]) -> Result<Vec<MeetingRef>> {
    let ids = serde_json::to_string(ids)?;
    let rows = conn
        .prepare(
            "SELECT id, title, created_at FROM meetings WHERE id IN (SELECT value FROM json_each(?1)) ORDER BY created_at DESC",
        )?
        .query_map([ids], |r| {
            Ok(MeetingRef {
                id: r.get(0)?,
                title: r.get(1)?,
                created_at: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// Everything about the entity with this id; none when there is no such entity.
pub fn get_entity(conn: &Connection, id: &EntityId) -> Result<Option<EntityDetail>> {
    let params = json!({ "id": id });
    let Some(entity) = query_rows::<EntityHit>(
        conn,
        "MATCH (e {id: $id}) WHERE e.kind IS NOT NULL OPTIONAL MATCH (m:Meeting)-[:DISCUSSED]->(e)
         RETURN e.id AS id, e.name AS name, e.kind AS entity_type, count(m) AS meetings",
        params.clone(),
    )?
    .pop() else {
        return Ok(None);
    };
    #[derive(Deserialize)]
    struct Text {
        text: String,
    }
    let facts = query_rows::<Text>(
        conn,
        "MATCH (f:Fact)-[:ABOUT]->({id: $id}) RETURN f.text AS text ORDER BY f.updated_at DESC",
        params.clone(),
    )?;
    let mut relations: Vec<EntityRelation> = query_rows(
        conn,
        "MATCH ({id: $id})-[r:RELATES]->(o) RETURN r.type AS relation, o.name AS other, o.kind AS other_type, true AS outgoing, r.source AS meeting_id",
        params.clone(),
    )?;
    relations.extend(query_rows::<EntityRelation>(
        conn,
        "MATCH ({id: $id})<-[r:RELATES]-(o) RETURN r.type AS relation, o.name AS other, o.kind AS other_type, false AS outgoing, r.source AS meeting_id",
        params.clone(),
    )?);
    let ids = query_ids(
        conn,
        "MATCH (m:Meeting)-[:DISCUSSED]->({id: $id}) RETURN m.id AS id",
        params,
    )?;
    let meetings = list_meetings_by_id(conn, &ids)?;
    Ok(Some(EntityDetail {
        entity,
        facts: facts.into_iter().map(|f| f.text).collect(),
        relations,
        meetings,
    }))
}
