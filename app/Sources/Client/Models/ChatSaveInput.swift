import Foundation

public struct ChatSaveInput: Sendable, Hashable, Identifiable {
    public var id: String
    public var title: String
    public var meetingId: String?
    public var lastMessageAt: Date
    public var messages: [ChatMessageInput]
    public var createdAt: Date?
    public var assetPaths: [String]

    public init(
        id: String,
        title: String,
        meetingId: String? = nil,
        lastMessageAt: Date,
        messages: [ChatMessageInput],
        createdAt: Date? = nil,
        assetPaths: [String]
    ) {
        self.id = id
        self.title = title
        self.meetingId = meetingId
        self.lastMessageAt = lastMessageAt
        self.messages = messages
        self.createdAt = createdAt
        self.assetPaths = assetPaths
    }
}
