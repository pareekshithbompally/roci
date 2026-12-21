import Foundation

/// A live web page a chat made, without its page: what a card and a list show.
public struct Artifact: Sendable, Hashable, Identifiable {
    public var id: String
    /// Its app path (`assets/….html`), what a reply carries.
    public var path: String
    public var chatId: String?
    public var title: String
    public var tags: [String]
    /// The page's version, from 1.
    public var version: Int
    public var createdAt: Date

    public init(
        id: String, path: String, chatId: String? = nil, title: String, tags: [String] = [], version: Int = 1,
        createdAt: Date = Date()
    ) {
        self.id = id
        self.path = path
        self.chatId = chatId
        self.title = title
        self.tags = tags
        self.version = version
        self.createdAt = createdAt
    }
}
