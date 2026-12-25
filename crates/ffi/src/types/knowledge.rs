//! Knowledge and memories: the entities meetings mention, how they relate, and what the app remembers.

use roci_core::{knowledge, memories};

use super::{TodoWithReminder, convert_all};

/// An entity as find lists it: what it is, and how many meetings discussed it.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct EntityHit {
    pub id: String,
    pub name: String,
    pub entity_type: String,
    pub meetings: i64,
}

impl From<knowledge::EntityHit> for EntityHit {
    fn from(hit: knowledge::EntityHit) -> Self {
        Self {
            id: hit.id.0,
            name: hit.name,
            entity_type: hit.entity_type,
            meetings: hit.meetings,
        }
    }
}

/// A name in recordings that is in no one's card.
#[derive(Debug, Clone, uniffi::Record)]
pub struct HeardName {
    pub name: String,
    pub entity_type: String,
    /// How many meetings heard it.
    pub meetings: i64,
    pub last_meeting: MeetingRef,
    pub open_todos: i64,
}

impl From<knowledge::HeardName> for HeardName {
    fn from(heard: knowledge::HeardName) -> Self {
        Self {
            name: heard.name,
            entity_type: heard.entity_type,
            meetings: heard.meetings,
            last_meeting: heard.last_meeting.into(),
            open_todos: heard.open_todos,
        }
    }
}

/// An entity as its card shows it.
#[derive(Debug, Clone, uniffi::Record)]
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

impl From<knowledge::EntityCard> for EntityCard {
    fn from(card: knowledge::EntityCard) -> Self {
        Self {
            entity: card.entity.into(),
            is_self: card.is_self,
            role: card.role,
            organization: card.organization,
            last_meeting: card.last_meeting.map(Into::into),
            line: card.line.map(Into::into),
            open_todos: card.open_todos,
            late_todos: card.late_todos,
        }
    }
}

/// The one thing a card says: their open to-do due soonest, else a memory, else a relation.
#[derive(Debug, Clone, uniffi::Enum)]
pub enum EntityLine {
    Todo { todo: TodoWithReminder },
    Fact { text: String },
    Relation { relation: EntityRelation },
}

impl From<knowledge::EntityLine> for EntityLine {
    fn from(line: knowledge::EntityLine) -> Self {
        match line {
            knowledge::EntityLine::Todo(todo) => Self::Todo { todo: (*todo).into() },
            knowledge::EntityLine::Fact(text) => Self::Fact { text },
            knowledge::EntityLine::Relation(relation) => Self::Relation {
                relation: relation.into(),
            },
        }
    }
}

/// What to ask while no one has said which person the user is.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SelfQuestion {
    /// Who it looks like; none when nothing points to one person.
    pub guess: Option<EntityHit>,
}

impl From<knowledge::SelfQuestion> for SelfQuestion {
    fn from(question: knowledge::SelfQuestion) -> Self {
        Self {
            guess: question.guess.map(Into::into),
        }
    }
}

/// What a card says.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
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

impl From<knowledge::EntityProfile> for EntityProfile {
    fn from(profile: knowledge::EntityProfile) -> Self {
        Self {
            name: profile.name,
            other_names: profile.other_names,
            emails: profile.emails,
            organization: profile.organization,
            role: profile.role,
            about: profile.about,
        }
    }
}

impl From<EntityProfile> for knowledge::EntityProfile {
    fn from(profile: EntityProfile) -> Self {
        Self {
            name: profile.name,
            other_names: profile.other_names,
            emails: profile.emails,
            organization: profile.organization,
            role: profile.role,
            about: profile.about,
        }
    }
}

/// A card as the user filled it in.
#[derive(Debug, Clone, uniffi::Record)]
pub struct EntityEdit {
    /// None: a new one (for the user's own card, the person they already are).
    pub id: Option<String>,
    pub entity_type: String,
    pub profile: EntityProfile,
    pub is_self: bool,
    /// Others known by one of these names are the same: combine them, which can't be undone.
    pub combine: bool,
}

impl From<EntityEdit> for knowledge::EntityEdit {
    fn from(edit: EntityEdit) -> Self {
        Self {
            id: edit.id.map(knowledge::EntityId),
            entity_type: edit.entity_type,
            profile: edit.profile.into(),
            is_self: edit.is_self,
            combine: edit.combine,
        }
    }
}

