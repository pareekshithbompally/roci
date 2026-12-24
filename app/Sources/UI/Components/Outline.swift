import Foundation

/// A page's headings in reading order, for its `OutlineRail`.
public struct Outline: Equatable, Sendable {
    public struct Heading: Identifiable, Equatable, Sendable {
        public let id: String
        /// 1 is the top level; a lower level sits under the one above it.
        public let level: Int
        public let title: String
        /// Other anchors that are read under it (a question's reply): with no heading on screen, it is the current one.
        public let body: [String]
        /// Its place among the page's parts when it isn't read yet; the page reads it before going there.
        public let unread: Int?

        public init(id: String, level: Int, title: String, body: [String] = [], unread: Int? = nil) {
            self.id = id
            self.level = level
            self.title = title
            self.body = body
            self.unread = unread
        }
    }

    public var headings: [Heading]

    public init(_ headings: [Heading] = []) {
        self.headings = headings
    }

    /// Enough headings to be worth a rail.
    public var isWorthShowing: Bool { headings.count >= Layout.outlineMinHeadings }

    /// The heading being read: the first one on screen, else the one whose body is; nil when neither shows.
    func current(shown: Set<String>) -> Heading.ID? {
        let heading =
            headings.first { shown.contains($0.id) } ?? headings.first { $0.body.contains(where: shown.contains) }
        return heading?.id
    }

    /// The headings in `blocks`, known as `anchor` and their place among them: the ids `MarkdownView` marks them with.
    public static func headings(of blocks: [MarkdownBlock], anchor: String) -> [Heading] {
        let found = blocks.compactMap { block -> (Int, String)? in
            if case .heading(let level, let text) = block { (level, text.shown) } else { nil }
        }
        return found.enumerated().map { Heading(id: id(anchor, $0.offset), level: $0.element.0, title: $0.element.1) }
    }

    /// The id of the `ordinal`th part under `anchor`: a heading, or a run of Markdown holding headings.
    public static func id(_ anchor: String, _ ordinal: Int) -> String { "\(anchor)\(separator)\(ordinal)" }

    /// The outermost anchor a heading id was made under, so a heading not yet laid out is reached through it.
    static func anchor(of id: String) -> String? {
        id.range(of: separator).map { String(id[..<$0.lowerBound]) }
    }

    private static let separator = "#"
}
