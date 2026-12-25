//! Whom a text is about: those in People it names, each as one line for a model.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::cards::{list_main_relations, list_roles};
use super::graph::query_ids;
use super::names::find_self;
use super::pages::{KnownNames, is_membership, list_known_names};
use super::{EntityId, PERSON};
use crate::Result;
use crate::meetings::MeetingId;

/// Most of People a summary is told about.
const MAX_EXPECTED: usize = 20;

/// Who someone is, in a line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct EntityBrief {
    pub id: EntityId,
    pub name: String,
    pub entity_type: String,
    pub role: Option<String>,
    pub organization: Option<String>,
}

/// `text` as its words, each with one space before and after.
fn space_words(text: &str) -> String {
    let words = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty());
    words.fold(" ".to_owned(), |spaced, word| spaced + word + " ")
}

/// Whose each name is: every name someone goes by, and a person's first name; one that two share is no one's.
/// A person's name of one word is as they write it (`true`), the others in lower case.
fn list_own_names(known: &[KnownNames]) -> HashMap<(String, bool), Option<&KnownNames>> {
    let mut names: HashMap<(String, bool), Option<&KnownNames>> = HashMap::new();
    let mut firsts: HashMap<String, HashSet<&str>> = HashMap::new();
    for entity in known {
        for name in std::iter::once(&entity.name).chain(&entity.other_names) {
            let spaced = space_words(&name.to_lowercase());
            let is_word = spaced.split_whitespace().count() == 1;
            let first = spaced.split_whitespace().next();
            let first = first.filter(|_| is_word || entity.kind == PERSON);
            if let Some(first) = first {
                firsts
                    .entry(format!(" {first} "))
                    .or_default()
                    .insert(entity.id.as_str());
            }
            let key = if is_word && entity.kind == PERSON {
                (space_words(name), true)
            } else {
                (spaced, false)
            };
            let owner = names.entry(key).or_insert(Some(entity));
            if owner.is_some_and(|owner| owner.id != entity.id) {
                *owner = None;
            }
        }
        if let Some((first, _)) = entity.name.split_once(' ').filter(|_| entity.kind == PERSON) {
            names.insert((space_words(first), true), Some(entity));
        }
    }
    // A name of one word may be another's too, or a person's first name.
    for ((name, _), owner) in &mut names {
        if firsts.get(&name.to_lowercase()).is_some_and(|people| people.len() > 1) {
            *owner = None;
        }
    }
    names.retain(|(name, _), _| !name.trim().is_empty());
    names
}

/// Those in People `text` names, in its order, the user left out: by a name only they go by.
fn find_named(conn: &Connection, text: &str) -> Result<Vec<EntityId>> {
    let known = list_known_names(conn)?;
    let user = find_self(conn)?;
    let written = space_words(text);
    let lower = written.to_lowercase();
    let mut found: HashMap<&EntityId, usize> = HashMap::new();
    for ((name, is_written), owner) in list_own_names(&known) {
        // "will" is a word, "Will" may be a person.
        let at = if is_written {
            written.find(&name)
        } else {
            lower.find(&name)
        };
        let (Some(at), Some(owner)) = (at, owner.filter(|owner| Some(&owner.id) != user.as_ref())) else {
            continue;
        };
        let first = found.entry(&owner.id).or_insert(at);
        *first = at.min(*first);
    }
    let mut found: Vec<(usize, &EntityId)> = found.into_iter().map(|(id, at)| (at, id)).collect();
    found.sort();
    Ok(found.into_iter().map(|(_, id)| id.clone()).collect())
}

/// These entities in a line each, in this order.
fn read_briefs(conn: &Connection, ids: &[EntityId]) -> Result<Vec<EntityBrief>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut known: HashMap<EntityId, KnownNames> = list_known_names(conn)?
        .into_iter()
        .map(|entity| (entity.id.clone(), entity))
        .collect();
    let mut roles = list_roles(conn)?;
    let mut relations = list_main_relations(conn, &ids.iter().collect())?;
    let briefs = ids.iter().filter_map(|id| {
        let entity = known.remove(id)?;
        let membership = relations.remove(id).filter(|r| is_membership(&entity.kind, r));
        Some(EntityBrief {
            id: entity.id,
            name: entity.name,
            role: roles.remove(id),
            organization: membership.map(|r| r.other),
            entity_type: entity.kind,
        })
    });
    Ok(briefs.collect())
}

/// Those in People a question names, but for `named` ones, which go with it already; at most `limit`.
pub fn list_named_entities(
    conn: &Connection,
    text: &str,
    named: &[EntityId],
    limit: usize,
) -> Result<Vec<EntityBrief>> {
    let found = find_named(conn, text)?.into_iter().filter(|id| !named.contains(id));
    read_briefs(conn, &found.take(limit).collect::<Vec<_>>())
}

/// Those in People a meeting likely means: who it invited, then whom its transcript names.
pub fn list_expected_entities(conn: &Connection, meeting_id: &MeetingId, transcript: &str) -> Result<Vec<EntityBrief>> {
    let user = find_self(conn)?;
    let invited = query_ids(
        conn,
        "MATCH (:Meeting {id: $id})-[:INVITED]->(p) RETURN DISTINCT p.id AS id",
        json!({ "id": meeting_id }),
    )?;
    let mut seen = HashSet::new();
    let expected = invited.into_iter().map(EntityId).chain(find_named(conn, transcript)?);
    let expected = expected.filter(|id| Some(id) != user.as_ref() && seen.insert(id.clone()));
    read_briefs(conn, &expected.take(MAX_EXPECTED).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knowledge::testing::admit;
    use crate::meetings::open_test_db;

    // A first name two people share brings the wrong one into a question, or an ordinary word brings someone.
    #[test]
    fn a_question_names_only_who_it_can_mean() {
        let conn = open_test_db();
        admit(&conn, PERSON, &["Ada Stone", "Will Hart", "Sam Lee", "Sam Roy", "Mark"]);
        admit(&conn, "organization", &["Acme"]);
        let named = |text: &str| -> Vec<String> {
            let found = list_named_entities(&conn, text, &[], 3).unwrap();
            found.into_iter().map(|brief| brief.name).collect()
        };
        assert_eq!(named("What did acme promise ada stone?"), ["Acme", "Ada Stone"]);
        assert_eq!(named("What's Ada's next step?"), ["Ada Stone"]);
        assert!(named("Did Sam reply?").is_empty(), "two people are Sam");
        assert_eq!(named("Did sam lee reply?"), ["Sam Lee"]);
        assert!(named("when will adaptation start").is_empty());
        assert!(named("please mark this done").is_empty());
        assert_eq!(named("What does Mark owe me?"), ["Mark"]);
    }
}