/// What came of saving a card.
#[derive(Debug, Clone, uniffi::Enum)]
pub enum SavedEntity {
    Saved {
        id: String,
    },
    /// Nothing was saved: these others go by one of its names.
    Known {
        others: Vec<EntityHit>,
    },
}

impl From<knowledge::SavedEntity> for SavedEntity {
    fn from(saved: knowledge::SavedEntity) -> Self {
        match saved {
            knowledge::SavedEntity::Saved(id) => Self::Saved { id: id.0 },
            knowledge::SavedEntity::Known(others) => Self::Known {
                others: convert_all(others),
            },
        }
    }
}

/// What is known about one entity: the newest of each, and how many there are in all (its meetings, on `entity`).
#[derive(Debug, Clone, uniffi::Record)]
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

impl From<knowledge::EntityDetail> for EntityDetail {
    fn from(detail: knowledge::EntityDetail) -> Self {
        Self {
            entity: detail.entity.into(),
            profile: detail.profile.into(),
            facts: detail.facts,
            fact_count: detail.fact_count,
            memory_count: detail.memory_count,
            open_todos: convert_all(detail.open_todos),
            open_todo_count: detail.open_todo_count,
            your_todos: convert_all(detail.your_todos),
            your_todo_count: detail.your_todo_count,
            last_meeting: detail.last_meeting.map(Into::into),
            belongs_to: detail.belongs_to.map(Into::into),
            relations: convert_all(detail.relations),
            relation_count: detail.relation_count,
            meetings: convert_all(detail.meetings),
        }
    }
}

/// Someone a coming meeting is with, and what is open between them and the user.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PersonBrief {
    pub person: EntityHit,
    pub their_todos: Vec<TodoWithReminder>,
    /// The user's own, from meetings with them.
    pub your_todos: Vec<TodoWithReminder>,
    pub last_meeting: Option<MeetingRef>,
    /// What the user approved; none while Memory is off.
    pub facts: Vec<String>,
}

impl From<knowledge::PersonBrief> for PersonBrief {
    fn from(brief: knowledge::PersonBrief) -> Self {
        Self {
            person: brief.person.into(),
            their_todos: convert_all(brief.their_todos),
            your_todos: convert_all(brief.your_todos),
            last_meeting: brief.last_meeting.map(Into::into),
            facts: brief.facts,
        }
    }
}

/// Another meeting that discussed the same people, organizations or projects.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SharedMeeting {
    pub meeting: MeetingRef,
    /// What both discussed, the rarest first.
    pub names: Vec<String>,
}

impl From<knowledge::SharedMeeting> for SharedMeeting {
    fn from(shared: knowledge::SharedMeeting) -> Self {
        Self {
            meeting: shared.meeting.into(),
            names: shared.names,
        }
    }
}

/// What a meeting relates to.
#[derive(Debug, Clone, uniffi::Record)]
pub struct MeetingRelations {
    /// Those in People it is linked to.
    pub entities: Vec<EntityHit>,
    /// The other names it heard.
    pub mentioned: Vec<EntityRef>,
    pub shared: Vec<SharedMeeting>,
    /// Close in meaning, sharing no names.
    pub similar: Vec<MeetingRef>,
}

impl From<knowledge::MeetingRelations> for MeetingRelations {
    fn from(relations: knowledge::MeetingRelations) -> Self {
        Self {
            entities: convert_all(relations.entities),
            mentioned: convert_all(relations.mentioned),
            shared: convert_all(relations.shared),
            similar: convert_all(relations.similar),
        }
    }
}

/// A relation seen from the entity: `outgoing` when it is the subject.
#[derive(Debug, Clone, uniffi::Record)]
pub struct EntityRelation {
    pub relation: String,
    pub other_id: String,
    pub other: String,
    pub other_type: String,
    pub outgoing: bool,
    /// The meeting that stated it; none when the user did.
    pub meeting: Option<MeetingRef>,
}

