//! What each page shows: entities found by name, one with all that is known about it, who a meeting is with, and what else it relates to.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::entities::{EntityHit, MeetingRef, list_meetings_by_id};
use super::graph::{query_ids, query_rows};
use super::names::{SELF_NAME, find_current_id, find_entity, find_self, list_person_names, normalize_name};
use super::profiles::{EntityProfile, USER_SOURCE, is_edited, read_profile};
use super::{EntityId, MAX_INVITED, ORGANIZATION, PERSON};
use crate::Result;
use crate::meetings::calendar_meta::CalendarMeta;
use crate::meetings::todos::{TodoWithReminder, list_todos_with_reminders};
use crate::meetings::{MeetingId, TodoId};
use crate::memories::is_memory_on;
use crate::search::{NameKind, find_names, list_related_sources};
use crate::sessions::items::ItemKind;

/// Most entities one find returns.
const MAX_FOUND: i64 = 500;
/// Most of each thing an entity's page or a person's brief lists.
const MAX_LISTED: usize = 20;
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
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct EntityRelation {
    pub relation: String,
    pub other_id: EntityId,
    pub other: String,
    pub other_type: String,
    pub outgoing: bool,
    /// The newest meeting that stated it; none when the user did.
    pub meeting: Option<MeetingRef>,
}

/// What is known about one entity: the newest of each and how many there are in all, and every meeting.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct EntityDetail {
    pub entity: EntityHit,
    /// Its card: the user's words, with the organization meetings give where they wrote none.
    pub profile: EntityProfile,
    /// What the user approved; none while Memory is off.
    pub facts: Vec<String>,
    pub fact_count: i64,
    pub open_todos: Vec<TodoWithReminder>,
    pub open_todo_count: i64,
    /// The user's own, from meetings with this person.
    pub your_todos: Vec<TodoWithReminder>,
    pub your_todo_count: i64,
    /// The newest it came up in; for a person, one they were invited to counts.
    pub last_meeting: Option<MeetingRef>,
    /// The organization a person is of: as the user put it, else as the newest meeting that said so.
    pub belongs_to: Option<EntityRelation>,
    pub relations: Vec<EntityRelation>,
    pub relation_count: i64,
    /// All of them, newest first.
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

/// An open to-do, whose it is, and whether it is the user's (theirs by name, or no one's named).
pub(super) struct OwnedTodo {
    pub(super) todo: TodoWithReminder,
    pub(super) owner: Option<EntityId>,
    pub(super) yours: bool,
}

/// Every open to-do with its owner: who the name meant in its meeting, else who goes by it.
pub(super) fn list_owned_todos(conn: &Connection) -> Result<Vec<OwnedTodo>> {
    #[derive(Deserialize)]
    struct Used {
        meeting: MeetingId,
        name: String,
        id: EntityId,
    }
    let (todos, _) = list_todos_with_reminders(conn, None, Some(false), Some(u32::MAX), None)?;
    // Every meeting's people in one read: a list of ids inside the query is slower than them all.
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
    Ok(todos
        .into_iter()
        .map(|todo| {
            let name = normalize_name(todo.owner.as_deref().unwrap_or_default());
            let in_meeting = todo.meeting_id.clone().and_then(|id| used.get(&(id, name.clone())));
            let owner = in_meeting.or_else(|| known.get(&name)).cloned();
            let yours =
                name.is_empty() || name == SELF_NAME || (owner.is_some() && owner.as_ref() == known.get(SELF_NAME));
            OwnedTodo { todo, owner, yours }
        })
        .collect())
}

/// A to-do's place by due: dated before undated, then soonest first.
type DueOrder = (bool, Option<((i32, u32, u32), (u32, u32))>);

pub(super) fn due_order(todo: &TodoWithReminder) -> DueOrder {
    (todo.due.is_none(), todo.due.map(|due| due.sort_key()))
}

