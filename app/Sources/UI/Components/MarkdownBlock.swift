import Foundation

/// A block of Markdown, parsed line by line: what `MarkdownView` draws.
public enum MarkdownBlock: Hashable, Sendable {
    case heading(level: Int, text: InlineMarkdown)
    case paragraph(InlineMarkdown)
    case bulletList([InlineMarkdown])
    case numberedList(start: Int, items: [InlineMarkdown])
    case quote(InlineMarkdown)
    case code(language: String?, code: String)
    /// A display formula (LaTeX).
    case math(String)
    case table(header: [InlineMarkdown], rows: [[InlineMarkdown]])
    case rule

    var isList: Bool {
        switch self {
        case .bulletList, .numberedList: true
        default: false
        }
    }

    /// How many characters of it show, where its newest fade in: a table's rows and a formula come in whole.
    var shownCount: Int {
        switch self {
        case .heading(_, let text), .paragraph(let text), .quote(let text): text.shown.count
        case .bulletList(let items), .numberedList(_, let items): items.reduce(0) { $0 + $1.shown.count }
        case .code(_, let code): code.count
        case .math, .table, .rule: 0
        }
    }

    /// The blocks of text still arriving: only its last words are open, everything before them is whole.
    static func parseOpen(_ markdown: String) -> [MarkdownBlock] {
        let blocks = parse(markdown)
        return blocks.dropLast() + blocks.suffix(1).map(\.opened)
    }

    /// The block with its last words still arriving.
    private var opened: MarkdownBlock {
        switch self {
        case .heading(let level, let text): .heading(level: level, text: text.opened)
        case .paragraph(let text): .paragraph(text.opened)
        case .quote(let text): .quote(text.opened)
        case .bulletList(let items): .bulletList(Self.opened(items))
        case .numberedList(let start, let items): .numberedList(start: start, items: Self.opened(items))
        case .code, .math, .table, .rule: self
        }
    }

    private static func opened(_ items: [InlineMarkdown]) -> [InlineMarkdown] {
        items.dropLast() + items.suffix(1).map(\.opened)
    }

    /// The blocks of `markdown`. An unclosed code fence (a reply still streaming) runs to the end.
    public static func parse(_ markdown: String) -> [MarkdownBlock] {
        var blocks: [MarkdownBlock] = []
        var lines = markdown.components(separatedBy: "\n")[...]
        var paragraph: [String] = []
        /// The line before belongs to a list: a line right under it is its item's, whatever its indent.
        var isUnderList = false

        func endParagraph() {
            if !paragraph.isEmpty { blocks.append(.paragraph(InlineMarkdown(paragraph.joined(separator: "\n")))) }
            paragraph = []
        }

        while let line = lines.popFirst() {
            let trimmed = line.trimmingCharacters(in: .whitespaces)
            if trimmed.hasPrefix("```") {
                endParagraph()
                let language = String(trimmed.dropFirst(3)).trimmingCharacters(in: .whitespaces)
                var code: [String] = []
                var isClosed = false
                while !isClosed, let next = lines.popFirst() {
                    isClosed = next.trimmingCharacters(in: .whitespaces).hasPrefix("```")
                    if !isClosed { code.append(next) }
                }
                // Still arriving: the line its last newline opens waits for its first word, so closing never shrinks it.
                if !isClosed, code.last?.isEmpty == true { code.removeLast() }
                let body = code.joined(separator: "\n")
                blocks.append(
                    isFormulaFence(trimmed)
                        ? .math(body) : .code(language: language.isEmpty ? nil : language, code: body))
            } else if let closer = formulaCloser(of: trimmed) {
                endParagraph()
                var body = String(trimmed.dropFirst(2))
                if let end = body.range(of: closer) {
                    // Words after it on its line are the next paragraph's.
                    let rest = String(body[end.upperBound...])
                    if !rest.allSatisfy(\.isWhitespace) { lines = [rest] + lines }
                    body = String(body[..<end.lowerBound])
                } else {
                    while let next = lines.popFirst() {
                        let line = next.trimmingCharacters(in: .whitespaces)
                        if line.hasSuffix(closer) {
                            body += "\n" + line.dropLast(2)
                            break
                        }
                        body += "\n" + next
                    }
                }
                blocks.append(.math(body.trimmingCharacters(in: .whitespacesAndNewlines)))
            } else if trimmed.isEmpty {
                endParagraph()
                isUnderList = false
            } else if let level = headingLevel(trimmed) {
                endParagraph()
                blocks.append(.heading(level: level, text: InlineMarkdown(String(trimmed.dropFirst(level + 1)))))
            } else if ["---", "***", "___"].contains(trimmed) {
                endParagraph()
                blocks.append(.rule)
            } else if trimmed.hasPrefix(">") {
                endParagraph()
                var quote = [String(trimmed.dropFirst()).trimmingCharacters(in: .whitespaces)]
                while let next = lines.first?.trimmingCharacters(in: .whitespaces), next.hasPrefix(">") {
                    quote.append(String(next.dropFirst()).trimmingCharacters(in: .whitespaces))
                    lines.removeFirst()
                }
                blocks.append(.quote(InlineMarkdown(quote.joined(separator: "\n"))))
            } else if bullet(trimmed) != nil {
                endParagraph()
                var items = [bullet(trimmed) ?? ""]
                while let next = lines.first, let item = bullet(next.trimmingCharacters(in: .whitespaces)) {
                    items.append(item)
                    lines.removeFirst()
                }
                blocks.append(.bulletList(items.map { InlineMarkdown($0) }))
                isUnderList = true
            } else if let (start, item) = numbered(trimmed) {
                endParagraph()
                var items = [item]
                while let next = lines.first, let (_, item) = numbered(next.trimmingCharacters(in: .whitespaces)) {
                    items.append(item)
                    lines.removeFirst()
                }
                blocks.append(.numberedList(start: start, items: items.map { InlineMarkdown($0) }))
                isUnderList = true
            } else if trimmed.hasPrefix("|"), let separator = lines.first, isTableSeparator(separator) {
                endParagraph()
                lines.removeFirst()
                let header = cells(trimmed)
                var rows: [[String]] = []
                while let next = lines.first, next.trimmingCharacters(in: .whitespaces).hasPrefix("|") {
                    // Cells past the header's join the last column, so none is lost and the columns hold.
                    let row = cells(next)
                    rows.append(
                        row.prefix(header.count - 1) + [row.dropFirst(header.count - 1).joined(separator: " | ")])
                    lines.removeFirst()
                }
                blocks.append(
                    .table(
                        header: header.map { InlineMarkdown($0) },
                        rows: rows.map { $0.map { InlineMarkdown($0) } })
                )
            } else {
                // Up to three spaces mean nothing in Markdown; more is code or text lined up by hand, kept as written.
                let text = line.drop { $0.isWhitespace }
                let isSetIn = line.hasPrefix("    ") || line.hasPrefix("\t")
                paragraph.append(isSetIn && !isUnderList ? line : String(text))
            }
        }
        endParagraph()
        return blocks
    }

