import Foundation

/// A kept file a Knowledge search found, with the matched words in its name (UTF-8 byte ranges).
public struct KnowledgeHit: Sendable, Hashable, Identifiable {
    public var file: KnowledgeFile
    public var nameRanges: [TextRange]
    public var id: String { file.id }

    public init(file: KnowledgeFile, nameRanges: [TextRange] = []) {
        self.file = file
        self.nameRanges = nameRanges
    }
}

/// One page of a Knowledge search, best first, and where the next resumes (nil at the end).
public struct KnowledgePage: Sendable, Hashable {
    public var hits: [KnowledgeHit]
    public var next: String?

    public init(hits: [KnowledgeHit], next: String?) {
        self.hits = hits
        self.next = next
    }
}
