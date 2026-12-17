//! The knowledge graph: the people, organizations and projects in the user's work, on GraphQLite (docs/plans/people-and-projects.md).

mod entities;
pub mod graph;
mod meetings;
mod names;
mod pages;
mod view;

use serde::{Deserialize, Serialize};

pub use entities::{EntityHit, MeetingRef, merge_entities};
pub(crate) use entities::{delete_orphans, move_links};
pub(crate) use meetings::invite_people;
pub use meetings::{MeetingKnowledge, RelationRef, forget_meeting_knowledge, record_meeting_knowledge};
pub(crate) use names::resolve_entity;
pub use names::set_self;
pub use pages::{
    EntityDetail, EntityRelation, FoundEntity, MeetingRelations, PersonBrief, SharedMeeting, find_entities, get_entity,
    get_meeting_relations, list_meeting_entities, prepare_meeting,
};
pub use view::{GraphEdge, GraphNode, GraphView, get_knowledge_graph};

use crate::{Error, Result, define_id};

define_id!(
    /// An entity on the knowledge graph: a person, organization or project.
    EntityId
);

/// Longest entity name or relation.
const MAX_NAME_CHARS: usize = 100;
pub(crate) const PERSON: &str = "person";
pub(crate) const ORGANIZATION: &str = "organization";
pub(crate) const PROJECT: &str = "project";
/// The kinds an entity can be, in the order the apps offer them.
pub const ENTITY_KINDS: [&str; 3] = [PERSON, ORGANIZATION, PROJECT];

/// An entity named by the model or the user; `resolve_entity` finds or creates it.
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

/// The graph's label for a kind.
fn find_label(kind: &str) -> Result<&'static str> {
    match kind {
        PERSON => Ok("Person"),
        ORGANIZATION => Ok("Organization"),
        PROJECT => Ok("Project"),
        _ => Err(Error::InvalidInput(format!(
            "An entity is one of: {}",
            ENTITY_KINDS.join(", ")
        ))),
    }
}
