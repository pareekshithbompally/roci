import Foundation

public struct SessionHit: Sendable, Hashable {
    public var sourceType: String
    public var sourceId: String
    public var title: String
    public var excerpt: String
    public var timestamp: Date
    public var matchType: String

    public init(
        sourceType: String,
        sourceId: String,
        title: String,
        excerpt: String,
        timestamp: Date,
        matchType: String
    ) {
        self.sourceType = sourceType
        self.sourceId = sourceId
        self.title = title
        self.excerpt = excerpt
        self.timestamp = timestamp
        self.matchType = matchType
    }
}
