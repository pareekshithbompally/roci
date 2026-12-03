import Foundation

public struct TodoInput: Sendable, Hashable, Identifiable {
    public var id: String
    public var meetingId: String?
    public var text: String
    public var owner: String?
    public var dueDate: String?
    public var completed: Bool?
    public var source: String?
    public var createdAt: Date?

    public init(
        id: String,
        meetingId: String? = nil,
        text: String,
        owner: String? = nil,
        dueDate: String? = nil,
        completed: Bool? = nil,
        source: String? = nil,
        createdAt: Date? = nil
    ) {
        self.id = id
        self.meetingId = meetingId
        self.text = text
        self.owner = owner
        self.dueDate = dueDate
        self.completed = completed
        self.source = source
        self.createdAt = createdAt
    }
}
