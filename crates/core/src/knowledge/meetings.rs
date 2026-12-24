//! What meetings add to the graph: who it invited, what it discussed and the relations it stated, replaced or removed with it.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::entities::delete_orphans;
use super::graph::{DISCUSSED, INVITED, RELATES, link_nodes, query_ids, query_rows, run_cypher};
use super::names::{
    NamedId, add_other_name, find_by_other_name, find_full_name, mark_seen, normalize_name, resolve_entity,
};
use super::{EntityId, EntityRef, MAX_INVITED, MAX_MEETING_ENTITIES, MAX_NAME_CHARS, PERSON, check_text};
use crate::meetings::MeetingId;
use crate::meetings::calendar_meta::CalendarMeta;
use crate::{Error, Result};

/// Most relations kept from one meeting; the rest of a runaway answer is dropped.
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

/// The entities a meeting links to.
fn list_linked(conn: &Connection, meeting_id: &MeetingId) -> Result<Vec<String>> {
    query_ids(
        conn,
        "MATCH (:Meeting {id: $id})-->(e) RETURN DISTINCT e.id AS id",
        json!({ "id": meeting_id }),
    )
}

/// Removes the relations a meeting stated.
fn delete_relations(conn: &Connection, meeting_id: &MeetingId) -> Result<()> {
    run_cypher(
        conn,
        "MATCH ()-[r:RELATES {source: $id}]->() DELETE r",
        json!({ "id": meeting_id }),
    )?;
    Ok(())
}

/// Removes everything a meeting added, and the entities left without any links.
pub(crate) fn forget_meeting_knowledge(conn: &Connection, meeting_id: &MeetingId) -> Result<()> {
    let linked = list_linked(conn, meeting_id)?;
    delete_relations(conn, meeting_id)?;
    run_cypher(
        conn,
        "MATCH (m:Meeting {id: $id}) DETACH DELETE m",
        json!({ "id": meeting_id }),
    )?;
    delete_orphans(conn, &linked)
}

/// Links a new meeting to the people its calendar event invited: not the user, nor who declined, nor a large event's.
pub(crate) fn invite_people(conn: &Connection, meeting_id: &MeetingId, event: &CalendarMeta, now: i64) -> Result<()> {
    if event.participants.len() > MAX_INVITED {
        return Ok(());
    }
    let mut linked = HashSet::new();
    for guest in event.participants.iter().filter(|p| p.is_coming_guest()) {
        let email = guest.email().filter(|email| !email.trim().is_empty());
        let known = email.map(|email| find_by_other_name(conn, PERSON, email)).transpose()?;
        let person = match (known.flatten(), guest.name()) {
            (Some(id), _) => Some(id),
            // An address alone is no name to know someone by.
            (None, Some(name)) if !name.contains('@') => {
                let person = EntityRef {
                    name: name.into(),
                    entity_type: PERSON.into(),
                };
                resolve_valid(conn, &person, now)?
            }
            _ => None,
        };
        // A second guest of the same name is someone else the graph can't tell apart: left out, not merged.
        let Some(person) = person.filter(|id| linked.insert(id.clone())) else {
            continue;
        };
        if let Some(email) = email {
            add_other_name(conn, PERSON, email, &person)?;
        }
        run_cypher(conn, "MERGE (:Meeting {id: $id})", json!({ "id": meeting_id }))?;
        let name = normalize_name(guest.label().unwrap_or_default());
        link_nodes(
            conn,
            meeting_id.as_str(),
            person.as_str(),
            INVITED,
            json!({ "name": name }),
        )?;
    }
    Ok(())
}