/// The to-dos `keep` picks.
fn pick_todos(todos: &[OwnedTodo], keep: impl Fn(&OwnedTodo) -> bool) -> Vec<TodoWithReminder> {
    todos.iter().filter(|t| keep(t)).map(|t| t.todo.clone()).collect()
}

/// Which nodes are known entities: all of them or, while Memory is off, those a meeting links to or the user filled in.
pub(super) fn known_entity(memory_on: bool) -> &'static str {
    if memory_on {
        "e.kind IS NOT NULL"
    } else {
        "e.kind IS NOT NULL AND (e.edited = true OR (:Meeting)-->(e))"
    }
}

/// An entity by every name it goes by, for finding it by name.
#[derive(Debug, Deserialize)]
pub(crate) struct KnownNames {
    pub(crate) id: EntityId,
    pub(crate) name: String,
    pub(crate) kind: String,
    pub(crate) updated_at: i64,
    #[serde(skip)]
    pub(crate) other_names: Vec<String>,
}

/// Every known entity (while Memory is off, those a meeting links to), with its other names.
pub(crate) fn list_known_names(conn: &Connection) -> Result<Vec<KnownNames>> {
    let mut known: Vec<KnownNames> = query_rows(
        conn,
        &format!(
            "MATCH (e) WHERE {}
             RETURN DISTINCT e.id AS id, e.name AS name, e.kind AS kind, e.updated_at AS updated_at",
            known_entity(is_memory_on(conn)?)
        ),
        json!({}),
    )?;
    let mut others: HashMap<EntityId, Vec<String>> = HashMap::new();
    let mut stmt = conn.prepare("SELECT entity_id, name_key FROM entity_names WHERE name_key <> ?1")?;
    let mut rows = stmt.query([SELF_NAME])?;
    while let Some(row) = rows.next()? {
        others.entry(row.get(0)?).or_default().push(row.get(1)?);
    }
    for entity in &mut known {
        entity.other_names = others.remove(&entity.id).unwrap_or_default();
    }
    Ok(known)
}

/// Entities (of `kind`, when given): those `query` names, the closest first; with no query the most discussed, then newest.
pub fn find_entities(conn: &Connection, query: &str, kind: Option<&str>, limit: i64) -> Result<Vec<FoundEntity>> {
    find_among(conn, query, kind, limit, &list_owned_todos(conn)?)
}

