import Foundation

/// A stretch of a chat's messages, oldest first, and where older ones resume (`getChatMessages`).
public struct ChatMessagePage: Sendable, Hashable {
    public var messages: [ChatMessage]
    /// The first message's `seq`, the next older page's `beforeSeq`; nil when the page is empty.
    public var oldestSeq: Int64?
    public var hasOlder: Bool

    public init(messages: [ChatMessage], oldestSeq: Int64? = nil, hasOlder: Bool = false) {
        self.messages = messages
        self.oldestSeq = oldestSeq
        self.hasOlder = hasOlder
    }

    /// Where the next older page starts; nil when none is older.
    public var olderCursor: Int64? { hasOlder ? oldestSeq : nil }
}