/// The entity a name means; none when the name isn't a valid one (a model's slip mustn't lose its summary).
fn resolve_valid(conn: &Connection, entity: &EntityRef, now: i64) -> Result<Option<EntityId>> {
    match resolve_entity(conn, entity, now) {
        Ok(id) => Ok(Some(id)),
        Err(Error::InvalidInput(_)) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Who a meeting invited, by the name it used.
fn list_invited(conn: &Connection, meeting_id: &MeetingId) -> Result<HashMap<String, EntityId>> {
    let invited = query_rows::<NamedId>(
        conn,
        "MATCH (:Meeting {id: $id})-[r:INVITED]->(p) RETURN r.name AS name, p.id AS id",
        json!({ "id": meeting_id }),
    )?;
    Ok(invited.into_iter().map(|p| (p.name, p.id)).collect())
}

/// Who a person's name means in one meeting: someone invited, the full name a first name stands for, or whoever has it.
fn resolve_person(
    conn: &Connection,
    person: &EntityRef,
    listed: &HashMap<String, &EntityRef>,
    invited: &HashMap<String, EntityId>,
    now: i64,
) -> Result<Option<EntityId>> {
    let name = normalize_name(&person.name);
    let names = listed.keys().chain(invited.keys()).map(String::as_str);
    let full_name = find_full_name(&name, names);
    if let Some(id) = invited.get(&name).or_else(|| invited.get(full_name?)) {
        return mark_seen(conn, id.clone(), now).map(Some);
    }
    let meant = full_name.and_then(|full| listed.get(full)).copied().unwrap_or(person);
    resolve_valid(conn, meant, now)
}

/// Replaces a meeting's knowledge in the caller's transaction: invalid names are skipped, a failed write is an error.
pub(crate) fn record_meeting_knowledge(
    conn: &Connection,
    meeting_id: &MeetingId,
    knowledge: &MeetingKnowledge,
    now: i64,
) -> Result<()> {
    let linked = list_linked(conn, meeting_id)?;
    delete_relations(conn, meeting_id)?;
    run_cypher(
        conn,
        "MATCH (:Meeting {id: $id})-[r:DISCUSSED]->() DELETE r",
        json!({ "id": meeting_id }),
    )?;
    run_cypher(conn, "MERGE (:Meeting {id: $id})", json!({ "id": meeting_id }))?;
    let invited = list_invited(conn, meeting_id)?;
    let listed: HashMap<String, &EntityRef> = knowledge
        .entities
        .iter()
        .filter(|e| e.entity_type == PERSON)
        .map(|e| (normalize_name(&e.name), e))
        .collect();
    let mut ids = HashMap::new();
    for entity in knowledge.entities.iter().take(MAX_MEETING_ENTITIES) {
        let found = if entity.entity_type == PERSON {
            resolve_person(conn, entity, &listed, &invited, now)?
        } else {
            resolve_valid(conn, entity, now)?
        };
        let Some(id) = found else { continue };
        let name = normalize_name(&entity.name);
        link_nodes(
            conn,
            meeting_id.as_str(),
            id.as_str(),
            DISCUSSED,
            json!({ "name": name }),
        )?;
        // A name listed twice (two kinds) keeps its first: relations name their ends by name only.
        ids.entry(name).or_insert(id);
    }
    for relation in knowledge.relations.iter().take(MAX_RELATIONS) {
        let ends = (
            ids.get(&normalize_name(&relation.from)),
            ids.get(&normalize_name(&relation.to)),
        );
        let ((Some(from), Some(to)), Ok(name)) = (ends, check_text(&relation.relation, MAX_NAME_CHARS, "relation"))
        else {
            continue;
        };
        if from != to {
            let params = json!({ "type": name, "source": meeting_id });
            link_nodes(conn, from.as_str(), to.as_str(), RELATES, params)?;
        }
    }
    delete_orphans(conn, &linked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knowledge::testing::find_id;
    use crate::knowledge::{find_entities, get_entity, get_knowledge_graph, merge_entities, set_self};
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

    fn insert_meeting(conn: &Connection, id: &str, at: i64) {
        conn.execute(
            "INSERT INTO meetings (id, title, created_at, updated_at) VALUES (?1, ?1, ?2, ?2)",
            rusqlite::params![id, at],
        )
        .unwrap();
    }

    #[test]
    fn a_meeting_is_recorded_replaced_and_forgotten_without_touching_memory() {
        let conn = open_test_db();
        let m1 = MeetingId::from("m1");
        insert_meeting(&conn, "m1", 1);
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
                ("Acme", "organization"),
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

        let priya = find_entities(&conn, "priya", None, 10).unwrap();
        assert_eq!((priya.len(), priya[0].entity.meetings), (1, 1));
        let detail = get_entity(&conn, &priya[0].entity.id).unwrap().unwrap();
        assert_eq!(
            (detail.facts.len(), detail.relations.len()),
            (1, 1),
            "her approved fact and the meeting's relation"
        );
        assert_eq!(
            (
                detail.meetings.len(),
                detail.relations[0].meeting.as_ref().unwrap().title.as_str()
            ),
            (1, "m1")
        );

        record_meeting_knowledge(&conn, &m1, &first, 3).unwrap();
        assert_eq!(
            find_entities(&conn, "priya", None, 10).unwrap()[0].entity.id,
            priya[0].entity.id,
            "analysed again, an entity keeps its id"
        );
        let view = get_knowledge_graph(&conn, Some(priya[0].entity.id.as_str()), 50).unwrap();
        assert_eq!(
            view.nodes.len(),
            5,
            "Priya, her memory, m1, and Q3 Launch and Acme through it"
        );
        assert_eq!(view.edges.iter().filter(|e| e.relation == "leads").count(), 1);
        assert!(view.nodes.iter().all(|n| n.rank > 0.0), "ranked by PageRank");

        record_meeting_knowledge(&conn, &m1, &knowledge(&[("Acme", "organization")], &[]), 3).unwrap();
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
        assert_eq!(count(&conn, "MATCH (o:Organization) RETURN count(o) AS n"), 0);
        assert_eq!(
            count(
                &conn,
                "MATCH (f:Fact)-[:ABOUT]->(:Person {key: 'priya'}) RETURN count(f) AS n"
            ),
            1,
            "memory is untouched"
        );
    }

    /// Each person and how many meetings discussed them, by name.
    fn list_persons(conn: &Connection) -> Vec<(String, i64)> {
        let mut people: Vec<_> = find_entities(conn, "", None, 50)
            .unwrap()
            .into_iter()
            .map(|f| f.entity)
            .filter(|e| e.entity_type == PERSON)
            .map(|e| (e.name, e.meetings))
            .collect();
        people.sort();
        people
    }

    // T1: a first name is the one person in that meeting who has it, never a guess.
    #[test]
    fn a_first_name_joins_the_one_person_in_its_meeting_who_has_it() {
        let conn = open_test_db();
        let record = |id: &str, people: &[(&str, &str)]| {
            record_meeting_knowledge(&conn, &id.into(), &knowledge(people, &[]), 1).unwrap();
        };
        record("one", &[("Priya", PERSON), ("Priya Raman", PERSON)]);
        assert_eq!(list_persons(&conn), [("Priya Raman".to_string(), 1)]);

        record("two", &[("Sam", PERSON), ("Sam Lee", PERSON), ("Sam Roy", PERSON)]);
        record("three", &[("Priya", PERSON)]);
        let names: Vec<String> = list_persons(&conn).into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["Priya", "Priya Raman", "Sam", "Sam Lee", "Sam Roy"]);
    }

    // T2: merging keeps every link, fact and name once, and later summaries follow it.
    #[test]
    fn merged_people_keep_their_links_and_later_summaries_follow() {
        let conn = open_test_db();
        insert_meeting(&conn, "m1", 1);
        insert_meeting(&conn, "m2", 2);
        let launch = ("Q3 Launch", "project");
        let said = knowledge(&[("Priya", PERSON), launch], &[("Priya", "leads", "Q3 Launch")]);
        record_meeting_knowledge(&conn, &"m1".into(), &said, 1).unwrap();
        let both = knowledge(
            &[("P. Raman", PERSON), ("Priya", PERSON), launch],
            &[("P. Raman", "knows", "Priya"), ("Q3 Launch", "led by", "Priya")],
        );
        record_meeting_knowledge(&conn, &"m2".into(), &both, 2).unwrap();
        let memory = crate::memories::MemoryInput {
            id: None,
            text: "Prefers Slack".into(),
            source: "you".into(),
            about: Some(EntityRef {
                name: "Priya".into(),
                entity_type: PERSON.into(),
            }),
            pinned: false,
        };
        crate::memories::save_memory(&conn, &memory, 3).unwrap();
        let (keep, other) = (find_id(&conn, "P. Raman"), find_id(&conn, "Priya"));
        assert!(
            merge_entities(&conn, &keep, &find_id(&conn, "Q3 Launch"), 2).is_err(),
            "two kinds"
        );

        merge_entities(&conn, &keep, &other, 2).unwrap();

        assert_eq!(list_persons(&conn), [("P. Raman".to_string(), 2)]);
        let detail = get_entity(&conn, &keep).unwrap().unwrap();
        assert_eq!(detail.facts, ["Prefers Slack"]);
        let mut relations: Vec<_> = detail
            .relations
            .iter()
            .map(|r| (r.relation.as_str(), r.outgoing))
            .collect();
        relations.sort_unstable();
        assert_eq!(relations, [("leads", true), ("led by", false)], "no link to themselves");
        let by_old_id = get_entity(&conn, &other).unwrap().unwrap();
        assert_eq!(by_old_id.entity.id, keep, "a saved reply still opens who it cited");

        record_meeting_knowledge(&conn, &"m3".into(), &said, 4).unwrap();
        assert_eq!(list_persons(&conn), [("P. Raman".to_string(), 3)]);

        let event = CalendarMeta::read(Some(
            r#"{"participants":[{"name":"Sam"},{"name":"Sam Lee","email":"sam@x.io"}]}"#,
        ));
        invite_people(&conn, &"m4".into(), &event.unwrap(), 5).unwrap();
        merge_entities(&conn, &keep, &find_id(&conn, "Sam Lee"), 2).unwrap();
        assert_eq!(
            find_by_other_name(&conn, PERSON, "sam@x.io").unwrap(),
            Some(keep.clone())
        );
        let sam = knowledge(&[("Sam", PERSON), ("Sam Lee", PERSON)], &[]);
        record_meeting_knowledge(&conn, &"m4".into(), &sam, 6).unwrap();
        assert_eq!(
            list_persons(&conn),
            [("P. Raman".to_string(), 4), ("Sam".to_string(), 1)],
            "an invited Sam is himself, and Sam Lee is who he was merged into"
        );
    }

    // T3: a deleted meeting takes the people only it knew, with their other names.
    #[test]
    fn invited_people_go_with_their_only_meeting_and_the_user_is_never_one() {
        let conn = open_test_db();
        let event = CalendarMeta::read(Some(
            r#"{"participants":[
                {"name":"Priya Raman","email":"priya@acme.com","status":"accepted"},
                {"name":"Priya Raman","email":"priya@globex.com","status":"accepted"},
                {"name":"Me Myself","status":"accepted","isCurrentUser":true},
                {"name":"Busy Bob","status":"declined"},
                {"email":"stranger@acme.com","status":"pending"}]}"#,
        ))
        .unwrap();
        let count_names = || -> i64 {
            conn.query_row("SELECT COUNT(*) FROM entity_names", [], |row| row.get(0))
                .unwrap()
        };
        invite_people(&conn, &"m1".into(), &event, 1).unwrap();
        assert_eq!(
            list_persons(&conn),
            [("Priya Raman".to_string(), 0)],
            "invited isn't discussed"
        );

        record_meeting_knowledge(
            &conn,
            &"m1".into(),
            &knowledge(&[("Priya", PERSON), ("You", PERSON)], &[]),
            2,
        )
        .unwrap();
        assert_eq!(
            list_persons(&conn),
            [("Priya Raman".to_string(), 1)],
            "an invited full name; You is nobody yet"
        );
        record_meeting_knowledge(&conn, &"m1".into(), &knowledge(&[], &[]), 3).unwrap();
        assert_eq!(list_persons(&conn), [("Priya Raman".to_string(), 0)], "still invited");

        set_self(&conn, &find_id(&conn, "Priya Raman")).unwrap();
        record_meeting_knowledge(&conn, &"m2".into(), &knowledge(&[("You", PERSON)], &[]), 4).unwrap();
        assert_eq!(
            list_persons(&conn),
            [("Priya Raman".to_string(), 1)],
            "You is who the user said"
        );

        forget_meeting_knowledge(&conn, &"m2".into()).unwrap();
        assert_eq!(count_names(), 2, "her email and You");
        forget_meeting_knowledge(&conn, &"m1".into()).unwrap();
        assert_eq!(
            (list_persons(&conn).len(), count_names()),
            (1, 2),
            "the user stays without a meeting"
        );
    }
}
