//! The upgrade to v36: names only heard in a meeting leave the graph and stay with their meeting.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use serde::Deserialize;
use serde_json::json;

use super::entities::delete_entity;
use super::graph::{query_ids, query_rows, run_cypher};
use super::profiles::{USER_SOURCE, list_kept};
use crate::Result;

/// A meeting's link to an entity, by the name the meeting used.
#[derive(Deserialize)]
struct Said {
    meeting: String,
    name: Option<String>,
    id: String,
    kind: String,
    key: String,
    own_name: String,
}

/// Moves what every meeting heard into its own tables, then removes the entities the user has nothing to do with.
pub(crate) fn separate_heard_names(conn: &Connection) -> Result<()> {
    let kept = list_people_kept(conn)?;
    let written = list_written_names(conn)?;
    let said: Vec<Said> = query_rows(
        conn,
        "MATCH (m:Meeting)-[r:DISCUSSED]->(e)
         RETURN m.id AS meeting, r.name AS name, e.id AS id, e.kind AS kind, e.key AS key, e.name AS own_name",
        json!({}),
    )?;
    let mut heard_as: HashMap<(String, String), String> = HashMap::new();
    for link in said {
        let key = link.name.unwrap_or_else(|| link.key.clone());
        let other = written
            .get(&(link.kind.clone(), key.clone()))
            .filter(|(id, _)| *id == link.id);
        let name = if key == link.key {
            &link.own_name
        } else {
            other.map_or(&key, |(_, name)| name)
        };
        // A name that isn't one of its own meant it in this meeting only: that stays as if the user had said so.
        let chosen = (kept.contains(&link.id) && key != link.key && other.is_none()).then_some(&link.id);
        conn.execute(
            "INSERT OR IGNORE INTO meeting_names (meeting_id, kind, name_key, name, entity_id, by_user)
             SELECT ?1, ?2, ?3, ?4, ?5, ?5 IS NOT NULL WHERE EXISTS (SELECT 1 FROM meetings WHERE id = ?1)",
            rusqlite::params![link.meeting, link.kind, key, name, chosen],
        )?;
        heard_as.entry((link.meeting, link.id)).or_insert(key);
    }
    move_relations(conn, &heard_as)?;
    for id in query_ids(conn, "MATCH (e) WHERE e.kind IS NOT NULL RETURN e.id AS id", json!({}))? {
        if !kept.contains(&id) {
            delete_entity(conn, &id)?;
        }
    }
    run_cypher(conn, "MATCH (m:Meeting) WHERE NOT (m)--() DELETE m", json!({}))?;
    Ok(())
}

/// Keeps the relations each meeting stated, between the names it used.
fn move_relations(conn: &Connection, heard_as: &HashMap<(String, String), String>) -> Result<()> {
    #[derive(Deserialize)]
    struct Stated {
        from_id: String,
        relation: String,
        to_id: String,
        meeting: String,
    }
    let stated: Vec<Stated> = query_rows(
        conn,
        "MATCH (a)-[r:RELATES]->(b) RETURN a.id AS from_id, r.type AS relation, b.id AS to_id, r.source AS meeting",
        json!({}),
    )?;
    for link in stated {
        let end = |id: String| heard_as.get(&(link.meeting.clone(), id));
        let (Some(from), Some(to)) = (end(link.from_id), end(link.to_id)) else {
            continue;
        };
        conn.execute(
            "INSERT OR IGNORE INTO meeting_relations (meeting_id, from_key, relation, to_key)
             SELECT ?1, ?2, ?3, ?4 WHERE EXISTS (SELECT 1 FROM meetings WHERE id = ?1)",
            rusqlite::params![link.meeting, from, link.relation, to],
        )?;
    }
    Ok(())
}

/// Who stays: the user, cards they filled in, who was invited, whom a memory is about, where they put someone, and who has other names.
fn list_people_kept(conn: &Connection) -> Result<HashSet<String>> {
    let mut kept: HashSet<String> = list_kept(conn)?.into_iter().collect();
    for (cypher, params) in [
        ("MATCH (:Meeting)-[:INVITED]->(e) RETURN DISTINCT e.id AS id", json!({})),
        ("MATCH (:Fact)-[:ABOUT]->(e) RETURN DISTINCT e.id AS id", json!({})),
        (
            "MATCH ()-[:RELATES {source: $source}]->(e) RETURN DISTINCT e.id AS id",
            json!({ "source": USER_SOURCE }),
        ),
    ] {
        kept.extend(query_ids(conn, cypher, params)?);
    }
    kept.extend(list_written_names(conn)?.into_values().map(|(id, _)| id));
    Ok(kept)
}

/// Every other name, by its kind and key: whose it is and how it was written.
fn list_written_names(conn: &Connection) -> Result<HashMap<(String, String), (String, String)>> {
    Ok(conn
        .prepare("SELECT kind, name_key, entity_id, COALESCE(name, name_key) FROM entity_names")?
        .query_map([], |row| Ok(((row.get(0)?, row.get(1)?), (row.get(2)?, row.get(3)?))))?
        .collect::<rusqlite::Result<_>>()?)
}
