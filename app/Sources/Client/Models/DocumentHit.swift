import Foundation

public struct DocumentHit: Sendable, Hashable {
    public var path: String
    public var name: String
    public var chunkText: String
    public var page: Int?
    public var score: Double

    public init(
        path: String,
        name: String,
        chunkText: String,
        page: Int? = nil,
        score: Double
    ) {
        self.path = path
        self.name = name
        self.chunkText = chunkText
        self.page = page
        self.score = score
    }
}