/// `find_entities`, with the open to-dos already read.
pub(super) fn find_among(
    conn: &Connection,
    query: &str,
    kind: Option<&str>,
    limit: i64,
    todos: &[OwnedTodo],
) -> Result<Vec<FoundEntity>> {
    let limit = limit.clamp(1, MAX_FOUND);
    let memory_on = is_memory_on(conn)?;
    let found = if normalize_name(query).is_empty() {
        let of_kind = if kind.is_some() {
            "e.kind = $kind"
        } else {
            "e.id IS NOT NULL"
        };
        list_hits(conn, of_kind, json!({ "kind": kind, "limit": limit }), memory_on)?
    } else {
        let named = find_names(conn, query, &[NameKind::Entity])?.into_iter();
        let ids: Vec<String> = named
            .filter(|hit| kind.is_none_or(|kind| hit.sort == kind))
            .map(|hit| hit.id)
            .take(usize::try_from(limit).unwrap_or(usize::MAX))
            .collect();
        let mut hits = list_hits(conn, "e.id IN $ids", json!({ "ids": ids, "limit": limit }), memory_on)?;
        hits.sort_by_key(|hit| ids.iter().position(|id| *id == hit.id.0));
        hits
    };
    let mut active: HashSet<EntityId> = todos.iter().filter_map(|t| t.owner.clone()).collect();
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

/// The known entities `condition` keeps, most discussed first, then newest.
fn list_hits(conn: &Connection, condition: &str, params: Value, memory_on: bool) -> Result<Vec<EntityHit>> {
    query_rows(
        conn,
        &format!(
            "MATCH (e) WHERE {} AND {condition} OPTIONAL MATCH (m:Meeting)-[:DISCUSSED]->(e)
             RETURN e.id AS id, e.name AS name, e.kind AS entity_type, count(DISTINCT m) AS meetings, e.updated_at AS updated_at
             ORDER BY meetings DESC, updated_at DESC LIMIT $limit",
            known_entity(memory_on)
        ),
        params,
    )
}

/// The first `MAX_LISTED` of `items`, and how many there were.
fn take_listed<T>(mut items: Vec<T>) -> (Vec<T>, i64) {
    let count = i64::try_from(items.len()).unwrap_or(i64::MAX);
    items.truncate(MAX_LISTED);
    (items, count)
}

/// What the user approved about an entity, newest first (the user's own page also those about no one); nothing while Memory is off.
fn list_facts(conn: &Connection, id: &EntityId, memory_on: bool) -> Result<Vec<String>> {
    #[derive(Deserialize)]
    struct Fact {
        text: String,
        about: Option<EntityId>,
    }
    if !memory_on {
        return Ok(Vec::new());
    }
    let is_user = find_self(conn)?.as_ref() == Some(id);
    let facts = query_rows::<Fact>(
        conn,
        "MATCH (f:Fact) OPTIONAL MATCH (f)-[:ABOUT]->(e) RETURN f.text AS text, e.id AS about ORDER BY f.updated_at DESC",
        json!({}),
    )?;
    Ok(facts
        .into_iter()
        .filter(|fact| fact.about.as_ref() == Some(id) || (is_user && fact.about.is_none()))
        .map(|fact| fact.text)
        .collect())
}

/// The entity as lists show it; none when it is gone, or known only from a memory while Memory is off.
pub(super) fn get_hit(conn: &Connection, id: &EntityId, memory_on: bool) -> Result<Option<EntityHit>> {
    Ok(query_rows(
        conn,
        &format!(
            "MATCH (e {{id: $id}}) WHERE {} OPTIONAL MATCH (m:Meeting)-[:DISCUSSED]->(e)
             RETURN e.id AS id, e.name AS name, e.kind AS entity_type, count(DISTINCT m) AS meetings",
            known_entity(memory_on)
        ),
        json!({ "id": id }),
    )?
    .pop())
}

/// The person the user said they are; none until they say.
pub fn get_self(conn: &Connection) -> Result<Option<EntityHit>> {
    let Some(id) = find_self(conn)? else {
        return Ok(None);
    };
    get_hit(conn, &id, is_memory_on(conn)?)
}

/// Whose an open to-do is; none when no one known goes by its owner's name.
pub fn get_todo_owner(conn: &Connection, id: &TodoId) -> Result<Option<EntityHit>> {
    let owned = list_owned_todos(conn)?.into_iter().find(|t| t.todo.id == *id);
    let Some(owner) = owned.and_then(|t| t.owner) else {
        return Ok(None);
    };
    get_hit(conn, &owner, is_memory_on(conn)?)
}

/// The name and type of the entity `id` is now; None when it is gone.
pub(crate) fn find_hit(conn: &Connection, id: &EntityId) -> Result<Option<EntityHit>> {
    get_hit(conn, &find_current_id(conn, id)?, is_memory_on(conn)?)
}

/// Every meeting a person was invited to or came up in, newest first.
fn list_met(conn: &Connection, id: &EntityId) -> Result<Vec<MeetingRef>> {
    let met = query_ids(
        conn,
        "MATCH (m:Meeting)-->({id: $id}) RETURN DISTINCT m.id AS id",
        json!({ "id": id }),
    )?;
    list_meetings_by_id(conn, &met)
}

/// The user's own open to-dos from the meetings `met`.
fn pick_yours(todos: &[OwnedTodo], met: &[MeetingRef]) -> Vec<TodoWithReminder> {
    let met: HashSet<&MeetingId> = met.iter().map(|m| &m.id).collect();
    pick_todos(todos, |t| {
        t.yours && t.todo.meeting_id.as_ref().is_some_and(|id| met.contains(id))
    })
}

/// Whether a relation says which organization a person is of.
pub(super) fn is_membership(kind: &str, relation: &EntityRelation) -> bool {
    kind == PERSON && relation.outgoing && relation.other_type == ORGANIZATION
}

/// What is known about the entity with this id, or the one it was merged into; none when there is no such entity.
pub fn get_entity(conn: &Connection, id: &EntityId) -> Result<Option<EntityDetail>> {
    #[derive(Deserialize)]
    struct Stated {
        relation: String,
        other_id: EntityId,
        other: String,
        other_type: String,
        outgoing: bool,
        meeting_id: MeetingId,
    }
    impl Stated {
        fn is_users(&self) -> bool {
            self.meeting_id.as_str() == USER_SOURCE
        }
    }
    let id = &find_current_id(conn, id)?;
    let memory_on = is_memory_on(conn)?;
    let Some(entity) = get_hit(conn, id, memory_on)? else {
        return Ok(None);
    };
    let mut stated: Vec<Stated> = query_rows(
        conn,
        "MATCH ({id: $id})-[r:RELATES]->(o) RETURN r.type AS relation, o.id AS other_id, o.name AS other, o.kind AS other_type, true AS outgoing, r.source AS meeting_id",
        json!({ "id": id }),
    )?;
    stated.extend(query_rows::<Stated>(
        conn,
        "MATCH ({id: $id})<-[r:RELATES]-(o) RETURN r.type AS relation, o.id AS other_id, o.name AS other, o.kind AS other_type, false AS outgoing, r.source AS meeting_id",
        json!({ "id": id }),
    )?);
    let meetings = query_ids(
        conn,
        "MATCH (m:Meeting)-[:DISCUSSED]->({id: $id}) RETURN DISTINCT m.id AS id",
        json!({ "id": id }),
    )?;
    let meetings = list_meetings_by_id(conn, &meetings)?;
    let order: HashMap<&MeetingId, usize> = meetings.iter().enumerate().map(|(at, m)| (&m.id, at)).collect();
    // What the user said first, then as the newest meeting put it.
    stated.sort_by_key(|r| (!r.is_users(), order.get(&r.meeting_id).copied().unwrap_or(usize::MAX)));
    // Each once, however many meetings stated it.
    let mut seen = HashSet::new();
    stated.retain(|r| seen.insert((r.relation.to_lowercase(), r.other_id.clone(), r.outgoing)));
    let relations = stated.into_iter().filter_map(|r| {
        let meeting = if r.is_users() {
            None
        } else {
            Some(meetings.get(*order.get(&r.meeting_id)?)?.clone())
        };
        Some(EntityRelation {
            relation: r.relation,
            other_id: r.other_id,
            other: r.other,
            other_type: r.other_type,
            outgoing: r.outgoing,
            meeting,
        })
    });
    let relations: Vec<EntityRelation> = relations.collect();
    let is_edited = is_edited(conn, id)?;
    let belongs_to = relations
        .iter()
        .find(|r| is_membership(&entity.entity_type, r) && (!is_edited || r.meeting.is_none()))
        .cloned();
    let mut profile = read_profile(conn, id)?;
    if let Some(organization) = &belongs_to {
        profile.organization.get_or_insert_with(|| organization.other.clone());
    }
    let (relations, relation_count) = take_listed(relations);
    let (facts, fact_count) = take_listed(list_facts(conn, id, memory_on)?);
    let todos = list_owned_todos(conn)?;
    let is_someone_else = entity.entity_type == PERSON && find_self(conn)?.as_ref() != Some(id);
    let met = if is_someone_else {
        list_met(conn, id)?
    } else {
        Vec::new()
    };
    let (your_todos, your_todo_count) = take_listed(pick_yours(&todos, &met));
    let last_meeting = met.first().or(meetings.first()).cloned();
    let (open_todos, open_todo_count) = take_listed(pick_todos(&todos, |t| t.owner.as_ref() == Some(id)));
    Ok(Some(EntityDetail {
        entity,
        profile,
        facts,
        fact_count,
        open_todos,
        open_todo_count,
        your_todos,
        your_todo_count,
        last_meeting,
        belongs_to,
        relations,
        relation_count,
        meetings,
    }))
}

/// Who a calendar event is with, of the people already known, in the event's order; no one for a large event.
pub fn prepare_meeting(conn: &Connection, event: &CalendarMeta) -> Result<Vec<PersonBrief>> {
    if event.participants.len() > MAX_INVITED {
        return Ok(Vec::new());
    }
    let memory_on = is_memory_on(conn)?;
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
        let Some(person) = get_hit(conn, &id, memory_on)? else {
            continue;
        };
        let met = list_met(conn, &id)?;
        briefs.push(PersonBrief {
            person,
            their_todos: take_listed(pick_todos(&todos, |t| t.owner.as_ref() == Some(&id))).0,
            your_todos: take_listed(pick_yours(&todos, &met)).0,
            last_meeting: met.into_iter().next(),
            facts: take_listed(list_facts(conn, &id, memory_on)?).0,
        });
    }
    Ok(briefs)
}

