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
        return String(text[..<lineStart]) + healedLine(String(text[lineStart...]))
    }

    /// The line still arriving, as shown: what would show as raw marks now and reflow once its pair comes never shows.
    /// Open emphasis, strike and code marks close; a link being written shows as its words, its brackets hidden until
    /// its address starts, then closed; an image waits whole; a mark with nothing after it yet waits. (The same repairs
    /// as the streaming tail of github.com/Lakr233/MarkdownView, on the last line only.)
    static func healedLine(_ line: String) -> String {
        let chars = Array(line)
        var hidden = Set<Int>()
        var openers: [(mark: Character, count: Int)] = []
        var brackets: [Int] = []
        // What closes a code span or a link address still being written: everything after its start is inside it.
        var closer = ""
        // Everything from here waits (an image still being written).
        var cut: Int?
        var index = 0
        scan: while index < chars.count {
            let char = chars[index]
            switch char {
            case "\\":
                guard index + 1 < chars.count else {
                    hidden.insert(index)
                    break scan
                }
                index += 2
            case "`":
                let run = runLength(of: char, in: chars, from: index)
                if let close = findRun(of: char, length: run, in: chars, from: index + run) {
                    index = close + run
                    continue
                }
                guard index + run < chars.count else {
                    hidden.formUnion(index..<(index + run))
                    break scan
                }
                // A mark before a space opens nothing.
                guard !chars[index + run].isWhitespace else {
                    index += run
                    continue
                }
                closer = String(repeating: "`", count: run)
                break scan
            case "*", "_", "~":
                let run = runLength(of: char, in: chars, from: index)
                let start = index
                index += run
                if char == "~", run != 2 { continue }
                let before = start > 0 ? chars[start - 1] : nil
                let after = index < chars.count ? chars[index] : nil
                let canClose = before.map { !$0.isWhitespace } ?? false
                if canClose, close(char, run: run, in: &openers) { continue }
                guard let after else {
                    // A mark with nothing after it yet: an opening one waits for its word.
                    if !canClose { hidden.formUnion(start..<index) }
                    continue
                }
                // Inside a word (snake_case, 2*3) a mark opens nothing.
                if let before, before.isLetter || before.isNumber, after.isLetter || after.isNumber { continue }
                if !after.isWhitespace { openers.append((char, min(run, 3))) }
            case "!" where index + 1 < chars.count && chars[index + 1] == "[":
                if let end = linkEnd(in: chars, label: index + 1) {
                    index = end
                    continue
                }
                cut = index
                break scan
            case "[":
                if index == 0 || !(chars[index - 1].isLetter || chars[index - 1].isNumber) { brackets.append(index) }
                index += 1
            case "]":
                guard let open = brackets.popLast() else {
                    index += 1
                    continue
                }
                guard index + 1 < chars.count else {
                    // Its words are done and its address not begun: no brackets show yet.
                    if isLinkLabel(chars[(open + 1)..<index]) { hidden.formUnion([open, index]) }
                    break scan
                }
                guard chars[index + 1] == "(" else {
                    index += 1
                    continue
                }
                if let close = parenClose(in: chars, from: index + 2) {
                    index = close + 1
                    continue
                }
                closer = ")"
                break scan
            default:
                index += 1
            }
        }
        // A link's words still being written: its opening bracket waits with its address.
        for open in brackets where cut.map({ open < $0 }) ?? true {
            if isLinkLabel(chars[(open + 1)..<(cut ?? chars.count)]) { hidden.insert(open) }
        }
        var shown = String(chars[..<(cut ?? chars.count)].indices.filter { !hidden.contains($0) }.map { chars[$0] })
        // A closing mark may not follow a space, so it goes right after the last letter.
        if cut != nil || closer.hasPrefix("`") || (closer.isEmpty && !openers.isEmpty) {
            while shown.last?.isWhitespace == true { shown.removeLast() }
        }
        return shown + closer + openers.reversed().map { String(repeating: $0.mark, count: $0.count) }.joined()
    }

    /// Closes the newest open mark of `char` with a run of `run`; a shorter run leaves the rest of it open.
    private static func close(_ char: Character, run: Int, in openers: inout [(mark: Character, count: Int)]) -> Bool {
        guard let open = openers.lastIndex(where: { $0.mark == char }) else { return false }
        let count = openers[open].count
        openers.removeSubrange((open + 1)...)
        if run < count { openers[open].count = count - run } else { openers.remove(at: open) }
        return true
    }

    private static func runLength(of char: Character, in chars: [Character], from start: Int) -> Int {
        chars[start...].prefix { $0 == char }.count
    }

    /// Where a run of exactly `length` `char`s starts at or after `start`.
    private static func findRun(of char: Character, length: Int, in chars: [Character], from start: Int) -> Int? {
        var index = start
        while index < chars.count {
            let run = chars[index] == char ? runLength(of: char, in: chars, from: index) : 0
            if run == length { return index }
            index += max(run, 1)
        }
        return nil
    }

    /// The `)` that closes a link address opening before `start`, its own parentheses paired.
    private static func parenClose(in chars: [Character], from start: Int) -> Int? {
        var depth = 0
        for index in start..<chars.count {
            if chars[index] == "(" { depth += 1 }
            if chars[index] == ")" {
                if depth == 0 { return index }
                depth -= 1
            }
        }
        return nil
    }

    /// Past an image's whole `[words](address)` from its `[` at `label`, or its `[words]` when no address follows; nil
    /// while it is still being written.
    private static func linkEnd(in chars: [Character], label: Int) -> Int? {
        guard let right = chars[(label + 1)...].firstIndex(of: "]"), right + 1 < chars.count else { return nil }
        guard chars[right + 1] == "(" else { return right + 1 }
        return parenClose(in: chars, from: right + 2).map { $0 + 1 }
    }

    /// Words in brackets that may be a link's: not a citation's number ("[1]", "[2, 3]"), which shows as written.
    private static func isLinkLabel(_ label: ArraySlice<Character>) -> Bool {
        !label.allSatisfy { $0.isNumber || $0 == "," || $0.isWhitespace }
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
        // A rule still arriving ("--" before "---"), or a heading's underline: shown, it would be words, then go.
        if let first = marker.first, "-_*".contains(first), marker.allSatisfy({ $0 == first }) { return marker.count < 3 }
        if marker.allSatisfy({ $0 == "=" }) { return true }
        // A task's box before its words ("- [", "- [ ]", "- [x]").
        if let first = marker.first, "-*+".contains(first) {
            let box = marker.dropFirst().trimmingCharacters(in: .whitespaces)
            if ["[", "[ ", "[ ]", "[x", "[x]", "[X", "[X]"].contains(box) { return true }
        }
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
