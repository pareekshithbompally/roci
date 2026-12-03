import Foundation

public struct NoteInput: Sendable, Hashable, Identifiable {
    public var id: String
    public var meetingId: String
    public var text: String
    public var createdAt: Date?

    public init(
        id: String,
        meetingId: String,
        text: String,
        createdAt: Date? = nil
    ) {
        self.id = id
        self.meetingId = meetingId
        self.text = text
        self.createdAt = createdAt
    }
}
