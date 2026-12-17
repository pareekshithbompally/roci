//! Memories: facts about the user, kept as nodes on the knowledge graph.
//!
//! Each memory is a `Fact`, about the user or — through one `ABOUT` relation — about an entity (`knowledge`: shared with
//! what meetings add). Every write is one the user made or approved, in one transaction; an entity nothing links to any
//! more goes with its last link.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::knowledge::graph::{ABOUT, link_nodes, query_ids, query_rows, run_cypher};
use crate::knowledge::{EntityId, EntityRef, check_text, delete_orphans, is_self, resolve_entity};
use crate::settings::personalization::read_personalization;
use crate::settings::values::read_setting_values;
use crate::{Error, Result, define_id};

define_id!(
    /// One memory: a `Fact` node on the knowledge graph.
    MemoryId
);

/// Longest memory, in characters: one fact, not a document.
pub const MAX_MEMORY_CHARS: usize = 500;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MemoryEntityRow {
    pub id: EntityId,
    pub name: String,
    pub entity_type: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MemoryRow {
    pub id: MemoryId,
    pub text: String,
    pub source: String,
    /// The entity it is about; none = about the user.
    pub entity_id: Option<EntityId>,
    pub pinned: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Everything saved, in display order: entities by recency, memories pinned first then by recency.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct MemoryGraph {
    pub entities: Vec<MemoryEntityRow>,
    pub memories: Vec<MemoryRow>,
}

/// A memory to save: a new one (no `id`) or an edit of one; an edit keeps its source and creation time.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MemoryInput {
    pub id: Option<MemoryId>,
    pub text: String,
    pub source: String,
    /// What it is about; none = the user.
    pub about: Option<EntityRef>,
    pub pinned: bool,
}

/// The facts a delete removes, as `f`.
const ONE_FACT: &str = "MATCH (f:Fact {id: $id})";
const EVERY_FACT: &str = "MATCH (f:Fact)";

const MEMORY_FIELDS: &str = "f.id AS id, f.text AS text, f.source AS source, e.id AS entity_id, f.pinned AS pinned, \
                             f.created_at AS created_at, f.updated_at AS updated_at";

/// Whether Memory is on: while it is off, nothing but its settings page reads a fact.
pub fn is_memory_on(conn: &Connection) -> Result<bool> {
    Ok(read_personalization(&read_setting_values(conn)?).memory.enabled)
}

/// Every memory and the entities they are about.
pub fn get_memory_graph(conn: &Connection) -> Result<MemoryGraph> {
    let entities = query_rows(
        conn,
        "MATCH (:Fact)-[:ABOUT]->(e)
         RETURN DISTINCT e.id AS id, e.name AS name, e.kind AS entity_type, e.created_at AS created_at, e.updated_at AS updated_at
         ORDER BY updated_at DESC",
        json!({}),
    )?;
    let memories = query_rows(
        conn,
        &format!(
            "MATCH (f:Fact) OPTIONAL MATCH (f)-[:ABOUT]->(e) RETURN {MEMORY_FIELDS} ORDER BY pinned DESC, updated_at DESC"
        ),
        json!({}),
    )?;
    Ok(MemoryGraph { entities, memories })
}

/// Saves a memory (and its entity) in one transaction; returns it as saved.
pub fn save_memory(conn: &Connection, input: &MemoryInput, now: i64) -> Result<MemoryRow> {
    let text = check_text(&input.text, MAX_MEMORY_CHARS, "memory")?;
    if input.source != "you" && input.source != "chat" {
        return Err(Error::InvalidInput("A memory comes from 'you' or 'chat'".into()));
    }
    let tx = conn.unchecked_transaction()?;
    if let Some(id) = &input.id {
        // An edit of a memory deleted meanwhile mustn't bring it back.
        if run_cypher(&tx, "MATCH (f:Fact {id: $id}) RETURN f.id AS id", json!({ "id": id }))?.is_empty() {
            return Err(Error::NotFound("That memory was deleted".into()));
        }
    }
    let id = input.id.clone().unwrap_or_else(MemoryId::new_random);
    let entity = input
        .about
        .as_ref()
        .filter(|about| !is_self(about))
        .map(|about| resolve_entity(&tx, about, now))
        .transpose()?;
    let fact = json!({ "id": id, "text": text, "source": input.source, "pinned": input.pinned, "now": now });
    run_cypher(
        &tx,
        "MERGE (f:Fact {id: $id})
         ON CREATE SET f.source = $source, f.created_at = $now
         SET f.text = $text, f.pinned = $pinned, f.updated_at = $now",
        fact,
    )?;
    let was_about = query_ids(
        &tx,
        "MATCH (:Fact {id: $id})-[:ABOUT]->(e) RETURN e.id AS id",
        json!({ "id": id }),
    )?;
    run_cypher(
        &tx,
        "MATCH (:Fact {id: $id})-[r:ABOUT]->() DELETE r",
        json!({ "id": id }),
    )?;
    if let Some(entity) = &entity {
        link_nodes(&tx, id.as_str(), entity.as_str(), ABOUT, json!({}))?;
    }
    delete_orphans(&tx, &was_about)?;
    let saved = query_rows(
        &tx,
        &format!("MATCH (f:Fact {{id: $id}}) OPTIONAL MATCH (f)-[:ABOUT]->(e) RETURN {MEMORY_FIELDS}"),
        json!({ "id": id }),
    )?
    .pop()
    .ok_or_else(|| Error::Internal("Memory not saved".into()))?;
    tx.commit()?;
    Ok(saved)
}

/// Deletes one memory, and its entity when nothing else links to it.
pub fn delete_memory(conn: &Connection, id: &MemoryId) -> Result<()> {
    delete_facts(conn, ONE_FACT, json!({ "id": id }))
}

/// Forgets everything: every fact and the entities they were about.
pub fn delete_all_memories(conn: &Connection) -> Result<()> {
    delete_facts(conn, EVERY_FACT, json!({}))
}

/// Deletes the facts `facts` matches (as `f`: all, or one by `$id`) and the entities left without any, in one transaction.
fn delete_facts(conn: &Connection, facts: &str, params: serde_json::Value) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    let about = query_ids(
        &tx,
        &format!("{facts}-[:ABOUT]->(e) RETURN DISTINCT e.id AS id"),
        params.clone(),
    )?;
    run_cypher(&tx, &format!("{facts} DETACH DELETE f"), params)?;
    delete_orphans(&tx, &about)?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meetings::open_test_db;

    fn input(text: &str, about: Option<(&str, &str)>) -> MemoryInput {
        let about = about.map(|(name, entity_type)| EntityRef {
            name: name.into(),
            entity_type: entity_type.into(),
        });
        MemoryInput {
            id: None,
            text: text.into(),
            source: "you".into(),
            about,
            pinned: false,
        }
    }

    #[test]
    fn saves_edits_and_orders_pinned_first() {
        let conn = open_test_db();
        let first = save_memory(&conn, &input("  Leads the payments team ", None), 1).unwrap();
        assert_eq!(first.text, "Leads the payments team");
        let second = save_memory(&conn, &input("Prefers metric units", None), 2).unwrap();
        let pinned = MemoryInput {
            id: Some(first.id.clone()),
            pinned: true,
            ..input("Leads payments", None)
        };
        let edited = save_memory(&conn, &pinned, 3).unwrap();
        assert_eq!(
            (edited.text.as_str(), edited.created_at, edited.updated_at),
            ("Leads payments", 1, 3)
        );
        let ids: Vec<_> = get_memory_graph(&conn)
            .unwrap()
            .memories
            .into_iter()
            .map(|m| m.id)
            .collect();
        assert_eq!(ids, [first.id, second.id]);
    }

    #[test]
    fn memories_about_one_entity_share_it_by_name_in_any_case() {
        let conn = open_test_db();
        let a = save_memory(&conn, &input("Leads the Q3 launch", Some(("Priya Raman", "person"))), 1).unwrap();
        let b = save_memory(&conn, &input("Prefers Slack", Some(("priya raman", "person"))), 2).unwrap();
        assert_eq!(a.entity_id, b.entity_id);
        assert_eq!(get_memory_graph(&conn).unwrap().entities.len(), 1);
    }

    #[test]
    fn a_memory_about_you_is_about_the_user() {
        let conn = open_test_db();
        let saved = save_memory(&conn, &input("Prefers Slack", Some(("You", "person"))), 1).unwrap();
        assert!(saved.entity_id.is_none());
    }

    #[test]
    fn an_entity_goes_with_its_last_memory() {
        let conn = open_test_db();
        let m = save_memory(&conn, &input("Works at Acme", Some(("Priya", "person"))), 1).unwrap();
        delete_memory(&conn, &m.id).unwrap();
        assert!(get_memory_graph(&conn).unwrap().entities.is_empty());
    }

    #[test]
    fn refuses_empty_long_unknown_sources_and_types() {
        let conn = open_test_db();
        assert!(save_memory(&conn, &input("   ", None), 1).is_err());
        assert!(save_memory(&conn, &input(&"x".repeat(MAX_MEMORY_CHARS + 1), None), 1).is_err());
        assert!(
            save_memory(
                &conn,
                &MemoryInput {
                    source: "web".into(),
                    ..input("A fact", None)
                },
                1
            )
            .is_err()
        );
        assert!(save_memory(&conn, &input("A fact", Some(("Mars", "planet"))), 1).is_err());
        assert!(
            get_memory_graph(&conn).unwrap().memories.is_empty(),
            "a refused save writes nothing"
        );
    }
}
