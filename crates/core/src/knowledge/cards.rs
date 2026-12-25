//! The people, organizations and projects as cards: when each last came up, and the one thing worth knowing now.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use serde::Deserialize;
use serde_json::json;

use super::EntityId;
use super::entities::{EntityHit, MeetingRef, list_meetings_by_id};
use super::graph::query_rows;
use super::names::{find_self, normalize_name};
use super::pages::{EntityRelation, OwnedTodo, due_order, find_entities, is_membership, list_owned_todos};
use super::profiles::USER_SOURCE;
use crate::Result;
use crate::meetings::MeetingId;
use crate::meetings::todos::{TodoSection, TodoWithReminder};
use crate::memories::is_memory_on;

/// An entity as its card shows it.
#[derive(Debug)]
pub struct EntityCard {
    pub entity: EntityHit,
    /// The user said this is them.
    pub is_self: bool,
    /// A person's, as their card has it.
    pub role: Option<String>,
    /// The organization a person is of.
    pub organization: Option<String>,
    pub last_meeting: Option<MeetingRef>,
    /// What to say about it; none when nothing more is known.
    pub line: Option<EntityLine>,
    pub open_todos: i64,
    /// Those of them past their day.
    pub late_todos: i64,
}

/// The one thing a card says: the first of these there is.
#[derive(Debug)]
pub enum EntityLine {
    /// Their open to-do due soonest.
    Todo(Box<TodoWithReminder>),
    /// What the user last approved; never while Memory is off.
    Fact(String),
    /// Their organization, else what a meeting last said.
    Relation(EntityRelation),
}

/// `find_entities`, each as its card; with no query, those with open to-dos first, then the last met.
pub fn list_entity_cards(conn: &Connection, query: &str, kind: Option<&str>, limit: i64) -> Result<Vec<EntityCard>> {
    let todos = list_owned_todos(conn)?;
    let found = find_entities(conn, query, kind, limit)?;
    let user = find_self(conn)?;
    let shown: HashSet<&EntityId> = found.iter().map(|hit| &hit.id).collect();
    let mut met = list_last_meetings(conn, &shown)?;
    let mut facts = list_last_facts(conn, user.as_ref())?;
    let mut relations = list_main_relations(conn, &shown)?;
    let mut roles = list_roles(conn)?;
    let mut owned = group_by_owner(&todos);
    let mut cards: Vec<EntityCard> = found
        .into_iter()
        .map(|entity| {
            let id = &entity.id;
            let open = owned.remove(id).unwrap_or_default();
            let relation = relations.remove(id);
            let of = relation.as_ref().filter(|r| is_membership(&entity.entity_type, r));
            let organization = of.map(|r| r.other.clone());
            let next = open.iter().min_by_key(|todo| due_order(todo));
            let line = next
                .map(|todo| EntityLine::Todo(Box::new((*todo).clone())))
                .or_else(|| facts.remove(id).map(EntityLine::Fact))
                .or_else(|| relation.map(EntityLine::Relation));
            let late = open.iter().filter(|todo| todo.section == TodoSection::Overdue).count();
            EntityCard {
                is_self: user.as_ref() == Some(id),
                role: roles.remove(id),
                organization,
                last_meeting: met.remove(id),
                line,
                open_todos: i64::try_from(open.len()).unwrap_or(i64::MAX),
                late_todos: i64::try_from(late).unwrap_or(i64::MAX),
                entity,
            }
        })
        .collect();
    if normalize_name(query).is_empty() {
        cards.sort_by_key(|card| {
            let seen = card.last_meeting.as_ref().map(|meeting| meeting.created_at);
            Reverse((card.open_todos > 0, seen))
        });
    }
    Ok(cards)
}

/// The role on each card that has one.
pub(super) fn list_roles(conn: &Connection) -> Result<HashMap<EntityId, String>> {
    #[derive(Deserialize)]
    struct Held {
        id: EntityId,
        role: String,
    }
    let held: Vec<Held> = query_rows(
        conn,
        "MATCH (e) WHERE e.role IS NOT NULL RETURN e.id AS id, e.role AS role",
        json!({}),
    )?;
    let named = held.into_iter().filter(|held| !held.role.is_empty());
    Ok(named.map(|held| (held.id, held.role)).collect())
}

