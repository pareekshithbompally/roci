//! Entities: merged when two are the same, and removed with their last link.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::EntityId;
use super::graph::{ABOUT, DISCUSSED, INVITED, RELATES, link_nodes, query_ids, query_rows, run_cypher};
use super::names::add_other_name;
use crate::meetings::MeetingId;
use crate::{Error, Result};

/// Removes the entities among `among` that nothing links to any more, with their other names.
pub(crate) fn delete_orphans(conn: &Connection, among: &[String]) -> Result<()> {
    if among.is_empty() {
        return Ok(());
    }
    let orphans = query_ids(
        conn,
        "MATCH (e) WHERE e.id IN $ids AND e.kind IS NOT NULL AND NOT (e)--() RETURN e.id AS id",
        json!({ "ids": among }),
    )?;
    for id in &orphans {
        run_cypher(conn, "MATCH (e {id: $id}) DELETE e", json!({ "id": id }))?;
        conn.execute("DELETE FROM entity_names WHERE entity_id = ?1", [id])?;
        conn.execute("DELETE FROM merged_entities WHERE entity_id = ?1", [id])?;
    }
    Ok(())
}

/// Moves every link of `from` to `to`, each kept once and none to itself.
pub(crate) fn move_links(conn: &Connection, from: &EntityId, to: &EntityId) -> Result<()> {
    #[derive(Deserialize)]
    struct Link {
        source: String,
        target: String,
        link: String,
        name: Option<String>,
        relation: Option<String>,
        stated_by: Option<String>,
    }
    let links: Vec<Link> = query_rows(
        conn,
        "MATCH (a)-[r]->(b) WHERE a.id = $id OR b.id = $id
         RETURN a.id AS source, b.id AS target, type(r) AS link, r.name AS name, r.type AS relation, r.source AS stated_by",
        json!({ "id": from }),
    )?;
    let moved = |id: String| if id == from.0 { to.0.clone() } else { id };
    for link in links {
        let (source, target) = (moved(link.source), moved(link.target));
        if source == target {
            continue;
        }
        let pattern = match link.link.as_str() {
            "DISCUSSED" => DISCUSSED,
            "INVITED" => INVITED,
            "RELATES" => RELATES,
            "ABOUT" => ABOUT,
            other => return Err(Error::Internal(format!("unknown link {other}"))),
        };
        let params = json!({ "name": link.name, "type": link.relation, "source": link.stated_by });
        link_nodes(conn, &source, &target, pattern, params)?;
    }
    run_cypher(conn, "MATCH ({id: $id})-[r]-() DELETE r", json!({ "id": from }))?;
    Ok(())
}

/// Makes `other` the same entity as `keep`: its links and names move, and later summaries follow them.
pub fn merge_entities(conn: &Connection, keep: &EntityId, other: &EntityId) -> Result<()> {
    #[derive(Deserialize)]
    struct Named {
        key: String,
        kind: String,
    }
    let tx = conn.unchecked_transaction()?;
    let find = |id: &EntityId| -> Result<Named> {
        query_rows(
            &tx,
            "MATCH (e {id: $id}) WHERE e.kind IS NOT NULL RETURN e.key AS key, e.kind AS kind",
            json!({ "id": id }),
        )?
        .pop()
        .ok_or_else(|| Error::NotFound("That entity is no longer there".into()))
    };
    let (kept, merged) = (find(keep)?, find(other)?);
    if keep == other || kept.kind != merged.kind {
        return Err(Error::InvalidInput("Only two of the same kind can be the same".into()));
    }
    move_links(&tx, other, keep)?;
    run_cypher(&tx, "MATCH (e {id: $id}) DELETE e", json!({ "id": other }))?;
    tx.execute(
        "UPDATE entity_names SET entity_id = ?1 WHERE entity_id = ?2",
        rusqlite::params![keep, other],
    )?;
    add_other_name(&tx, &merged.kind, &merged.key, keep)?;
    tx.execute(
        "UPDATE merged_entities SET entity_id = ?1 WHERE entity_id = ?2",
        rusqlite::params![keep, other],
    )?;
    tx.execute(
        "INSERT INTO merged_entities (id, entity_id) VALUES (?1, ?2)",
        rusqlite::params![other, keep],
    )?;
    tx.commit()?;
    Ok(())
}

/// An entity as lists show it: what it is, and how many meetings discussed it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct EntityHit {
    pub id: EntityId,
    pub name: String,
    pub entity_type: String,
    pub meetings: i64,
}

/// A meeting that discussed an entity, as `meetings` has it now.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct MeetingRef {
    pub id: MeetingId,
    pub title: String,
    pub created_at: i64,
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
