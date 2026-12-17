//! Knowledge and memories: the entities meetings mention, how they relate, and what the app remembers.

use roci_core::{knowledge, memories};

use super::convert_all;

/// An entity as find lists it: what it is, and how many meetings discussed it.
#[derive(Debug, Clone, uniffi::Record)]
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

/// Everything the graph holds about one entity.
#[derive(Debug, Clone, uniffi::Record)]
pub struct EntityDetail {
    pub entity: EntityHit,
    pub facts: Vec<String>,
    pub relations: Vec<EntityRelation>,
    /// Newest first.
    pub meetings: Vec<MeetingRef>,
}

impl From<knowledge::EntityDetail> for EntityDetail {
    fn from(detail: knowledge::EntityDetail) -> Self {
        Self {
            entity: detail.entity.into(),
            facts: detail.facts,
            relations: convert_all(detail.relations),
            meetings: convert_all(detail.meetings),
        }
    }
}

/// A relation seen from the entity: `outgoing` when it is the subject.
#[derive(Debug, Clone, uniffi::Record)]
pub struct EntityRelation {
    pub relation: String,
    pub other: String,
    pub other_type: String,
    pub outgoing: bool,
    /// The meeting that stated it.
    pub meeting_id: String,
}

impl From<knowledge::EntityRelation> for EntityRelation {
    fn from(relation: knowledge::EntityRelation) -> Self {
        Self {
            relation: relation.relation,
            other: relation.other,
            other_type: relation.other_type,
            outgoing: relation.outgoing,
            meeting_id: relation.meeting_id.0,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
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
    /// Its Louvain community.
    pub group: i64,
}

impl From<knowledge::GraphNode> for GraphNode {
    fn from(node: knowledge::GraphNode) -> Self {
        Self {
            id: node.id,
            label: node.label,
            kind: node.kind,
            rank: node.rank,
            group: node.group,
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

/// An entity by kind and name (any case); created when new.
#[derive(Debug, Clone, uniffi::Record)]
pub struct EntityRef {
    pub name: String,
    pub entity_type: String,
}

impl From<EntityRef> for knowledge::EntityRef {
    fn from(entity: EntityRef) -> Self {
        Self {
            name: entity.name,
            entity_type: entity.entity_type,
        }
    }
}
