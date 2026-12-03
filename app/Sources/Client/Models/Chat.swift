import Foundation

public struct Chat: Sendable, Hashable, Identifiable {
    public var id: String
    public var title: String
    public var meetingId: String?
    public var lastMessageAt: Date
    public var messages: [ChatMessage]

    public init(
        id: String,
        title: String,
        meetingId: String? = nil,
        lastMessageAt: Date,
        messages: [ChatMessage]
    ) {
        self.id = id
        self.title = title
        self.meetingId = meetingId
        self.lastMessageAt = lastMessageAt
        self.messages = messages
    }
}
