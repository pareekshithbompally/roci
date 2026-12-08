import Foundation

/// The mock's search and paging, with the backend's semantics: every query word must match (any case) in the title or as
/// the start of a word in the text; hits newest first (equal times by kind, then id), paged by an opaque cursor; matched
/// words as UTF-8 byte ranges.
enum MockSearch {
    /// One source as the mock searches it.
    struct Source {
        var kind: SearchKind
        var id: String
        var title: String
        var text: String
        var at: Date
    }

    /// Between a cursor's parts.
    private static let separator: Character = ":"

    /// The page of `sources` matching `query` after `cursor`.
    static func search(_ sources: [Source], query: String, kinds: [SearchKind], cursor: String?, limit: Int)
        -> SearchPage
    {
        let terms = extractTerms(query)
        guard !terms.isEmpty else { return SearchPage(hits: [], next: nil) }
        let wanted = Set(kinds.isEmpty ? SearchKind.allCases : kinds)
        let hits = sources.compactMap { source -> TextHit? in
            guard wanted.contains(source.kind) else { return nil }
            let titled = terms.allSatisfy { source.title.lowercased().contains($0) }
            let worded = terms.allSatisfy { term in words(of: source.text).contains { $0.word.hasPrefix(term) } }
            guard titled || worded else { return nil }
            return TextHit(
                kind: source.kind, id: source.id, title: source.title, excerpt: worded ? source.text : "",
                at: source.at, ranges: worded ? wordRanges(source.text, terms) : [],
                titleRanges: substringRanges(source.title, terms))
        }
        .sorted { key($0) > key($1) }
        let (taken, next) = page(hits, cursor: cursor, limit: limit, key: key, token: token)
        return SearchPage(hits: taken, next: next)
    }

    /// The page of `items` (already newest first) after `cursor`, keyed like the backend's list cursors.
    static func page<Item>(
        _ items: [Item], cursor: String?, limit: Int, key: (Item) -> Key, token: (Item) -> String
    ) -> (items: [Item], next: String?) {
        let after = cursor.flatMap { cursor in items.first { token($0) == cursor }.map(key) }
        let rest = after.map { after in items.filter { key($0) < after } } ?? items
        let taken = Array(rest.prefix(max(limit, 1)))
        let next = rest.count > taken.count ? taken.last.map(token) : nil
        return (taken, next)
    }

    /// A sort key: time, kind, id, compared in that order.
    struct Key: Comparable {
        var at: Int64
        var kind: String
        var id: String

        static func < (lhs: Key, rhs: Key) -> Bool {
            (lhs.at, lhs.kind, lhs.id) < (rhs.at, rhs.kind, rhs.id)
        }
    }

    private static func key(_ hit: TextHit) -> Key {
        Key(at: hit.at.unixMs, kind: hit.kind.rawValue, id: hit.id)
    }

    private static func token(_ hit: TextHit) -> String {
        "\(hit.at.unixMs)\(separator)\(hit.kind.rawValue)\(separator)\(hit.id)"
    }

    /// The query's words, lowercase, each with a letter or digit.
    private static func extractTerms(_ query: String) -> [String] {
        query.lowercased()
            .filter { $0.isLetter || $0.isNumber || $0.isWhitespace || $0 == "'" || $0 == "-" }
            .split(whereSeparator: \.isWhitespace)
            .map(String.init)
            .filter { $0.contains { $0.isLetter || $0.isNumber } }
    }

    /// Each word of `text`, lowercase, with its UTF-8 byte range.
    private static func words(of text: String) -> [(word: String, range: TextRange)] {
        var found: [(String, TextRange)] = []
        var start: String.Index?
        for index in Array(text.indices) + [text.endIndex] {
            let isWord = index < text.endIndex && (text[index].isLetter || text[index].isNumber)
            if isWord, start == nil { start = index }
            if !isWord, let begin = start {
                found.append((text[begin..<index].lowercased(), utf8Range(text, begin..<index)))
                start = nil
            }
        }
        return found
    }

    /// The words of `text` that start with a term, whole.
    private static func wordRanges(_ text: String, _ terms: [String]) -> [TextRange] {
        words(of: text).filter { word in terms.contains { word.word.hasPrefix($0) } }.map(\.range)
    }

    /// Where any term occurs in `text`, any case.
    private static func substringRanges(_ text: String, _ terms: [String]) -> [TextRange] {
        let ranges = terms.flatMap { term in
            var found: [TextRange] = []
            var from = text.startIndex
            while let match = text.range(of: term, options: .caseInsensitive, range: from..<text.endIndex) {
                found.append(utf8Range(text, match))
                from = match.upperBound
            }
            return found
        }
        return ranges.sorted { ($0.start, $0.end) < ($1.start, $1.end) }
    }

    private static func utf8Range(_ text: String, _ range: Range<String.Index>) -> TextRange {
        TextRange(
            start: text.utf8.distance(from: text.utf8.startIndex, to: range.lowerBound),
            end: text.utf8.distance(from: text.utf8.startIndex, to: range.upperBound))
    }
}
