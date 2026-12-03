import Foundation

public struct ChatSummary: Sendable, Hashable, Identifiable {
    public var id: String
    public var title: String
    public var lastMessageAt: Date
    public var messageCount: Int

    public init(
        id: String,
        title: String,
        lastMessageAt: Date,
        messageCount: Int
    ) {
        self.id = id
        self.title = title
        self.lastMessageAt = lastMessageAt
        self.messageCount = messageCount
    }
}
