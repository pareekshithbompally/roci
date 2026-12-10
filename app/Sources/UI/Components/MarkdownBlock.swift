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

    /// The blocks of `markdown`. An unclosed code fence (a reply still streaming) runs to the end.
    public static func parse(_ markdown: String) -> [MarkdownBlock] {
        var blocks: [MarkdownBlock] = []
        var lines = markdown.components(separatedBy: "\n")[...]
        var paragraph: [String] = []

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
                while let next = lines.popFirst(), !next.trimmingCharacters(in: .whitespaces).hasPrefix("```") {
                    code.append(next)
                }
                let body = code.joined(separator: "\n")
                blocks.append(
                    language.lowercased() == "math" || language.lowercased() == "latex"
                        ? .math(body) : .code(language: language.isEmpty ? nil : language, code: body))
            } else if let opener = ["$$", "\\["].first(where: { trimmed.hasPrefix($0) }) {
                endParagraph()
                let closer = opener == "$$" ? "$$" : "\\]"
                var body = String(trimmed.dropFirst(2))
                if body.hasSuffix(closer), body.count >= 2 {
                    body = String(body.dropLast(2))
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
            } else if let (start, item) = numbered(trimmed) {
                endParagraph()
                var items = [item]
                while let next = lines.first, let (_, item) = numbered(next.trimmingCharacters(in: .whitespaces)) {
                    items.append(item)
                    lines.removeFirst()
                }
                blocks.append(.numberedList(start: start, items: items.map { InlineMarkdown($0) }))
            } else if trimmed.hasPrefix("|"), let separator = lines.first, isTableSeparator(separator) {
                endParagraph()
                lines.removeFirst()
                var rows: [[String]] = []
                while let next = lines.first, next.trimmingCharacters(in: .whitespaces).hasPrefix("|") {
                    rows.append(cells(next))
                    lines.removeFirst()
                }
                blocks.append(
                    .table(
                        header: cells(trimmed).map { InlineMarkdown($0) },
                        rows: rows.map { $0.map { InlineMarkdown($0) } })
                )
            } else {
                paragraph.append(line)
            }
        }
        endParagraph()
        return blocks
    }

    private static func headingLevel(_ line: String) -> Int? {
        let hashes = line.prefix { $0 == "#" }.count
        guard (1...6).contains(hashes), line.dropFirst(hashes).first == " " else { return nil }
        return hashes
    }

    private static func bullet(_ line: String) -> String? {
        for marker in ["- ", "* ", "+ "] where line.hasPrefix(marker) {
            return String(line.dropFirst(2))
        }
        return nil
    }

    private static func numbered(_ line: String) -> (Int, String)? {
        let digits = line.prefix { $0.isNumber }
        guard !digits.isEmpty, let start = Int(digits) else { return nil }
        let rest = line.dropFirst(digits.count)
        guard rest.hasPrefix(". ") || rest.hasPrefix(") ") else { return nil }
        return (start, String(rest.dropFirst(2)))
    }

    private static func isTableSeparator(_ line: String) -> Bool {
        let trimmed = line.trimmingCharacters(in: .whitespaces)
        return trimmed.hasPrefix("|") && trimmed.allSatisfy { "|-: ".contains($0) } && trimmed.contains("-")
    }

    private static func cells(_ line: String) -> [String] {
        var trimmed = line.trimmingCharacters(in: .whitespaces)
        if trimmed.hasPrefix("|") { trimmed.removeFirst() }
        if trimmed.hasSuffix("|") { trimmed.removeLast() }
        return trimmed.components(separatedBy: "|").map { $0.trimmingCharacters(in: .whitespaces) }
    }
}
