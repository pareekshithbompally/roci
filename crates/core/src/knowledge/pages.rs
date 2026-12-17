//! What each page shows: entities found by name, one with all that is known about it, who a meeting is with, and what else it relates to.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::entities::{EntityHit, MeetingRef, list_meetings_by_id};
use super::graph::{query_ids, query_rows};
use super::names::{
    SELF_NAME, find_entity, find_ids_by_other_name, find_self, list_other_names, list_person_names, normalize_name,
};
use super::{EntityId, PERSON};
use crate::Result;
use crate::meetings::MeetingId;
use crate::meetings::calendar_meta::CalendarMeta;
use crate::meetings::todos::{TodoWithReminder, list_todos_with_reminders};
use crate::memories::is_memory_on;
use crate::search::list_related_sources;
use crate::sessions::items::ItemKind;

/// Most entities one find returns.
const MAX_FOUND: i64 = 50;
/// Most meetings listed as sharing names with one, and as similar to it.
const MAX_RELATED: usize = 5;
/// How close in meaning (cosine) a meeting is to be called similar.
const MIN_SIMILARITY: f64 = 0.6;

/// An entity found by name.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct FoundEntity {
    pub entity: EntityHit,
    /// One of the main ones: in two or more meetings, or with an open to-do or a saved fact.
    pub prominent: bool,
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

/// Everything known about one entity.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct EntityDetail {
    pub entity: EntityHit,
    pub other_names: Vec<String>,
    /// What the user approved; none while Memory is off.
    pub facts: Vec<String>,
    pub open_todos: Vec<TodoWithReminder>,
    pub relations: Vec<EntityRelation>,
    /// Newest first.
    pub meetings: Vec<MeetingRef>,
}

/// Someone a coming meeting is with, and what is open between them and the user.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct PersonBrief {
    pub person: EntityHit,
    pub their_todos: Vec<TodoWithReminder>,
    /// The user's own, from meetings with them.
    pub your_todos: Vec<TodoWithReminder>,
    pub last_meeting: Option<MeetingRef>,
    /// What the user approved; none while Memory is off.
    pub facts: Vec<String>,
}

/// Another meeting that discussed the same people, organizations or projects.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct SharedMeeting {
    pub meeting: MeetingRef,
    /// What both discussed, the rarest first.
    pub names: Vec<String>,
}

/// What a meeting relates to.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct MeetingRelations {
    pub entities: Vec<EntityHit>,
    pub shared: Vec<SharedMeeting>,
    /// Close in meaning, sharing no names.
    pub similar: Vec<MeetingRef>,
}

/// An open to-do, whose it is, and whether that is the user.
struct OwnedTodo {
    todo: TodoWithReminder,
    owner: Option<EntityId>,
    yours: bool,
}

/// Every open to-do with its owner: who the name meant in its meeting, else who goes by it.
fn list_owned_todos(conn: &Connection) -> Result<Vec<OwnedTodo>> {
    #[derive(Deserialize)]
    struct Used {
        meeting: MeetingId,
        name: String,
        id: EntityId,
    }
    let used: HashMap<(MeetingId, String), EntityId> = query_rows::<Used>(
        conn,
        "MATCH (m:Meeting)-[r:DISCUSSED]->(p:Person) RETURN m.id AS meeting, r.name AS name, p.id AS id",
        json!({}),
    )?
    .into_iter()
    .map(|link| ((link.meeting, link.name), link.id))
    .collect();
    let known: HashMap<String, EntityId> = list_person_names(conn)?
        .into_iter()
        .map(|person| (person.name, person.id))
        .collect();
    let (todos, _) = list_todos_with_reminders(conn, None, Some(false), Some(u32::MAX), None)?;
    Ok(todos
        .into_iter()
        .map(|todo| {
            let name = normalize_name(todo.owner.as_deref().unwrap_or_default());
            let in_meeting = todo.meeting_id.clone().and_then(|id| used.get(&(id, name.clone())));
            let owner = in_meeting.or_else(|| known.get(&name)).cloned();
            let yours = name == SELF_NAME || (owner.is_some() && owner.as_ref() == known.get(SELF_NAME));
            OwnedTodo { todo, owner, yours }
        })
        .collect())
}