/// The open to-dos of everyone Roci knows.
fn group_by_owner(todos: &[OwnedTodo]) -> HashMap<EntityId, Vec<&TodoWithReminder>> {
    let mut owned: HashMap<EntityId, Vec<&TodoWithReminder>> = HashMap::new();
    for todo in todos {
        if let Some(owner) = &todo.owner {
            owned.entry(owner.clone()).or_default().push(&todo.todo);
        }
    }
    owned
}

/// The newest meeting each of `shown` came up in or was invited to.
fn list_last_meetings(conn: &Connection, shown: &HashSet<&EntityId>) -> Result<HashMap<EntityId, MeetingRef>> {
    #[derive(Deserialize)]
    struct Discussed {
        entity: EntityId,
        meeting: MeetingId,
    }
    // Every link in one read: a list of ids inside the query is slower than them all.
    let mut links: Vec<Discussed> = query_rows(
        conn,
        "MATCH (m:Meeting)-->(e) RETURN DISTINCT e.id AS entity, m.id AS meeting",
        json!({}),
    )?;
    links.retain(|link| shown.contains(&link.entity));
    let meetings = read_meetings(conn, links.iter().map(|link| &link.meeting))?;
    let mut last: HashMap<EntityId, MeetingRef> = HashMap::new();
    for link in links {
        let Some(meeting) = meetings.get(&link.meeting) else {
            continue;
        };
        let kept = last.entry(link.entity).or_insert_with(|| meeting.clone());
        if meeting.created_at > kept.created_at {
            *kept = meeting.clone();
        }
    }
    Ok(last)
}

/// These meetings by their ids.
fn read_meetings<'a>(
    conn: &Connection,
    ids: impl Iterator<Item = &'a MeetingId>,
) -> Result<HashMap<MeetingId, MeetingRef>> {
    let ids: HashSet<String> = ids.map(|id| id.0.clone()).collect();
    let ids: Vec<String> = ids.into_iter().collect();
    let read = list_meetings_by_id(conn, &ids)?;
    Ok(read.into_iter().map(|meeting| (meeting.id.clone(), meeting)).collect())
}

/// What was last approved about each entity; one about no one is about the user. None while Memory is off.
fn list_last_facts(conn: &Connection, user: Option<&EntityId>) -> Result<HashMap<EntityId, String>> {
    #[derive(Deserialize)]
    struct Fact {
        text: String,
        about: Option<EntityId>,
    }
    if !is_memory_on(conn)? {
        return Ok(HashMap::new());
    }
    let facts: Vec<Fact> = query_rows(
        conn,
        "MATCH (f:Fact) OPTIONAL MATCH (f)-[:ABOUT]->(e) RETURN f.text AS text, e.id AS about ORDER BY f.updated_at DESC",
        json!({}),
    )?;
    let mut last = HashMap::new();
    for fact in facts {
        if let Some(about) = fact.about.or_else(|| user.cloned()) {
            last.entry(about).or_insert(fact.text);
        }
    }
    Ok(last)
}

