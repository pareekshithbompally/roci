import Foundation

public struct ItemCounts: Sendable, Hashable {
    public var meetings: Int
    public var chats: Int

    public init(
        meetings: Int,
        chats: Int
    ) {
        self.meetings = meetings
        self.chats = chats
    }
}
