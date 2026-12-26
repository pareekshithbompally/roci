//! Knowledge and memories: the entities meetings mention, how they relate, and what the app remembers.

use serde::{Deserialize, Serialize};

use crate::TodoWithReminder;

/// An entity as find lists it: what it is, and how many meetings discussed it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct EntityHit {
    pub id: String,
    pub name: String,
    pub entity_type: String,
    pub meetings: i64,
}

/// A name in recordings that is in no one's card.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct HeardName {
    pub name: String,
    pub entity_type: String,
    /// How many meetings heard it.
    pub meetings: i64,
    pub last_meeting: MeetingRef,
    pub open_todos: i64,
}

/// An entity as its card shows it.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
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

/// The one thing a card says: their open to-do due soonest, else a memory, else a relation.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Enum)]
pub enum EntityLine {
    Todo { todo: TodoWithReminder },
    Fact { text: String },
    Relation { relation: EntityRelation },
}

/// What to ask while no one has said which person the user is.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct SelfQuestion {
    /// Who it looks like; none when nothing points to one person.
    pub guess: Option<EntityHit>,
}

/// What a card says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct EntityProfile {
    pub name: String,
    pub other_names: Vec<String>,
    /// A person's.
    pub emails: Vec<String>,
    /// Where a person works, or whom a project is for.
    pub organization: Option<String>,
    /// A person's.
    pub role: Option<String>,
    pub about: Option<String>,
}

/// A card as the user filled it in.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct EntityEdit {
    /// None: a new one (for the user's own card, the person they already are).
    pub id: Option<String>,
    pub entity_type: String,
    pub profile: EntityProfile,
    pub is_self: bool,
    /// Others known by one of these names are the same: combine them, which can't be undone.
    pub combine: bool,
}

/// What came of saving a card.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Enum)]
pub enum SavedEntity {
    Saved {
        id: String,
    },
    /// Nothing was saved: these others go by one of its names.
    Known {
        others: Vec<EntityHit>,
    },
}

/// What is known about one entity: the newest of each, and how many there are in all (its meetings, on `entity`).
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct EntityDetail {
    pub entity: EntityHit,
    pub profile: EntityProfile,
    /// What the user approved; none while Memory is off.
    pub facts: Vec<String>,
    pub fact_count: i64,
    /// Every memory about it, whether Memory is on or off: what removing it takes along.
    pub memory_count: i64,
    pub open_todos: Vec<TodoWithReminder>,
    pub open_todo_count: i64,
    /// The user's own, from meetings with this person.
    pub your_todos: Vec<TodoWithReminder>,
    pub your_todo_count: i64,
    pub last_meeting: Option<MeetingRef>,
    /// The organization a person is of.
    pub belongs_to: Option<EntityRelation>,
    pub relations: Vec<EntityRelation>,
    pub relation_count: i64,
    /// Newest first.
    pub meetings: Vec<MeetingRef>,
}

/// Someone a coming meeting is with, and what is open between them and the user.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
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
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct SharedMeeting {
    pub meeting: MeetingRef,
    /// What both discussed, the rarest first.
    pub names: Vec<String>,
}

/// What a meeting relates to.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct MeetingRelations {
    /// Those in People it is linked to.
    pub entities: Vec<EntityHit>,
    /// The other names it heard.
    pub mentioned: Vec<EntityRef>,
    pub shared: Vec<SharedMeeting>,
    /// Close in meaning, sharing no names.
    pub similar: Vec<MeetingRef>,
}

/// A relation seen from the entity: `outgoing` when it is the subject.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct EntityRelation {
    pub relation: String,
    pub other_id: String,
    pub other: String,
    pub other_type: String,
    pub outgoing: bool,
    /// The meeting that stated it; none when the user did.
    pub meeting: Option<MeetingRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct MeetingRef {
    pub id: String,
    pub title: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct GraphView {
    /// Most central first.
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

/// An entity, a meeting or a memory linked to an entity.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct GraphNode {
    pub id: String,
    pub label: String,
    /// An entity kind, `meeting` or `fact`.
    pub kind: String,
    /// PageRank: how central it is.
    pub rank: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct GraphEdge {
    pub source: String,
    pub target: String,
    pub relation: String,
}

/// Every memory and the entities they are about, in display order.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct MemoryGraph {
    pub entities: Vec<MemoryEntityRow>,
    pub memories: Vec<MemoryRow>,
    /// What a memory can be about besides the user, in the order the app offers them.
    pub entity_kinds: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct MemoryEntityRow {
    pub id: String,
    pub name: String,
    pub entity_type: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct MemoryRow {
    pub id: String,
    pub text: String,
    pub source: String,
    /// The entity it is about; none = about the user.
    pub entity_id: Option<String>,
    pub pinned: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

/// A memory to save: a new one (no `id`) or an edit of one.
#[derive(Debug, Clone, Serialize, Deserialize, uniffi::Record)]
pub struct MemoryInput {
    pub id: Option<String>,
    pub text: String,
    pub source: String,
    /// What it is about; none = the user.
    pub about: Option<EntityRef>,
    pub pinned: bool,
}

/// An entity by kind and name (any case).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct EntityRef {
    pub name: String,
    pub entity_type: String,
}
