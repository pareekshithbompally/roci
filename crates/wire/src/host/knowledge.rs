//! From the backend's knowledge types to the wire's, and back.

use roci_core::knowledge;
use roci_core::memories;

use super::*;
use crate::*;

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

impl From<knowledge::SelfQuestion> for SelfQuestion {
    fn from(question: knowledge::SelfQuestion) -> Self {
        Self {
            guess: question.guess.map(Into::into),
        }
    }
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

impl From<knowledge::SharedMeeting> for SharedMeeting {
    fn from(shared: knowledge::SharedMeeting) -> Self {
        Self {
            meeting: shared.meeting.into(),
            names: shared.names,
        }
    }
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

impl From<knowledge::MeetingRef> for MeetingRef {
    fn from(meeting: knowledge::MeetingRef) -> Self {
        Self {
            id: meeting.id.0,
            title: meeting.title,
            created_at: meeting.created_at,
        }
    }
}

impl From<knowledge::GraphView> for GraphView {
    fn from(view: knowledge::GraphView) -> Self {
        Self {
            nodes: convert_all(view.nodes),
            edges: convert_all(view.edges),
        }
    }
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

impl From<knowledge::GraphEdge> for GraphEdge {
    fn from(edge: knowledge::GraphEdge) -> Self {
        Self {
            source: edge.source,
            target: edge.target,
            relation: edge.relation,
        }
    }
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
