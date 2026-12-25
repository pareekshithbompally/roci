import Foundation

public struct EntityDetail: Sendable, Hashable {
    public var entity: Entity
    public var profile: EntityProfile
    /// None while Memory is off.
    public var facts: [String]
    /// How many of each there are in all; the lists hold the newest.
    public var factCount: Int
    /// Every memory about it, Memory on or off: what removing it takes along.
    public var memoryCount: Int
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
        profile: EntityProfile,
        facts: [String],
        factCount: Int,
        memoryCount: Int,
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
        self.profile = profile
        self.facts = facts
        self.factCount = factCount
        self.memoryCount = memoryCount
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
