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

    /// The streaming text as shown: a bare block marker waits for its first word; an unpaired bold or code mark closes.
    static func healed(_ text: String) -> String {
        let lineStart = text.lastIndex(of: "\n").map { text.index(after: $0) } ?? text.startIndex
        if isBlockMarker(text[lineStart...]) { return String(text[..<lineStart]) }
        guard !isInsideFence(text) else { return text }
        if let shown = heldTable(text, lineStart: lineStart) { return shown }
        var line = String(text[lineStart...])
        for mark in ["**", "`"] where line.components(separatedBy: mark).count.isMultiple(of: 2) {
            guard let open = line.range(of: mark, options: .backwards) else { continue }
            if line[open.upperBound...].trimmingCharacters(in: .whitespaces).isEmpty {
                line.removeSubrange(open)
            } else {
                // A closing mark may not follow a space, so it goes right after the last letter.
                while line.last?.isWhitespace == true { line.removeLast() }
                line += mark
            }
        }
        return String(text[..<lineStart]) + line
    }

    /// A table's rows show whole: the row still arriving waits for its end, and the table for its first full row, so its
    /// source never shows and its columns are set once. Nil when the text doesn't end in a table.
    private static func heldTable(_ text: String, lineStart: String.Index) -> String? {
        let isRow = { (line: Substring) in line.drop { $0.isWhitespace }.hasPrefix("|") }
        let hasOpenRow = isRow(text[lineStart...])
        guard hasOpenRow || lineStart == text.endIndex else { return nil }
        let rows = text[..<lineStart].split(separator: "\n", omittingEmptySubsequences: false).dropLast()
            .reversed().prefix(while: isRow)
        guard hasOpenRow || !rows.isEmpty else { return nil }
        // Its header, the line under it, and one row.
        guard rows.count < 3, let first = rows.last else { return String(text[..<lineStart]) }
        return String(text[..<first.startIndex])
    }

    /// Whether a line is only a block's marker so far ("1.", "-", "#", ">", a fence opening), shown alone it would jump.
    private static func isBlockMarker(_ line: Substring) -> Bool {
        let marker = line.trimmingCharacters(in: .whitespaces)
        guard !marker.isEmpty else { return false }
        if marker.hasPrefix("`") {
            return marker.hasPrefix("```") ? !marker.contains(" ") : marker.allSatisfy { $0 == "`" }
        }
        if ["-", "*", "+", ">"].contains(marker) { return true }
        if marker.allSatisfy({ $0 == "#" }) { return marker.count <= 6 }
        let digits = marker.last == "." || marker.last == ")" ? marker.dropLast() : Substring(marker)
        return !digits.isEmpty && digits.count <= 9 && digits.allSatisfy { $0.isASCII && $0.isNumber }
    }

    /// Whether the text ends inside a code fence (its last line included, when it opens one).
    static func isInsideFence(_ text: String) -> Bool {
        let fences = text.split(separator: "\n", omittingEmptySubsequences: false)
            .count { $0.trimmingCharacters(in: .whitespaces).hasPrefix("```") }
        return !fences.isMultiple(of: 2)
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
