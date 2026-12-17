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
    /// `streaming`: the text is still arriving, so its last words are read as open and an unfinished block waits.
    public mutating func update(_ markdown: String, streaming: Bool = false) {
        let markdown = streaming ? Self.arriving(markdown) : markdown
        if !markdown.hasPrefix(closedSource) {
            closedSource = ""
            closedBlocks = []
        }
        let tail = markdown.dropFirst(closedSource.count)
        if let boundary = Self.scan(tail).boundary {
            let closing = String(tail[..<boundary])
            closedBlocks += MarkdownBlock.parse(closing)
            closedSource += closing
        }
        let open = String(markdown.dropFirst(closedSource.count))
        blocks = closedBlocks + (streaming ? MarkdownBlock.parseOpen(open) : MarkdownBlock.parse(open))
    }

    /// The streaming text up to what can be drawn: a bare block marker waits for its first word, a table for its rows.
    static func arriving(_ text: String) -> String {
        let lineStart = text.lastIndex(of: "\n").map { text.index(after: $0) } ?? text.startIndex
        if isBlockMarker(text[lineStart...]) { return String(text[..<lineStart]) }
        if let open = scan(text[...]).open {
            // Code shows as it arrives; a formula can't be drawn until it is whole.
            return open.isFormula ? String(text[..<open.start]) : text
        }
        return heldTable(text, lineStart: lineStart) ?? text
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
        if marker == "+" || marker == ">" || isRuleSoFar(marker) || isEmptyTask(marker) { return true }
        if marker.allSatisfy({ $0 == "#" }) { return marker.count <= 6 }
        let digits = marker.last == "." || marker.last == ")" ? marker.dropLast() : Substring(marker)
        return !digits.isEmpty && digits.count <= 9 && digits.allSatisfy { $0.isASCII && $0.isNumber }
    }

    /// A bullet, a rule or bold's opening mark ("-", "--", "***"): which one shows only with what follows it.
    private static func isRuleSoFar(_ marker: String) -> Bool {
        guard let first = marker.first, "-_*".contains(first) else { return false }
        return marker.allSatisfy { $0 == first }
    }

    /// A task's box before its words ("- [", "- [ ]", "- [x]").
    private static func isEmptyTask(_ marker: String) -> Bool {
        guard let first = marker.first, "-*+".contains(first) else { return false }
        return ["[", "[ ", "[ ]", "[x", "[x]", "[X", "[X]"].contains(marker.dropFirst().drop { $0 == " " })
    }

    /// A code fence or display formula the text ends inside.
    private struct OpenBlock {
        let closer: String
        let start: Substring.Index
        let isFormula: Bool
    }

    /// Where the last blank line outside a fence or formula ends, when more text follows it (everything before it is
    /// closed), and the fence or formula the text ends in.
    private static func scan(_ text: Substring) -> (boundary: Substring.Index?, open: OpenBlock?) {
        var open: OpenBlock?
        var boundary: Substring.Index?
        var lineStart = text.startIndex
        while lineStart < text.endIndex {
            let newline = text[lineStart...].firstIndex(of: "\n")
            let line = text[lineStart..<(newline ?? text.endIndex)].trimmingCharacters(in: .whitespaces)
            let next = newline.map { text.index(after: $0) } ?? text.endIndex
            if let closer = open?.closer {
                if line.hasPrefix(closer) || (closer != "```" && line.hasSuffix(closer)) { open = nil }
            } else if let closer = closer(openedBy: line) {
                open = OpenBlock(
                    closer: closer, start: lineStart,
                    isFormula: closer != "```" || MarkdownBlock.isFormulaFence(line))
            } else if line.isEmpty, next < text.endIndex {
                boundary = next
            }
            lineStart = next
        }
        return (boundary, open)
    }

    /// What ends the fence or formula `line` opens; nil when it opens none, or closes it itself.
    private static func closer(openedBy line: String) -> String? {
        if line.hasPrefix("```") { return "```" }
        guard let closer = MarkdownBlock.formulaCloser(of: line) else { return nil }
        return line.dropFirst(2).contains(closer) ? nil : closer
    }
}