/// The to-dos `keep` picks.
fn pick_todos(todos: &[OwnedTodo], keep: impl Fn(&OwnedTodo) -> bool) -> Vec<TodoWithReminder> {
    todos.iter().filter(|t| keep(t)).map(|t| t.todo.clone()).collect()
}

/// Where a read of known entities starts: all of them or, while Memory is off, those a meeting links to.
pub(super) fn match_known(memory_on: bool) -> &'static str {
    if memory_on {
        "MATCH (e)"
    } else {
        "MATCH (:Meeting)-->(e)"
    }
}

/// Entities one of whose names contains `query` (all when empty), most discussed first, then the most recent.
pub fn find_entities(conn: &Connection, query: &str, limit: i64) -> Result<Vec<FoundEntity>> {
    let query = normalize_name(query);
    let memory_on = is_memory_on(conn)?;
    let found: Vec<EntityHit> = query_rows(
        conn,
        &format!(
            "{} WHERE e.kind IS NOT NULL AND (e.key CONTAINS $query OR e.id IN $named)
             OPTIONAL MATCH (m:Meeting)-[:DISCUSSED]->(e)
             RETURN e.id AS id, e.name AS name, e.kind AS entity_type, count(DISTINCT m) AS meetings, e.updated_at AS updated_at
             ORDER BY meetings DESC, updated_at DESC LIMIT $limit",
            match_known(memory_on)
        ),
        json!({ "query": query, "named": find_ids_by_other_name(conn, &query)?, "limit": limit.clamp(1, MAX_FOUND) }),
    )?;
    let mut active: HashSet<EntityId> = list_owned_todos(conn)?.into_iter().filter_map(|t| t.owner).collect();
    if memory_on {
        let remembered = query_ids(
            conn,
            "MATCH (:Fact)-[:ABOUT]->(e) RETURN DISTINCT e.id AS id",
            json!({}),
        )?;
        active.extend(remembered.into_iter().map(EntityId));
    }
    Ok(found
        .into_iter()
        .map(|entity| FoundEntity {
            prominent: entity.meetings > 1 || active.contains(&entity.id),
            entity,
        })
        .collect())
}

/// What the user approved about an entity, newest first; nothing while Memory is off.
fn list_facts(conn: &Connection, id: &EntityId) -> Result<Vec<String>> {
    #[derive(Deserialize)]
    struct Fact {
        text: String,
    }
    if !is_memory_on(conn)? {
        return Ok(Vec::new());
    }
    let facts = query_rows::<Fact>(
        conn,
        "MATCH (f:Fact)-[:ABOUT]->({id: $id}) RETURN f.text AS text ORDER BY f.updated_at DESC",
        json!({ "id": id }),
    )?;
    Ok(facts.into_iter().map(|fact| fact.text).collect())
}

/// The entity as lists show it; none when it is gone.
fn get_hit(conn: &Connection, id: &EntityId) -> Result<Option<EntityHit>> {
    Ok(query_rows(
        conn,
        "MATCH (e {id: $id}) WHERE e.kind IS NOT NULL OPTIONAL MATCH (m:Meeting)-[:DISCUSSED]->(e)
         RETURN e.id AS id, e.name AS name, e.kind AS entity_type, count(DISTINCT m) AS meetings",
        json!({ "id": id }),
    )?
    .pop())
}

