import Foundation

public struct EntityDetail: Sendable, Hashable {
    public var entity: Entity
    public var otherNames: [String]
    /// None while Memory is off.
    public var facts: [String]
    /// How many of each there are in all; the lists hold the newest.
    public var factCount: Int
    public var openTodos: [TodoItem]
    public var openTodoCount: Int
    public var relations: [EntityRelation]
    public var relationCount: Int
    public var meetings: [MeetingRef]

    public init(
        entity: Entity,
        otherNames: [String],
        facts: [String],
        factCount: Int,
        openTodos: [TodoItem],
        openTodoCount: Int,
        relations: [EntityRelation],
        relationCount: Int,
        meetings: [MeetingRef]
    ) {
        self.entity = entity
        self.otherNames = otherNames
        self.facts = facts
        self.factCount = factCount
        self.openTodos = openTodos
        self.openTodoCount = openTodoCount
        self.relations = relations
        self.relationCount = relationCount
        self.meetings = meetings
    }
}
