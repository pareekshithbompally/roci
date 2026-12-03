import Foundation

public struct RelatedSource: Sendable, Hashable, Identifiable {
    public var kind: String
    public var id: String
    public var title: String
    public var score: Double
    public var at: Date

    public init(
        kind: String,
        id: String,
        title: String,
        score: Double,
        at: Date
    ) {
        self.kind = kind
        self.id = id
        self.title = title
        self.score = score
        self.at = at
    }
}