/// Everything about the entity with this id; none when there is no such entity.
pub fn get_entity(conn: &Connection, id: &EntityId) -> Result<Option<EntityDetail>> {
    let Some(entity) = get_hit(conn, id)? else {
        return Ok(None);
    };
    let mut relations: Vec<EntityRelation> = query_rows(
        conn,
        "MATCH ({id: $id})-[r:RELATES]->(o) RETURN r.type AS relation, o.name AS other, o.kind AS other_type, true AS outgoing, r.source AS meeting_id",
        json!({ "id": id }),
    )?;
    relations.extend(query_rows::<EntityRelation>(
        conn,
        "MATCH ({id: $id})<-[r:RELATES]-(o) RETURN r.type AS relation, o.name AS other, o.kind AS other_type, false AS outgoing, r.source AS meeting_id",
        json!({ "id": id }),
    )?);
    let meetings = query_ids(
        conn,
        "MATCH (m:Meeting)-[:DISCUSSED]->({id: $id}) RETURN DISTINCT m.id AS id",
        json!({ "id": id }),
    )?;
    Ok(Some(EntityDetail {
        entity,
        other_names: list_other_names(conn, id)?,
        facts: list_facts(conn, id)?,
        open_todos: pick_todos(&list_owned_todos(conn)?, |t| t.owner.as_ref() == Some(id)),
        relations,
        meetings: list_meetings_by_id(conn, &meetings)?,
    }))
}

/// Who a calendar event is with, of the people already known, in the event's order.
pub fn prepare_meeting(conn: &Connection, event: &CalendarMeta) -> Result<Vec<PersonBrief>> {
    let user = find_self(conn)?;
    let mut people: Vec<EntityId> = Vec::new();
    for guest in event.participants.iter().filter(|p| p.is_coming_guest()) {
        for name in [guest.email(), guest.name()].into_iter().flatten() {
            if let Some(id) = find_entity(conn, PERSON, name)? {
                if Some(&id) != user.as_ref() && !people.contains(&id) {
                    people.push(id);
                }
                break;
            }
        }
    }
    let todos = list_owned_todos(conn)?;
    let mut briefs = Vec::with_capacity(people.len());
    for id in people {
        let Some(person) = get_hit(conn, &id)? else { continue };
        let met = query_ids(
            conn,
            "MATCH (m:Meeting)-->({id: $id}) RETURN DISTINCT m.id AS id",
            json!({ "id": id }),
        )?;
        let met = list_meetings_by_id(conn, &met)?;
        let is_with_them = |t: &OwnedTodo| met.iter().any(|m| Some(&m.id) == t.todo.meeting_id.as_ref());
        briefs.push(PersonBrief {
            person,
            their_todos: pick_todos(&todos, |t| t.owner.as_ref() == Some(&id)),
            your_todos: pick_todos(&todos, |t| t.yours && is_with_them(t)),
            last_meeting: met.into_iter().next(),
            facts: list_facts(conn, &id)?,
        });
    }
    Ok(briefs)
}

/// The entities these meetings discussed, the most discussed first.
pub fn list_meeting_entities(conn: &Connection, meetings: &[MeetingId]) -> Result<Vec<EntityHit>> {
    query_rows(
        conn,
        "MATCH (given:Meeting)-[:DISCUSSED]->(e) WHERE given.id IN $ids OPTIONAL MATCH (m:Meeting)-[:DISCUSSED]->(e)
         RETURN e.id AS id, e.name AS name, e.kind AS entity_type, count(DISTINCT m) AS meetings ORDER BY meetings DESC",
        json!({ "ids": meetings }),
    )
}

