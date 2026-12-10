/// Where matched words sit in a text: UTF-8 byte offsets, `start` inclusive, `end` exclusive.
public struct TextRange: Sendable, Hashable {
    public var start: Int
    public var end: Int

    public init(start: Int, end: Int) {
        self.start = start
        self.end = end
    }

    /// As `HighlightedText` takes it: UTF-8 byte offsets.
    public var bytes: Range<Int> { start..<end }
}
