import Foundation

/// Markdown that grows at its end (a reply streaming in): blocks that can no longer change are parsed once, and only
/// the open tail is parsed again on each update. A block is closed once a blank line follows it outside a code fence or
/// display formula, the same boundary `MarkdownBlock.parse` splits on, so the blocks always equal a whole parse.
public struct MarkdownDocument: Equatable, Sendable {
    public private(set) var blocks: [MarkdownBlock] = []
    /// The closed part of the source, and its blocks.
    private var closedSource = ""
    private var closedBlocks: [MarkdownBlock] = []

    /// How many characters show, where the newest fade in.
    public var shownCount: Int { blocks.reduce(0) { $0 + $1.shownCount } }

    public init(_ markdown: String = "") {
        update(markdown)
    }

    /// Takes the whole markdown as it is now. Text added at the end parses only the open tail; anything else starts over.
    /// `streaming`: the text is still arriving, so a bold or code mark on its last line still waiting for its pair is
    /// closed for now (`healed`), never shown as stars.
    public mutating func update(_ markdown: String, streaming: Bool = false) {
        let markdown = streaming ? Self.healed(markdown) : markdown
        if !markdown.hasPrefix(closedSource) {
            closedSource = ""
            closedBlocks = []
        }
        let tail = markdown.dropFirst(closedSource.count)
        if let boundary = Self.lastClosedBoundary(in: tail) {
            let closing = String(tail[..<boundary])
            closedBlocks += MarkdownBlock.parse(closing)
            closedSource += closing
        }
        blocks = closedBlocks + MarkdownBlock.parse(String(markdown.dropFirst(closedSource.count)))
    }

    /// Where the last blank line outside a fence or formula ends, when more text follows it: everything before it is
    /// closed.
    private static func lastClosedBoundary(in text: Substring) -> Substring.Index? {
        var open: String?
        var boundary: Substring.Index?
        var lineStart = text.startIndex
        while let newline = text[lineStart...].firstIndex(of: "\n") {
            let line = text[lineStart..<newline].trimmingCharacters(in: .whitespaces)
            let next = text.index(after: newline)
            if let fence = open {
                if line.hasPrefix(fence) || (fence != "```" && line.hasSuffix(fence)) { open = nil }
            } else if line.hasPrefix("```") {
                open = "```"
            } else if line.hasPrefix("$$"), !(line.count > 2 && line.hasSuffix("$$")) {
                open = "$$"
            } else if line.hasPrefix("\\["), !line.hasSuffix("\\]") {
                open = "\\]"
            } else if line.isEmpty, next < text.endIndex {
                boundary = next
            }
            lineStart = next
        }
        return boundary
    }
}
