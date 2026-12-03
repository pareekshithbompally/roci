import Foundation

public struct EntityDetail: Sendable, Hashable {
    public var entity: Entity
    public var facts: [String]
    public var relations: [EntityRelation]
    public var meetings: [MeetingRef]

    public init(
        entity: Entity,
        facts: [String],
        relations: [EntityRelation],
        meetings: [MeetingRef]
    ) {
        self.entity = entity
        self.facts = facts
        self.relations = relations
        self.meetings = meetings
    }
}
