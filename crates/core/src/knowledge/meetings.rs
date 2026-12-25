//! A meeting on the graph: who it invited, and links to the entities its names mean, replaced or removed with it.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::entities::delete_orphans;
use super::graph::{DISCUSSED, INVITED, RELATES, link_nodes, query_ids, query_rows, run_cypher};
use super::heard::{HeardRow, list_heard, list_heard_relations, list_meetings_hearing, save_heard};
use super::names::{
    NamedId, add_other_name, find_by_other_name, find_entity, find_full_name, is_dismissed, mark_seen, normalize_name,
    resolve_entity, restore_name,
};
use super::{EntityId, EntityRef, MAX_INVITED, PERSON};
use crate::meetings::MeetingId;
use crate::meetings::calendar_meta::CalendarMeta;
use crate::{Error, Result};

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

/// Links a meeting to the people its calendar event invited: not the user, nor who declined, nor a large event's.
pub(crate) fn invite_people(conn: &Connection, meeting_id: &MeetingId, event: &CalendarMeta, now: i64) -> Result<()> {
    if event.participants.len() > MAX_INVITED {
        return Ok(());
    }
    let mut linked = HashSet::new();
    for guest in event.participants.iter().filter(|p| p.is_coming_guest()) {
        let email = guest.email().filter(|email| !email.trim().is_empty());
        // A second guest of the same name is someone else the graph can't tell apart: left out, not merged.
        let Some(person) = find_guest(conn, guest.name(), email, now)?.filter(|id| linked.insert(id.clone())) else {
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

/// Who a guest is, taken into People when new; none for one the user removed, or with an address and no name.
fn find_guest(conn: &Connection, name: Option<&str>, email: Option<&str>, now: i64) -> Result<Option<EntityId>> {
    if let Some(id) = email
        .map(|email| find_by_other_name(conn, PERSON, email))
        .transpose()?
        .flatten()
    {
        return Ok(Some(id));
    }
    // An address alone is no name to know someone by.
    let Some(name) = name.filter(|name| !name.contains('@')) else {
        return Ok(None);
    };
    let is_removed = is_dismissed(conn, PERSON, name)? || email.map_or(Ok(false), |e| is_dismissed(conn, PERSON, e))?;
    if is_removed && find_entity(conn, PERSON, name)?.is_none() {
        return Ok(None);
    }
    let person = EntityRef {
        name: name.into(),
        entity_type: PERSON.into(),
    };
    match admit_entity(conn, &person, now) {
        Ok(id) => Ok(Some(id)),
        // A guest whose name can't be one mustn't stop the recording.
        Err(Error::InvalidInput(_)) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Replaces who a meeting invited with the guests of `event`; without one, no one.
pub(crate) fn replace_invited(
    conn: &Connection,
    meeting_id: &MeetingId,
    event: Option<&CalendarMeta>,
    now: i64,
) -> Result<()> {
    let linked = list_linked(conn, meeting_id)?;
    run_cypher(
        conn,
        "MATCH (:Meeting {id: $id})-[r:INVITED]->() DELETE r",
        json!({ "id": meeting_id }),
    )?;
    if let Some(event) = event {
        invite_people(conn, meeting_id, event, now)?;
    }
    link_meeting(conn, meeting_id)?;
    delete_orphans(conn, &linked)
}

/// Who a meeting invited, by the name it used.
pub(super) fn list_invited(conn: &Connection, meeting_id: &MeetingId) -> Result<HashMap<String, EntityId>> {
    let invited = query_rows::<NamedId>(
        conn,
        "MATCH (:Meeting {id: $id})-[r:INVITED]->(p) RETURN r.name AS name, p.id AS id",
        json!({ "id": meeting_id }),
    )?;
    Ok(invited.into_iter().map(|p| (p.name, p.id)).collect())
}

/// Who a heard name means: as the user said, else someone invited, the full name it stands for, or whoever has it.
pub(super) fn find_meant(
    conn: &Connection,
    row: &HeardRow,
    rows: &[HeardRow],
    invited: &HashMap<String, EntityId>,
) -> Result<Option<EntityId>> {
    if row.by_user {
        return Ok(row.entity_id.clone());
    }
    if row.kind != PERSON {
        return find_entity(conn, &row.kind, &row.key);
    }
    if let Some(id) = invited.get(&row.key) {
        return Ok(Some(id.clone()));
    }
    let people = rows.iter().filter(|other| other.kind == PERSON).map(|other| &other.key);
    match find_full_name(&row.key, people.chain(invited.keys()).map(String::as_str)) {
        None => find_entity(conn, PERSON, &row.key),
        Some(full) => match rows.iter().find(|other| other.kind == PERSON && other.key == full) {
            Some(full) => find_meant(conn, full, rows, invited),
            None => Ok(invited.get(full).cloned()),
        },
    }
}

/// Links a meeting to the entities its heard names mean, changing only the links that differ. The one way they are written; it never adds an entity.
pub(super) fn link_meeting(conn: &Connection, meeting_id: &MeetingId) -> Result<()> {
    let rows = list_heard(conn, meeting_id)?;
    let invited = list_invited(conn, meeting_id)?;
    let mut named = HashSet::new();
    let mut ids: HashMap<&str, EntityId> = HashMap::new();
    for row in &rows {
        let Some(id) = find_meant(conn, row, &rows, &invited)? else {
            continue;
        };
        named.insert((id.clone(), row.key.clone()));
        // A name heard as two kinds keeps its first: relations name their ends by name only.
        ids.entry(&row.key).or_insert(id);
    }
    let mut stated = HashSet::new();
    for relation in list_heard_relations(conn, meeting_id)? {
        let ends = (ids.get(relation.from.as_str()), ids.get(relation.to.as_str()));
        if let (Some(from), Some(to)) = ends
            && from != to
        {
            stated.insert((from.clone(), relation.relation, to.clone()));
        }
    }
    let mut unlinked = relate_named(conn, meeting_id, &stated)?;
    unlinked.extend(discuss_named(conn, meeting_id, &named)?);
    if named.is_empty() {
        run_cypher(
            conn,
            "MATCH (m:Meeting {id: $id}) WHERE NOT (m)--() DELETE m",
            json!({ "id": meeting_id }),
        )?;
    }
    delete_orphans(conn, &unlinked)
}

/// Makes a meeting's discussed links exactly `named` (an entity and the name used); the entities that lost one.
fn discuss_named(
    conn: &Connection,
    meeting_id: &MeetingId,
    named: &HashSet<(EntityId, String)>,
) -> Result<Vec<String>> {
    let linked: HashSet<(EntityId, String)> = query_rows::<NamedId>(
        conn,
        "MATCH (:Meeting {id: $id})-[r:DISCUSSED]->(e) RETURN r.name AS name, e.id AS id",
        json!({ "id": meeting_id }),
    )?
    .into_iter()
    .map(|link| (link.id, link.name))
    .collect();
    let mut unlinked = Vec::new();
    for (id, name) in linked.difference(named) {
        run_cypher(
            conn,
            "MATCH (:Meeting {id: $meeting})-[r:DISCUSSED {name: $name}]->({id: $id}) DELETE r",
            json!({ "meeting": meeting_id, "name": name, "id": id }),
        )?;
        unlinked.push(id.0.clone());
    }
    if !named.is_empty() {
        run_cypher(conn, "MERGE (:Meeting {id: $id})", json!({ "id": meeting_id }))?;
    }
    for (id, name) in named.difference(&linked) {
        let params = json!({ "name": name });
        link_nodes(conn, meeting_id.as_str(), id.as_str(), DISCUSSED, params)?;
    }
    Ok(unlinked)
}

/// Makes the relations a meeting stated exactly `stated` (from, relation, to); the entities that lost one.
fn relate_named(
    conn: &Connection,
    meeting_id: &MeetingId,
    stated: &HashSet<(EntityId, String, EntityId)>,
) -> Result<Vec<String>> {
    #[derive(Deserialize)]
    struct Related {
        from_id: EntityId,
        relation: String,
        to_id: EntityId,
    }
    let related: HashSet<(EntityId, String, EntityId)> = query_rows::<Related>(
        conn,
        "MATCH (a)-[r:RELATES {source: $id}]->(b) RETURN a.id AS from_id, r.type AS relation, b.id AS to_id",
        json!({ "id": meeting_id }),
    )?
    .into_iter()
    .map(|link| (link.from_id, link.relation, link.to_id))
    .collect();
    let mut unlinked = Vec::new();
    for (from, relation, to) in related.difference(stated) {
        run_cypher(
            conn,
            "MATCH ({id: $from})-[r:RELATES {type: $type, source: $source}]->({id: $to}) DELETE r",
            json!({ "from": from, "type": relation, "source": meeting_id, "to": to }),
        )?;
        unlinked.extend([from.0.clone(), to.0.clone()]);
    }
    for (from, relation, to) in stated.difference(&related) {
        let params = json!({ "type": relation, "source": meeting_id });
        link_nodes(conn, from.as_str(), to.as_str(), RELATES, params)?;
    }
    Ok(unlinked)
}

/// Links again every meeting that heard one of `keys`: what they mean has changed.
pub(super) fn link_heard(conn: &Connection, kind: &str, keys: &[String]) -> Result<()> {
    for meeting_id in list_meetings_hearing(conn, kind, keys)? {
        link_meeting(conn, &meeting_id)?;
    }
    Ok(())
}

/// The entity this name means, taken into People when new: for an invitation or the user's own words, never for a name only heard.
pub(crate) fn admit_entity(conn: &Connection, entity: &EntityRef, now: i64) -> Result<EntityId> {
    let kind = entity.entity_type.as_str();
    let is_new = find_entity(conn, kind, &entity.name)?.is_none();
    let id = resolve_entity(conn, entity, now)?;
    if is_new {
        restore_name(conn, kind, &entity.name)?;
        link_heard(conn, kind, &[normalize_name(&entity.name)])?;
    }
    Ok(id)
}

/// Keeps what a meeting's summary heard and links it, in the caller's transaction.
pub(crate) fn record_meeting_knowledge(
    conn: &Connection,
    meeting_id: &MeetingId,
    knowledge: &MeetingKnowledge,
    now: i64,
) -> Result<()> {
    save_heard(conn, meeting_id, knowledge)?;
    link_meeting(conn, meeting_id)?;
    for id in list_linked(conn, meeting_id)? {
        mark_seen(conn, EntityId(id), now)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knowledge::testing::{admit, find_id};
    use crate::knowledge::{
        EntityEdit, EntityProfile, ORGANIZATION, PROJECT, find_entities, get_entity, get_knowledge_graph,
        get_meeting_relations, link_name, list_heard_names, merge_entities, read_meeting_knowledge, remove_entity,
        save_entity, set_self, unlink_entity,
    };
    use crate::meetings::corrections::correct_name;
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
        admit(&conn, PROJECT, &["Q3 Launch"]);
        admit(&conn, ORGANIZATION, &["Acme"]);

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
        assert_eq!((priya.len(), priya[0].meetings), (1, 1));
        let detail = get_entity(&conn, &priya[0].id).unwrap().unwrap();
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
            find_entities(&conn, "priya", None, 10).unwrap()[0].id,
            priya[0].id,
            "analysed again, an entity keeps its id"
        );
        let view = get_knowledge_graph(&conn, Some(priya[0].id.as_str()), 50).unwrap();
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
            insert_meeting(&conn, id, 1);
            record_meeting_knowledge(&conn, &id.into(), &knowledge(people, &[]), 1).unwrap();
        };
        admit(&conn, PERSON, &["Priya Raman"]);
        record("one", &[("Priya", PERSON), ("Priya Raman", PERSON)]);
        assert_eq!(list_persons(&conn), [("Priya Raman".to_string(), 1)]);

        admit(&conn, PERSON, &["Sam", "Sam Lee", "Sam Roy"]);
        record("two", &[("Sam", PERSON), ("Sam Lee", PERSON), ("Sam Roy", PERSON)]);
        record("three", &[("Priya", PERSON)]);
        let names: Vec<String> = list_persons(&conn).into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["Priya Raman", "Sam", "Sam Lee", "Sam Roy"]);
    }

    // T2: merging keeps every link, fact and name once, and later summaries follow it.
    #[test]
    fn merged_people_keep_their_links_and_later_summaries_follow() {
        let conn = open_test_db();
        for (at, id) in (1..).zip(["m1", "m2", "m3", "m4"]) {
            insert_meeting(&conn, id, at);
        }
        admit(&conn, PERSON, &["Priya", "P. Raman"]);
        admit(&conn, PROJECT, &["Q3 Launch"]);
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
        insert_meeting(&conn, "m1", 1);
        insert_meeting(&conn, "m2", 2);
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

    fn mentioned(conn: &Connection, id: &str) -> Vec<String> {
        let relations = get_meeting_relations(conn, &id.into()).unwrap();
        relations.mentioned.into_iter().map(|name| name.name).collect()
    }

    fn person(name: &str) -> EntityRef {
        EntityRef {
            name: name.into(),
            entity_type: PERSON.into(),
        }
    }

    // A video's speaker gets a card, or who the user said a name is gets lost when the summary is made again.
    #[test]
    fn a_stranger_makes_no_entity_and_a_link_survives_a_redo() {
        let conn = open_test_db();
        insert_meeting(&conn, "m1", 1);
        insert_meeting(&conn, "m2", 2);
        let m1 = MeetingId::from("m1");
        let record = |id: &str, people: &[(&str, &str)]| {
            record_meeting_knowledge(&conn, &id.into(), &knowledge(people, &[]), 1).unwrap();
        };
        let said = [("David", PERSON), ("Ada Stone", PERSON), ("Ada", PERSON)];
        record("m1", &said);
        record("m2", &[("David", PERSON)]);
        assert_eq!(count(&conn, "MATCH (n) RETURN count(n) AS n"), 0);
        assert_eq!(mentioned(&conn, "m1"), ["David", "Ada Stone"], "Ada is Ada Stone");
        let waiting = || -> Vec<(String, i64)> {
            let heard = list_heard_names(&conn, "", 10).unwrap();
            heard.into_iter().map(|name| (name.name, name.meetings)).collect()
        };
        assert_eq!(waiting(), [("David".to_string(), 2), ("Ada Stone".to_string(), 1)]);

        admit(&conn, PERSON, &["Dave Holt"]);
        let dave = find_id(&conn, "Dave Holt");
        link_name(&conn, &m1, &person("David"), Some(&dave), 2).unwrap();
        let ada = link_name(&conn, &m1, &person("Ada Stone"), None, 2).unwrap();
        assert!(mentioned(&conn, "m1").is_empty());
        assert_eq!(mentioned(&conn, "m2"), ["David"], "that David may be someone else");
        record("m1", &[]);
        record("m1", &said);
        assert_eq!(
            list_persons(&conn),
            [("Ada Stone".to_string(), 1), ("Dave Holt".to_string(), 1)]
        );

        correct_name(&conn, &m1, "David", "Davide").unwrap();
        assert_eq!(get_entity(&conn, &dave).unwrap().unwrap().meetings.len(), 1);
        unlink_entity(&conn, &m1, &ada).unwrap();
        assert_eq!(mentioned(&conn, "m1"), ["Ada Stone"]);
        assert_eq!(waiting(), [("David".to_string(), 1)], "Ada was answered with Ada Stone");
        record("m1", &said);
        let meetings_of = |name: &str| list_persons(&conn).iter().find(|p| p.0 == name).unwrap().1;
        assert_eq!(meetings_of("Ada Stone"), 0);
        assert_eq!(meetings_of("Dave Holt"), 1, "heard by the old spelling again");

        // Linked by his first name alone, then heard by a full name too.
        record("m1", &[("David", PERSON), ("David Kim", PERSON)]);
        unlink_entity(&conn, &m1, &dave).unwrap();
        assert_eq!(meetings_of("Dave Holt"), 0);

        // Corrected to a name the meeting has already, both linked.
        record("m1", &said);
        link_name(&conn, &m1, &person("Ada"), Some(&ada), 3).unwrap();
        link_name(&conn, &m1, &person("Ada Stone"), Some(&ada), 3).unwrap();
        correct_name(&conn, &m1, "Ada", "Ada Stone").unwrap();
        let heard = read_meeting_knowledge(&conn, &m1).unwrap().entities;
        assert_eq!(heard.iter().filter(|name| name.name == "Ada Stone").count(), 1);
        assert_eq!((heard.len(), meetings_of("Ada Stone")), (2, 1));
    }

    // Someone removed comes back with the next invitation, or a memory about them becomes one about the user.
    #[test]
    fn someone_removed_stays_away_with_their_memories() {
        let conn = open_test_db();
        insert_meeting(&conn, "m1", 1);
        insert_meeting(&conn, "m2", 2);
        let event = CalendarMeta::read(Some(
            r#"{"participants":[{"name":"Ada Stone","email":"ada@example.com"}]}"#,
        ))
        .unwrap();
        invite_people(&conn, &"m1".into(), &event, 1).unwrap();
        record_meeting_knowledge(&conn, &"m1".into(), &knowledge(&[("Ada", PERSON)], &[]), 1).unwrap();
        let memory = crate::memories::MemoryInput {
            id: None,
            text: "Prefers Slack".into(),
            source: "you".into(),
            about: Some(person("Ada Stone")),
            pinned: false,
        };
        crate::memories::save_memory(&conn, &memory, 1).unwrap();
        let ada = find_id(&conn, "Ada Stone");
        assert_eq!(get_entity(&conn, &ada).unwrap().unwrap().memory_count, 1);

        remove_entity(&conn, &ada).unwrap();
        assert_eq!(
            count(&conn, "MATCH (n) RETURN count(n) AS n"),
            0,
            "no memory left about no one"
        );
        invite_people(&conn, &"m2".into(), &event, 2).unwrap();
        assert!(list_persons(&conn).is_empty());
        assert_eq!(mentioned(&conn, "m1"), ["Ada"], "the meeting still says so");

        let card = EntityEdit {
            id: None,
            entity_type: PERSON.into(),
            profile: EntityProfile {
                name: "Ada Stone".into(),
                emails: vec!["ada@example.com".into()],
                ..EntityProfile::default()
            },
            is_self: false,
            combine: false,
        };
        save_entity(&conn, card, 3).unwrap();
        invite_people(&conn, &"m2".into(), &event, 3).unwrap();
        assert_eq!(count(&conn, "MATCH (:Meeting)-[r:INVITED]->() RETURN count(r) AS n"), 1);
        set_self(&conn, &find_id(&conn, "Ada Stone")).unwrap();
        assert!(remove_entity(&conn, &find_id(&conn, "Ada Stone")).is_err(), "the user");
    }
}