impl From<knowledge::EntityRelation> for EntityRelation {
    fn from(relation: knowledge::EntityRelation) -> Self {
        Self {
            relation: relation.relation,
            other_id: relation.other_id.0,
            other: relation.other,
            other_type: relation.other_type,
            outgoing: relation.outgoing,
            meeting: relation.meeting.map(Into::into),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MeetingRef {
    pub id: String,
    pub title: String,
    pub created_at: i64,
}

impl From<knowledge::MeetingRef> for MeetingRef {
    fn from(meeting: knowledge::MeetingRef) -> Self {
        Self {
            id: meeting.id.0,
            title: meeting.title,
            created_at: meeting.created_at,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct GraphView {
    /// Most central first.
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

impl From<knowledge::GraphView> for GraphView {
    fn from(view: knowledge::GraphView) -> Self {
        Self {
            nodes: convert_all(view.nodes),
            edges: convert_all(view.edges),
        }
    }
}

/// An entity, a meeting or a memory linked to an entity.
#[derive(Debug, Clone, uniffi::Record)]
pub struct GraphNode {
    pub id: String,
    pub label: String,
    /// An entity kind, `meeting` or `fact`.
    pub kind: String,
    /// PageRank: how central it is.
    pub rank: f64,
}

impl From<knowledge::GraphNode> for GraphNode {
    fn from(node: knowledge::GraphNode) -> Self {
        Self {
            id: node.id,
            label: node.label,
            kind: node.kind,
            rank: node.rank,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct GraphEdge {
    pub source: String,
    pub target: String,
    pub relation: String,
}

impl From<knowledge::GraphEdge> for GraphEdge {
    fn from(edge: knowledge::GraphEdge) -> Self {
        Self {
            source: edge.source,
            target: edge.target,
            relation: edge.relation,
        }
    }
}

/// Every memory and the entities they are about, in display order.
#[derive(Debug, Clone, uniffi::Record)]
pub struct MemoryGraph {
    pub entities: Vec<MemoryEntityRow>,
    pub memories: Vec<MemoryRow>,
    /// What a memory can be about besides the user, in the order the app offers them.
    pub entity_kinds: Vec<String>,
}

impl From<memories::MemoryGraph> for MemoryGraph {
    fn from(graph: memories::MemoryGraph) -> Self {
        Self {
            entities: convert_all(graph.entities),
            memories: convert_all(graph.memories),
            entity_kinds: roci_core::knowledge::ENTITY_KINDS.map(String::from).to_vec(),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MemoryEntityRow {
    pub id: String,
    pub name: String,
    pub entity_type: String,
    pub created_at: i64,
    pub updated_at: i64,
}

impl From<memories::MemoryEntityRow> for MemoryEntityRow {
    fn from(row: memories::MemoryEntityRow) -> Self {
        Self {
            id: row.id.0,
            name: row.name,
            entity_type: row.entity_type,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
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

impl From<memories::MemoryRow> for MemoryRow {
    fn from(row: memories::MemoryRow) -> Self {
        Self {
            id: row.id.0,
            text: row.text,
            source: row.source,
            entity_id: row.entity_id.map(|id| id.0),
            pinned: row.pinned,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

/// A memory to save: a new one (no `id`) or an edit of one.
#[derive(Debug, Clone, uniffi::Record)]
pub struct MemoryInput {
    pub id: Option<String>,
    pub text: String,
    pub source: String,
    /// What it is about; none = the user.
    pub about: Option<EntityRef>,
    pub pinned: bool,
}

impl From<MemoryInput> for memories::MemoryInput {
    fn from(input: MemoryInput) -> Self {
        Self {
            id: input.id.map(Into::into),
            text: input.text,
            source: input.source,
            about: input.about.map(Into::into),
            pinned: input.pinned,
        }
    }
}

/// An entity by kind and name (any case).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EntityRef {
    pub name: String,
    pub entity_type: String,
}

impl From<knowledge::EntityRef> for EntityRef {
    fn from(entity: knowledge::EntityRef) -> Self {
        Self {
            name: entity.name,
            entity_type: entity.entity_type,
        }
    }
}

impl From<EntityRef> for knowledge::EntityRef {
    fn from(entity: EntityRef) -> Self {
        Self {
            name: entity.name,
            entity_type: entity.entity_type,
        }
    }
}
