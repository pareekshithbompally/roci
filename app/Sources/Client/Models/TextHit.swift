import Foundation

/// One source that matched a search, with its matched words as UTF-8 byte ranges.
public struct TextHit: Sendable, Hashable, Identifiable {
    public var kind: SearchKind
    public var id: String
    /// Empty for a dictation.
    public var title: String
    /// The best matching passage; empty when only the title matched.
    public var excerpt: String
    public var at: Date
    /// The matched words in `excerpt`.
    public var ranges: [TextRange]
    /// The matched words in `title`.
    public var titleRanges: [TextRange]

    public init(
        kind: SearchKind,
        id: String,
        title: String,
        excerpt: String,
        at: Date,
        ranges: [TextRange] = [],
        titleRanges: [TextRange] = []
    ) {
        self.kind = kind
        self.id = id
        self.title = title
        self.excerpt = excerpt
        self.at = at
        self.ranges = ranges
        self.titleRanges = titleRanges
    }
}
