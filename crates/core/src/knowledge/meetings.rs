//! What meetings add to the graph: the entities each discussed and the relations it stated, replaced or removed with it.

use std::collections::HashMap;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::entities::{check_entity, delete_orphans, merge_entity};
use super::graph::{query_ids, run_cypher};
use super::{EntityRef, MAX_NAME_CHARS, check_text};
use crate::Result;
use crate::meetings::MeetingId;

/// Most entities and relations kept from one meeting; the rest of a runaway answer is dropped.
const MAX_ENTITIES: usize = 12;
const MAX_RELATIONS: usize = 24;

/// A lasting fact a meeting stated between two of its entities (by name): "Priya" leads "Q3 Launch".
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RelationRef {
    pub from: String,
    pub relation: String,
    pub to: String,
}

/// What a meeting was about, from its analysis: its entities and the relations between them.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MeetingKnowledge {
    pub entities: Vec<EntityRef>,
    pub relations: Vec<RelationRef>,
}

/// Removes a meeting's links; returns the entities they touched (a relation's ends are always discussed ones).
fn unlink_meeting(conn: &Connection, meeting_id: &MeetingId) -> Result<Vec<String>> {
    let id = json!({ "id": meeting_id });
    let touched = query_ids(
        conn,
        "MATCH (:Meeting {id: $id})-[:DISCUSSED]->(e) RETURN e.id AS id",
        id.clone(),
    )?;
    run_cypher(conn, "MATCH ()-[r:RELATES {source: $id}]->() DELETE r", id.clone())?;
    run_cypher(conn, "MATCH (:Meeting {id: $id})-[r:DISCUSSED]->() DELETE r", id)?;
    Ok(touched)
}

/// Removes what a meeting added (its node, its links, its relations) and the entities left without any links.
pub fn forget_meeting_knowledge(conn: &Connection, meeting_id: &MeetingId) -> Result<()> {
    let touched = unlink_meeting(conn, meeting_id)?;
    run_cypher(
        conn,
        "MATCH (m:Meeting {id: $id}) DETACH DELETE m",
        json!({ "id": meeting_id }),
    )?;
    delete_orphans(conn, &touched)
}

