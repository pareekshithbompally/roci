import Foundation

/// A name in recordings that is in no one's card.
public struct HeardName: Sendable, Hashable {
    public var name: String
    public var entityType: String
    /// How many meetings heard it.
    public var meetings: Int
    public var lastMeeting: MeetingRef
    public var openTodos: Int

    public init(name: String, entityType: String, meetings: Int, lastMeeting: MeetingRef, openTodos: Int = 0) {
        self.name = name
        self.entityType = entityType
        self.meetings = meetings
        self.lastMeeting = lastMeeting
        self.openTodos = openTodos
    }
}