/// The relation that says most about each of `shown`: their organization, else the newest stated.
pub(super) fn list_main_relations(
    conn: &Connection,
    shown: &HashSet<&EntityId>,
) -> Result<HashMap<EntityId, EntityRelation>> {
    #[derive(Deserialize)]
    struct Stated {
        relation: String,
        from_id: EntityId,
        from_name: String,
        from_type: String,
        to_id: EntityId,
        to_name: String,
        to_type: String,
        meeting: MeetingId,
    }
    let stated: Vec<Stated> = query_rows(
        conn,
        "MATCH (a)-[r:RELATES]->(b) RETURN r.type AS relation, a.id AS from_id, a.name AS from_name, a.kind AS from_type,
             b.id AS to_id, b.name AS to_name, b.kind AS to_type, r.source AS meeting",
        json!({}),
    )?;
    let meetings = read_meetings(conn, stated.iter().map(|s| &s.meeting))?;
    let mut main: HashMap<EntityId, ((bool, i64), EntityRelation)> = HashMap::new();
    let mut keep = |id: EntityId, kind: &str, relation: EntityRelation| {
        // What the user said outranks every meeting.
        let stated_at = relation.meeting.as_ref().map_or(i64::MAX, |meeting| meeting.created_at);
        let rank = (is_membership(kind, &relation), stated_at);
        if shown.contains(&id) && main.get(&id).is_none_or(|(kept, _)| rank > *kept) {
            main.insert(id, (rank, relation));
        }
    };
    for s in stated {
        let meeting = meetings.get(&s.meeting).cloned();
        if meeting.is_none() && s.meeting.as_str() != USER_SOURCE {
            continue;
        }
        let relate = |other_id: &EntityId, other: &str, other_type: &str, outgoing: bool| EntityRelation {
            relation: s.relation.clone(),
            other_id: other_id.clone(),
            other: other.to_owned(),
            other_type: other_type.to_owned(),
            outgoing,
            meeting: meeting.clone(),
        };
        let (forward, back) = (
            relate(&s.to_id, &s.to_name, &s.to_type, true),
            relate(&s.from_id, &s.from_name, &s.from_type, false),
        );
        keep(s.from_id.clone(), &s.from_type, forward);
        keep(s.to_id.clone(), &s.to_type, back);
    }
    Ok(main.into_iter().map(|(id, (_, relation))| (id, relation)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knowledge::testing::{admit, find_id};
    use crate::knowledge::{
        EntityRef, MeetingKnowledge, ORGANIZATION, PERSON, RelationRef, record_meeting_knowledge, set_self,
    };
    use crate::meetings::open_test_db;

    // A card says the soonest open to-do, else who they are of; ticked off, it says the next thing.
    #[test]
    fn a_card_says_the_first_thing_there_is() {
        let conn = open_test_db();
        let entity = |name: &str, kind: &str| EntityRef {
            name: name.into(),
            entity_type: kind.into(),
        };
        let relation = |from: &str, relation: &str, to: &str| RelationRef {
            from: from.into(),
            relation: relation.into(),
            to: to.into(),
        };
        for (id, at) in [("old", 1), ("new", 2)] {
            conn.execute(
                "INSERT INTO meetings (id, title, created_at, updated_at) VALUES (?1, ?1, ?2, ?2)",
                rusqlite::params![id, at],
            )
            .unwrap();
        }
        let old = MeetingKnowledge {
            entities: vec![entity("Priya", PERSON), entity("Acme", ORGANIZATION)],
            relations: vec![relation("Priya", "works at", "Acme")],
        };
        let new = MeetingKnowledge {
            entities: vec![entity("Priya", PERSON), entity("Me", PERSON)],
            relations: vec![relation("Priya", "works with", "Me")],
        };
        admit(&conn, PERSON, &["Priya", "Me"]);
        admit(&conn, ORGANIZATION, &["Acme"]);
        record_meeting_knowledge(&conn, &"old".into(), &old, 1).unwrap();
        record_meeting_knowledge(&conn, &"new".into(), &new, 2).unwrap();
        set_self(&conn, &find_id(&conn, "Me")).unwrap();
        conn.execute_batch(
            "INSERT INTO todos (id, meeting_id, text, owner, due_date, completed, source, created_at) VALUES
                 ('someday', 'old', 'Someday', 'Priya', NULL, 0, 'ai', 1),
                 ('late', 'old', 'Send the deck', 'Priya', '2020-01-01', 0, 'ai', 2);",
        )
        .unwrap();
        let read = |name: &str| {
            let cards = list_entity_cards(&conn, "", None, 50).unwrap();
            cards.into_iter().find(|c| c.entity.name == name).unwrap()
        };

        let priya = read("Priya");
        assert!(matches!(&priya.line, Some(EntityLine::Todo(todo)) if todo.id.0 == "late"));
        assert_eq!((priya.open_todos, priya.late_todos, priya.is_self), (2, 1, false));
        assert_eq!(priya.last_meeting.unwrap().id.as_str(), "new");
        assert!(read("Me").is_self);

        conn.execute("UPDATE todos SET completed = 1", []).unwrap();
        assert!(
            matches!(read("Priya").line, Some(EntityLine::Relation(r)) if r.other == "Acme"),
            "their organization says more than a newer relation"
        );
    }
}
