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
    /// The user's own, from meetings with this person.
    public var yourTodos: [TodoItem]
    public var yourTodoCount: Int
    /// The newest it came up in; for a person, one they were invited to counts.
    public var lastMeeting: MeetingRef?
    /// The organization a person is of.
    public var belongsTo: EntityRelation?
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
        yourTodos: [TodoItem],
        yourTodoCount: Int,
        lastMeeting: MeetingRef?,
        belongsTo: EntityRelation?,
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
        self.yourTodos = yourTodos
        self.yourTodoCount = yourTodoCount
        self.lastMeeting = lastMeeting
        self.belongsTo = belongsTo
        self.relations = relations
        self.relationCount = relationCount
        self.meetings = meetings
    }
}
