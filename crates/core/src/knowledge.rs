//! The knowledge graph: the people, organizations and projects in the user's work, on GraphQLite.

mod cards;
mod entities;
pub(crate) mod graph;
mod meetings;
mod names;
mod overview;
mod pages;
mod profiles;
mod user;
mod view;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

pub use cards::{EntityCard, EntityLine, list_entity_cards};
pub use entities::{EntityHit, MeetingRef};
pub(crate) use entities::{delete_orphans, move_links};
pub use meetings::{MeetingKnowledge, RelationRef};
pub(crate) use meetings::{forget_meeting_knowledge, invite_people, record_meeting_knowledge};
pub use names::set_self;
pub(crate) use names::{is_self, normalize_name, resolve_entity};
pub use overview::{Overview, WaitingOn, read_overview};
pub use pages::{
    EntityDetail, EntityRelation, FoundEntity, MeetingRelations, PersonBrief, SharedMeeting, find_entities, get_entity,
    get_meeting_relations, get_self, get_todo_owner, list_meeting_entities, prepare_meeting,
};
pub(crate) use pages::{find_hit, list_known_names};
pub(crate) use profiles::adopt_settings_profile;
pub use profiles::{
    EntityEdit, EntityProfile, MAX_ABOUT_CHARS, SavedEntity, find_known, get_self_profile, merge_entities, save_entity,
};
pub use user::{SelfQuestion, get_self_question};
pub use view::{GraphEdge, GraphNode, GraphView, get_knowledge_graph};

use crate::events::Event;
use crate::store::Store;
use crate::{Error, Result, define_id};

define_id!(
    /// An entity on the knowledge graph: a person, organization or project.
    EntityId
);

/// Runs `write` on the blocking pool, then announces that entities or the memories about them changed.
pub async fn write_entities<T, F>(store: &Store, write: F) -> Result<T>
where
    T: Send + 'static,
    F: FnOnce(&mut Connection) -> Result<T> + Send + 'static,
{
    let written = store.write_blocking(write).await?;
    store.events().send_event(Event::EntitiesChanged);
    Ok(written)
}

/// Longest entity name or relation.
pub const MAX_NAME_CHARS: usize = 100;
/// Most entities kept from one meeting.
pub const MAX_MEETING_ENTITIES: usize = 12;
/// Most people an event invites for its invitations to say who works together.
const MAX_INVITED: usize = 15;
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

#[cfg(test)]
mod testing {
    use super::*;

    /// The id of the entity with exactly this name.
    pub(super) fn find_id(conn: &Connection, name: &str) -> EntityId {
        let found = find_entities(conn, name, None, 50).unwrap();
        found.into_iter().find(|f| f.entity.name == name).unwrap().entity.id
    }
}