/// Replaces a meeting's knowledge in the caller's transaction: invalid names are skipped, a failed write is an error.
pub fn record_meeting_knowledge(
    conn: &Connection,
    meeting_id: &MeetingId,
    knowledge: &MeetingKnowledge,
    now: i64,
) -> Result<()> {
    let touched = unlink_meeting(conn, meeting_id)?;
    run_cypher(conn, "MERGE (:Meeting {id: $id})", json!({ "id": meeting_id }))?;
    let mut ids = HashMap::new();
    for entity in knowledge.entities.iter().take(MAX_ENTITIES) {
        let Ok((name, label)) = check_entity(entity) else {
            continue;
        };
        let entity_id = merge_entity(conn, &name, label, &entity.entity_type, now)?;
        run_cypher(
            conn,
            "MATCH (m:Meeting {id: $m}), (e {id: $e}) MERGE (m)-[:DISCUSSED]->(e)",
            json!({ "m": meeting_id, "e": entity_id }),
        )?;
        // A name listed twice (two kinds) keeps its first: relations name their ends by name only.
        ids.entry(name.to_lowercase()).or_insert(entity_id);
    }
    for relation in knowledge.relations.iter().take(MAX_RELATIONS) {
        let ends = (
            ids.get(&relation.from.trim().to_lowercase()),
            ids.get(&relation.to.trim().to_lowercase()),
        );
        let ((Some(from), Some(to)), Ok(name)) = (ends, check_text(&relation.relation, MAX_NAME_CHARS, "relation"))
        else {
            continue;
        };
        if from == to {
            continue;
        }
        run_cypher(
            conn,
            "MATCH (a {id: $from}), (b {id: $to}) MERGE (a)-[:RELATES {type: $type, source: $source}]->(b)",
            json!({ "from": from, "to": to, "type": name, "source": meeting_id }),
        )?;
    }
    delete_orphans(conn, &touched)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knowledge::{find_entities, get_entity, get_knowledge_graph};
    use crate::meetings::open_test_db;

    fn knowledge(entities: &[(&str, &str)], relations: &[(&str, &str, &str)]) -> MeetingKnowledge {
        MeetingKnowledge {
            entities: entities
                .iter()
                .map(|(name, kind)| EntityRef {
                    name: (*name).into(),
                    entity_type: (*kind).into(),
                })
                .collect(),
            relations: relations
                .iter()
                .map(|(from, relation, to)| RelationRef {
                    from: (*from).into(),
                    relation: (*relation).into(),
                    to: (*to).into(),
                })
                .collect(),
        }
    }

    fn count(conn: &Connection, cypher: &str) -> i64 {
        run_cypher(conn, cypher, json!({})).unwrap()[0]["n"].as_i64().unwrap()
    }

    #[test]
    fn a_meeting_is_recorded_replaced_and_forgotten_without_touching_memory() {
        let conn = open_test_db();
        let m1 = MeetingId::from("m1");
        let memory = crate::memories::MemoryInput {
            id: None,
            text: "Prefers Slack".into(),
            source: "you".into(),
            about: Some(EntityRef {
                name: "Priya".into(),
                entity_type: "person".into(),
            }),
            pinned: false,
        };
        crate::memories::save_memory(&conn, &memory, 1).unwrap();

        let first = knowledge(
            &[
                ("Priya", "person"),
                ("Q3 Launch", "project"),
                ("Pricing", "topic"),
                ("", "person"),
            ],
            &[
                ("priya", "leads", "Q3 Launch"),
                ("Priya", "leads", "Q3 Launch"),
                ("Priya", "knows", "Nobody"),
            ],
        );
        record_meeting_knowledge(&conn, &m1, &first, 2).unwrap();
        assert_eq!(
            count(&conn, "MATCH (p:Person) RETURN count(p) AS n"),
            1,
            "the meeting's Priya is memory's Priya; a blank name is skipped"
        );
        assert_eq!(
            count(&conn, "MATCH ()-[r:RELATES]->() RETURN count(r) AS n"),
            1,
            "a repeated relation is kept once; one to an entity not listed is skipped"
        );

        let priya = find_entities(&conn, "priya", 10).unwrap();
        assert_eq!((priya.len(), priya[0].meetings), (1, 1));
        let detail = get_entity(&conn, &priya[0].id).unwrap().unwrap();
        assert_eq!(
            (detail.facts.len(), detail.relations.len()),
            (1, 1),
            "her approved fact and the meeting's relation"
        );
        assert!(
            detail.meetings.is_empty(),
            "m1 isn't in `meetings` here, so no row to show"
        );

        record_meeting_knowledge(&conn, &m1, &first, 3).unwrap();
        assert_eq!(
            find_entities(&conn, "priya", 10).unwrap()[0].id,
            priya[0].id,
            "analysed again, an entity keeps its id"
        );
        let view = get_knowledge_graph(&conn, Some(priya[0].id.as_str()), 50).unwrap();
        assert_eq!(
            view.nodes.len(),
            4,
            "Priya, her memory, Q3 Launch and Pricing (via m1, which has no row in `meetings` to title it)"
        );
        assert_eq!(view.edges.iter().filter(|e| e.relation == "leads").count(), 1);
        assert!(view.nodes.iter().all(|n| n.rank > 0.0), "ranked by PageRank");

        record_meeting_knowledge(&conn, &m1, &knowledge(&[("Pricing", "topic")], &[]), 3).unwrap();
        assert_eq!(
            count(&conn, "MATCH ()-[r:RELATES]->() RETURN count(r) AS n"),
            0,
            "a new analysis replaces the meeting's relations"
        );
        assert_eq!(
            count(&conn, "MATCH (p:Project) RETURN count(p) AS n"),
            0,
            "an entity only the old analysis had goes"
        );

        forget_meeting_knowledge(&conn, &m1).unwrap();
        assert_eq!(count(&conn, "MATCH (m:Meeting) RETURN count(m) AS n"), 0);
        assert_eq!(count(&conn, "MATCH (t:Topic) RETURN count(t) AS n"), 0);
        assert_eq!(
            count(
                &conn,
                "MATCH (f:Fact)-[:ABOUT]->(:Person {key: 'priya'}) RETURN count(f) AS n"
            ),
            1,
            "memory is untouched"
        );
    }
}
