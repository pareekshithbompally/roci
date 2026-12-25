import Foundation

/// A place in a document to open at: its page, and the words to find and highlight there.
public struct DocumentPlace: Sendable, Hashable {
    /// From 1; nil in a document without pages.
    public var page: Int?
    /// Nil when only the page is known.
    public var quote: String?
    /// Which opening this is, so the same place opened again is gone to again.
    public var visit = 0

    public init(page: Int?, quote: String?) {
        self.page = page
        self.quote = quote
    }

    /// Where the quote first stands in `text`, whatever the spaces and line ends between its words; nil when it isn't there.
    func quoteRange(in text: String) -> NSRange? {
        let words = (quote ?? "").utf16.filter { !Self.isSpace($0) }
        guard let first = words.first else { return nil }
        let units = Array(text.utf16)
        for start in units.indices where units[start] == first {
            if let end = Self.end(of: words, in: units, from: start) {
                return NSRange(location: start, length: end - start)
            }
        }
        return nil
    }

    /// Where `words` end when `units` hold them from `start`, spaces aside.
    private static func end(of words: [UInt16], in units: [UInt16], from start: Int) -> Int? {
        var at = start
        for word in words {
            while at < units.count, isSpace(units[at]) { at += 1 }
            guard at < units.count, units[at] == word else { return nil }
            at += 1
        }
        return at
    }

    private static func isSpace(_ unit: UInt16) -> Bool {
        Unicode.Scalar(unit)?.properties.isWhitespace ?? false
    }
}
