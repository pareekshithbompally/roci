import Foundation

/// Someone a coming meeting is with, and what is open between them and the user.
public struct PersonBrief: Sendable, Hashable, Identifiable {
    public var person: Entity
    public var theirTodos: [TodoItem]
    /// The user's own, from meetings with them.
    public var yourTodos: [TodoItem]
    public var lastMeeting: MeetingRef?
    /// None while Memory is off.
    public var facts: [String]
    public var id: String { person.id }

    public init(
        person: Entity,
        theirTodos: [TodoItem],
        yourTodos: [TodoItem],
        lastMeeting: MeetingRef?,
        facts: [String]
    ) {
        self.person = person
        self.theirTodos = theirTodos
        self.yourTodos = yourTodos
        self.lastMeeting = lastMeeting
        self.facts = facts
    }
}
