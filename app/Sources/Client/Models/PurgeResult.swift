import Foundation

public struct PurgeResult: Sendable, Hashable {
    public var meetings: Int
    public var chats: Int
    public var dictations: Int
    public var assets: Int
    public var chatIds: [String]
    public var nextDueAt: Date?

    public init(
        meetings: Int,
        chats: Int,
        dictations: Int,
        assets: Int,
        chatIds: [String],
        nextDueAt: Date? = nil
    ) {
        self.meetings = meetings
        self.chats = chats
        self.dictations = dictations
        self.assets = assets
        self.chatIds = chatIds
        self.nextDueAt = nextDueAt
    }
}