/// What these meetings discussed, the user left out: first what most of them did, then the most discussed of all.
pub fn list_meeting_entities(conn: &Connection, meetings: &[MeetingId]) -> Result<Vec<EntityHit>> {
    let mut entities: Vec<EntityHit> = query_rows(
        conn,
        "MATCH (given:Meeting)-[:DISCUSSED]->(e) WHERE given.id IN $ids OPTIONAL MATCH (m:Meeting)-[:DISCUSSED]->(e)
         RETURN e.id AS id, e.name AS name, e.kind AS entity_type, count(DISTINCT m) AS meetings, count(DISTINCT given) AS shared
         ORDER BY shared DESC, meetings DESC",
        json!({ "ids": meetings }),
    )?;
    let user = find_self(conn)?;
    entities.retain(|e| Some(&e.id) != user.as_ref());
    Ok(entities)
}

/// What a meeting discussed, the meetings it shares that with (rarer names count more; the user never does), and similar ones.
pub fn get_meeting_relations(conn: &Connection, id: &MeetingId) -> Result<MeetingRelations> {
    #[derive(Deserialize)]
    struct Discussed {
        meeting: String,
        entity: EntityId,
    }
    let entities = list_meeting_entities(conn, std::slice::from_ref(id))?;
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
    use crate::knowledge::testing::find_id;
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
        let event = read_event(r#"["Priya", "Zed"]"#);
        let count_seen = || {
            let drawn = get_knowledge_graph(&conn, None, 50).unwrap().nodes;
            let briefs = prepare_meeting(&conn, &event).unwrap();
            (
                get_entity(&conn, &priya).unwrap().unwrap().facts.len(),
                briefs.iter().map(|b| b.facts.len()).collect::<Vec<_>>(),
                drawn.iter().filter(|node| node.kind == "fact").count(),
                find_entities(&conn, "", None, 50)
                    .unwrap()
                    .iter()
                    .map(|f| f.prominent)
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(count_seen(), (1, vec![1, 1], 2, vec![true, true]));

        let off = SettingsSetInput {
            key: "personalization".into(),
            value: r#"{"memory":{"enabled":false}}"#.into(),
        };
        set_setting(&conn, &off).unwrap();
        assert_eq!(count_seen(), (0, vec![0], 0, vec![false]));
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
        let find_owner = |id: &str| get_todo_owner(&conn, &TodoId(id.into())).unwrap().map(|e| e.name);
        assert_eq!(find_owner("full").as_deref(), Some("Priya Raman"));
        assert_eq!(find_owner("mine"), None, "no one has said who the user is");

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
        assert!(get_self(&conn).unwrap().is_none());
        set_self(&conn, &find_id(&conn, "Me")).unwrap();
        assert_eq!(get_self(&conn).unwrap().unwrap().name, "Me");

        let related = get_meeting_relations(&conn, &"now".into()).unwrap();

        let shared: Vec<(&str, &str)> = related
            .shared
            .iter()
            .map(|s| (s.meeting.id.as_str(), s.names[0].as_str()))
            .collect();
        assert_eq!(shared, [("rare", "Rare"), ("commoner", "Common"), ("common", "Common")]);
        assert_eq!(related.entities.len(), 2, "the user isn't listed");
    }
    // A memory saved about no one is about the user, so the user's own page holds it.
    #[test]
    fn the_users_page_holds_the_memories_about_them() {
        let conn = open_test_db();
        insert_discussed(&conn, "m1", 1, &["Me", "Priya"]);
        let me = find_id(&conn, "Me");
        set_self(&conn, &me).unwrap();
        let memory = MemoryInput {
            id: None,
            text: "Prefers mornings".into(),
            source: "you".into(),
            about: None,
            pinned: false,
        };
        save_memory(&conn, &memory, 2).unwrap();
        assert_eq!(get_entity(&conn, &me).unwrap().unwrap().facts, ["Prefers mornings"]);
        let priya = find_id(&conn, "Priya");
        assert!(get_entity(&conn, &priya).unwrap().unwrap().facts.is_empty());
    }

    // A year and more of work: every read a screen waits on stays quick as the graph grows.
    #[test]
    #[ignore = "a speed check, for a release build"]
    fn reads_stay_quick_on_a_big_graph() {
        let conn = open_test_db();
        for m in 0..500_usize {
            // Two people in most meetings, some in a few, and the rest in one.
            let mut people = vec!["Common 0".to_string(), format!("Common {}", m % 2 + 1)];
            people.extend((0..6).map(|n| format!("Some {}", (m * 7 + n * 31) % 300)));
            people.extend((0..4).map(|n| format!("Once {m}-{n}")));
            let names: Vec<&str> = people.iter().map(String::as_str).collect();
            insert_discussed(&conn, &format!("m{m}"), m as i64, &names);
            conn.execute(
                "INSERT INTO todos (id, meeting_id, text, owner, completed, source, created_at) VALUES (?1, ?2, 'Do it', ?3, 0, 'ai', 1)",
                rusqlite::params![format!("t{m}"), format!("m{m}"), people[2]],
            )
            .unwrap();
        }
        let common = find_id(&conn, "Common 0");
        let event = read_event(r#"["Common 0", "Common 1", "Some 7"]"#);
        let time = |what: &str, read: &dyn Fn()| {
            let start = std::time::Instant::now();
            read();
            eprintln!("{what}: {:?}", start.elapsed());
        };
        time("list", &|| drop(find_entities(&conn, "", None, 500).unwrap()));
        time("find", &|| drop(find_entities(&conn, "some 2", None, 5).unwrap()));
        time("page", &|| drop(get_entity(&conn, &common).unwrap()));
        time("owner", &|| drop(get_todo_owner(&conn, &TodoId("t9".into())).unwrap()));
        time("brief", &|| drop(prepare_meeting(&conn, &event).unwrap()));
        time("related", &|| {
            drop(get_meeting_relations(&conn, &"m250".into()).unwrap())
        });
        time("graph", &|| drop(get_knowledge_graph(&conn, None, 300).unwrap()));
        time("around", &|| {
            drop(get_knowledge_graph(&conn, Some(common.as_str()), 300).unwrap())
        });
        time("record", &|| {
            insert_discussed(&conn, "new", 999, &["Common 0", "Some 7", "New"])
        });
    }
}