    /// Whether the code fence `line` opens holds a display formula.
    static func isFormulaFence(_ line: String) -> Bool {
        ["math", "latex"].contains(line.dropFirst(3).trimmingCharacters(in: .whitespaces).lowercased())
    }

    /// What ends the display formula `line` opens; nil when it opens none.
    static func formulaCloser(of line: String) -> String? {
        if line.hasPrefix("$$") { return "$$" }
        return line.hasPrefix("\\[") ? "\\]" : nil
    }

    private static func headingLevel(_ line: String) -> Int? {
        let hashes = line.prefix { $0 == "#" }.count
        guard (1...6).contains(hashes), line.dropFirst(hashes).first == " " else { return nil }
        return hashes
    }

    private static func bullet(_ line: String) -> String? {
        for marker in ["- ", "* ", "+ "] where line.hasPrefix(marker) {
            return line.dropFirst(2).trimmingCharacters(in: .whitespaces)
        }
        return nil
    }

    private static func numbered(_ line: String) -> (Int, String)? {
        let digits = line.prefix { $0.isNumber }
        guard !digits.isEmpty, let start = Int(digits) else { return nil }
        let rest = line.dropFirst(digits.count)
        guard rest.hasPrefix(". ") || rest.hasPrefix(") ") else { return nil }
        return (start, rest.dropFirst(2).trimmingCharacters(in: .whitespaces))
    }

    private static func isTableSeparator(_ line: String) -> Bool {
        let trimmed = line.trimmingCharacters(in: .whitespaces)
        return trimmed.hasPrefix("|") && trimmed.allSatisfy { "|-: ".contains($0) } && trimmed.contains("-")
    }

    /// A row's cells: split at its pipes, not at an escaped one ("\\|"), which is a pipe in the cell.
    private static func cells(_ line: String) -> [String] {
        var cells = [""]
        var isEscaped = false
        for character in line.trimmingCharacters(in: .whitespaces) {
            if character == "|", isEscaped {
                cells[cells.count - 1].removeLast()
                cells[cells.count - 1].append(character)
            } else if character == "|" {
                cells.append("")
            } else {
                cells[cells.count - 1].append(character)
            }
            isEscaped = character == "\\" && !isEscaped
        }
        // The row's own edges.
        if cells.count > 1, cells.first?.isEmpty == true { cells.removeFirst() }
        if cells.count > 1, cells.last?.isEmpty == true { cells.removeLast() }
        return cells.map { $0.trimmingCharacters(in: .whitespaces) }
    }
}
