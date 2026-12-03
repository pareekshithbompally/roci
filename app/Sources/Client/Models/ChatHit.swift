import Foundation

public struct ChatHit: Sendable, Hashable {
    public var chatId: String
    public var chatTitle: String
    public var chunkText: String
    public var chunkType: String
    public var score: Double
    public var lastMessageAt: Date

    public init(
        chatId: String,
        chatTitle: String,
        chunkText: String,
        chunkType: String,
        score: Double,
        lastMessageAt: Date
    ) {
        self.chatId = chatId
        self.chatTitle = chatTitle
        self.chunkText = chunkText
        self.chunkType = chunkType
        self.score = score
        self.lastMessageAt = lastMessageAt
    }
}
