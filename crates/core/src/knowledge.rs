//! The knowledge graph: the people, organizations and projects in the user's work, on GraphQLite (docs/plans/people-and-projects.md).

mod entities;
pub mod graph;
mod meetings;
mod view;

use serde::{Deserialize, Serialize};

pub use entities::{EntityDetail, EntityHit, EntityRelation, MeetingRef, find_entities, get_entity};
pub(crate) use entities::{delete_orphans, find_or_create_entity};
pub use meetings::{MeetingKnowledge, RelationRef, forget_meeting_knowledge, record_meeting_knowledge};
pub use view::{GraphEdge, GraphNode, GraphView, get_knowledge_graph};

use crate::{Error, Result, define_id};

define_id!(
    /// An entity on the knowledge graph: a person, organisation, project, event or topic.
    EntityId
);

/// Longest entity name or relation.
const MAX_NAME_CHARS: usize = 100;
/// What an entity can be, as the apps name it and as the graph labels it.
const ENTITY_KINDS: [(&str, &str); 5] = [
    ("person", "Person"),
    ("organization", "Organization"),
    ("project", "Project"),
    ("event", "Event"),
    ("topic", "Topic"),
];

/// The kinds an entity can be, in the order the apps offer them.
pub fn list_entity_kinds() -> Vec<String> {
    ENTITY_KINDS.iter().map(|(kind, _)| kind.to_string()).collect()
}

/// An entity named by the model or the user; found by kind and name (any case), created when new.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct EntityRef {
    pub name: String,
    pub entity_type: String,
}

/// `text` trimmed, not empty, at most `max` characters; `what` names it in the error.
pub(crate) fn check_text(text: &str, max: usize, what: &str) -> Result<String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Error::InvalidInput(format!("A {what} can't be empty")));
    }
    if text.chars().count() > max {
        return Err(Error::InvalidInput(format!("A {what} holds at most {max} characters")));
    }
    Ok(text.to_string())
}

fn find_label(entity_type: &str) -> Result<&'static str> {
    ENTITY_KINDS
        .iter()
        .find(|(kind, _)| *kind == entity_type)
        .map(|(_, label)| *label)
        .ok_or_else(|| {
            Error::InvalidInput(format!(
                "An entity is one of: {}",
                ENTITY_KINDS.map(|(kind, _)| kind).join(", ")
            ))
        })
}