/// What a meeting discussed, the meetings it shares that with (rarer names count more; the user never does), and similar ones.
pub fn get_meeting_relations(conn: &Connection, id: &MeetingId) -> Result<MeetingRelations> {
    #[derive(Deserialize)]
    struct Discussed {
        meeting: String,
        entity: EntityId,
    }
    let user = find_self(conn)?;
    let mut entities = list_meeting_entities(conn, std::slice::from_ref(id))?;
    entities.retain(|e| Some(&e.id) != user.as_ref());
    let ids: Vec<&EntityId> = entities.iter().map(|e| &e.id).collect();
    let links: Vec<Discussed> = query_rows(
        conn,
        "MATCH (m:Meeting)-[:DISCUSSED]->(e) WHERE e.id IN $ids AND m.id <> $id RETURN DISTINCT m.id AS meeting, e.id AS entity",
        json!({ "ids": ids, "id": id }),
    )?;
    let total: f64 = conn.query_row("SELECT CAST(COUNT(*) AS REAL) FROM meetings", [], |row| row.get(0))?;
    let mut common: HashMap<&str, (f64, Vec<String>)> = HashMap::new();
    for entity in entities.iter().rev() {
        let rarity = (1.0 + total / entity.meetings.max(1) as f64).ln();
        for link in links.iter().filter(|link| link.entity == entity.id) {
            let (weight, names) = common.entry(&link.meeting).or_default();
            *weight += rarity;
            names.push(entity.name.clone());
        }
    }
    let sharing: Vec<String> = common.keys().map(|id| (*id).to_owned()).collect();
    let mut ranked: Vec<(f64, SharedMeeting)> = list_meetings_by_id(conn, &sharing)?
        .into_iter()
        .filter_map(|meeting| {
            let (weight, names) = common.remove(meeting.id.as_str())?;
            Some((weight, SharedMeeting { meeting, names }))
        })
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    let nearest = MAX_RELATED + ranked.len();
    let similar = list_related_sources(
        conn,
        ItemKind::Meeting,
        id.as_str(),
        &[ItemKind::Meeting],
        MIN_SIMILARITY,
        nearest,
    )?
    .into_iter()
    .filter(|found| !sharing.contains(&found.id))
    .take(MAX_RELATED)
    .map(|found| MeetingRef {
        id: MeetingId(found.id),
        title: found.title,
        created_at: found.at,
    })
    .collect();
    Ok(MeetingRelations {
        entities,
        shared: ranked.into_iter().take(MAX_RELATED).map(|(_, shared)| shared).collect(),
        similar,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knowledge::{EntityRef, MeetingKnowledge, get_knowledge_graph, record_meeting_knowledge, set_self};
    use crate::meetings::open_test_db;
    use crate::memories::{MemoryInput, save_memory};
    use crate::settings::values::{SettingsSetInput, set_setting};

    /// A meeting at time `at` that discussed `people`.
    fn insert_discussed(conn: &Connection, id: &str, at: i64, people: &[&str]) {
        conn.execute(
            "INSERT INTO meetings (id, title, created_at, updated_at) VALUES (?1, ?1, ?2, ?2)",
            rusqlite::params![id, at],
        )
        .unwrap();
        let entities = people.iter().map(|name| EntityRef {
            name: (*name).into(),
            entity_type: PERSON.into(),
        });
        let knowledge = MeetingKnowledge {
            entities: entities.collect(),
            relations: vec![],
        };
        record_meeting_knowledge(conn, &id.into(), &knowledge, at).unwrap();
    }

    fn find_id(conn: &Connection, name: &str) -> EntityId {
        let found = find_entities(conn, name, 50).unwrap();
        found.into_iter().find(|f| f.entity.name == name).unwrap().entity.id
    }

    fn read_event(participants: &str) -> CalendarMeta {
        CalendarMeta::read(Some(&format!(r#"{{"participants":{participants}}}"#))).unwrap()
    }

    // T5: with Memory off, no read returns a fact, nor someone known only from one.
    #[test]
    fn memory_off_hides_every_fact() {
        let conn = open_test_db();
        insert_discussed(&conn, "m1", 1, &["Priya"]);
        for name in ["Priya", "Zed"] {
            let memory = MemoryInput {
                id: None,
                text: format!("{name} prefers Slack"),
                source: "you".into(),
                about: Some(EntityRef {
                    name: name.into(),
                    entity_type: PERSON.into(),
                }),
                pinned: false,
            };
            save_memory(&conn, &memory, 2).unwrap();
        }
        let priya = find_id(&conn, "Priya");
        let event = read_event(r#"["Priya"]"#);
        let count_seen = || {
            let drawn = get_knowledge_graph(&conn, None, 50).unwrap().nodes;
            (
                get_entity(&conn, &priya).unwrap().unwrap().facts.len(),
                prepare_meeting(&conn, &event).unwrap()[0].facts.len(),
                drawn.iter().filter(|node| node.kind == "fact").count(),
                find_entities(&conn, "", 50)
                    .unwrap()
                    .iter()
                    .map(|f| f.prominent)
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(count_seen(), (1, 1, 2, vec![true, true]));

        let off = SettingsSetInput {
            key: "personalization".into(),
            value: r#"{"memory":{"enabled":false}}"#.into(),
        };
        set_setting(&conn, &off).unwrap();
        assert_eq!(count_seen(), (0, 0, 0, vec![false]));
    }

    // T6: a person's open to-dos are found under every name they go by, beside the user's own from meetings with them.
    #[test]
    fn a_brief_holds_what_is_open_both_ways() {
        let conn = open_test_db();
        insert_discussed(&conn, "m1", 1, &["Priya", "Priya Raman"]);
        insert_discussed(&conn, "m2", 2, &["Sam"]);
        conn.execute_batch(
            "INSERT INTO todos (id, meeting_id, text, owner, completed, source, created_at) VALUES
                 ('first', 'm1', 'Send the deck', 'Priya', 0, 'ai', 1),
                 ('full', NULL, 'Book a room', 'priya  raman', 0, 'user', 2),
                 ('done', 'm1', 'Old', 'Priya', 1, 'ai', 3),
                 ('mine', 'm1', 'Review it', 'You', 0, 'ai', 4),
                 ('elsewhere', 'm2', 'Call Sam', 'You', 0, 'ai', 5);",
        )
        .unwrap();
        let read_brief = || {
            let mut briefs = prepare_meeting(&conn, &read_event(r#"["Priya Raman", "Stranger"]"#)).unwrap();
            assert_eq!(briefs.len(), 1, "someone unknown is left out");
            let brief = briefs.remove(0);
            let list_ids = |todos: Vec<TodoWithReminder>| todos.into_iter().map(|t| t.id.0).collect::<Vec<_>>();
            assert_eq!(brief.last_meeting.unwrap().id.as_str(), "m1");
            (list_ids(brief.their_todos), list_ids(brief.your_todos))
        };
        assert_eq!(
            read_brief(),
            (vec!["full".to_string(), "first".to_string()], vec!["mine".to_string()])
        );

        conn.execute("UPDATE todos SET owner = 'Sam' WHERE id = 'full'", [])
            .unwrap();
        assert_eq!(read_brief().0, ["first"], "an owner edit shows at once");
    }

    // T7: a rarer shared name relates two meetings more, and the user never does.
    #[test]
    fn related_meetings_rank_by_the_rarest_name_they_share() {
        let conn = open_test_db();
        insert_discussed(&conn, "now", 9, &["Common", "Rare", "Me"]);
        insert_discussed(&conn, "rare", 1, &["Rare"]);
        insert_discussed(&conn, "common", 2, &["Common"]);
        insert_discussed(&conn, "commoner", 3, &["Common"]);
        insert_discussed(&conn, "mine", 4, &["Me"]);
        set_self(&conn, &find_id(&conn, "Me")).unwrap();

        let related = get_meeting_relations(&conn, &"now".into()).unwrap();

        let shared: Vec<(&str, &str)> = related
            .shared
            .iter()
            .map(|s| (s.meeting.id.as_str(), s.names[0].as_str()))
            .collect();
        assert_eq!(shared, [("rare", "Rare"), ("commoner", "Common"), ("common", "Common")]);
        assert_eq!(related.entities.len(), 2, "the user isn't listed");
    }
}
