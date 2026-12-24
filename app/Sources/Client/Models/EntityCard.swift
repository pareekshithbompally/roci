import Foundation

/// A person, organization or project as its card shows it.
public struct EntityCard: Sendable, Hashable, Identifiable {
    /// The one thing a card says: the first of these there is.
    public enum Line: Sendable, Hashable {
        /// Their open to-do due soonest.
        case todo(TodoItem)
        case fact(String)
        case relation(EntityRelation)
    }

    public var entity: Entity
    /// One of the main ones, as Rust decides it.
    public var prominent: Bool
    /// The user said this is them.
    public var isSelf: Bool
    /// A person's, as their card has it.
    public var role: String?
    /// The organization a person is of.
    public var organization: String?
    public var lastMeeting: MeetingRef?
    /// Nil when nothing more is known.
    public var line: Line?
    public var openTodos: Int
    /// Those of them past their day.
    public var lateTodos: Int
    public var id: String { entity.id }

    public init(
        entity: Entity, prominent: Bool, isSelf: Bool = false, role: String? = nil, organization: String? = nil,
        lastMeeting: MeetingRef? = nil, line: Line? = nil, openTodos: Int = 0, lateTodos: Int = 0
    ) {
        self.entity = entity
        self.prominent = prominent
        self.isSelf = isSelf
        self.role = role
        self.organization = organization
        self.lastMeeting = lastMeeting
        self.line = line
        self.openTodos = openTodos
        self.lateTodos = lateTodos
    }
}
