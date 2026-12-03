import SwiftUI

/// Markdown drawn natively: headings, paragraphs with inline styles and links, lists, quotes, code with a copy
/// button, tables. Text is selectable.
public struct MarkdownView: View {
    @Environment(\.colorScheme) private var colorScheme
    private let blocks: [MarkdownBlock]

    public init(_ markdown: String) {
        blocks = MarkdownBlock.parse(markdown)
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.medium) {
            ForEach(Array(blocks.enumerated()), id: \.offset) { _, block in
                view(for: block)
            }
        }
        .textSelection(.enabled)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    @ViewBuilder private func view(for block: MarkdownBlock) -> some View {
        switch block {
        case .heading(let level, let text):
            Self.inline(text, dark: dark).font(
                level <= 1 ? Typography.title : level == 2 ? .title3.weight(.semibold) : Typography.heading)
        case .paragraph(let text):
            Self.inline(text, dark: dark)
        case .bulletList(let items):
            VStack(alignment: .leading, spacing: Spacing.xSmall) {
                ForEach(Array(items.enumerated()), id: \.offset) { _, item in
                    HStack(alignment: .firstTextBaseline, spacing: Spacing.small) {
                        Text("•").foregroundStyle(Palette.secondaryText)
                        Self.inline(item, dark: dark)
                    }
                }
            }
        case .numberedList(let start, let items):
            VStack(alignment: .leading, spacing: Spacing.xSmall) {
                ForEach(Array(items.enumerated()), id: \.offset) { index, item in
                    HStack(alignment: .firstTextBaseline, spacing: Spacing.small) {
                        Text("\(start + index).").monospacedDigit().foregroundStyle(Palette.secondaryText)
                        Self.inline(item, dark: dark)
                    }
                }
            }
        case .quote(let text):
            Self.inline(text, dark: dark)
                .foregroundStyle(Palette.secondaryText)
                .padding(.leading, Spacing.medium)
                .overlay(alignment: .leading) { Capsule().fill(Palette.separator).frame(width: 3) }
        case .code(let language, let code):
            CodeBlockView(language: language, code: code)
        case .math(let latex):
            MathBlockView(latex: latex)
        case .table(let header, let rows):
            MarkdownTableView(header: header, rows: rows)
        case .rule:
            Divider()
        }
    }

    private var dark: Bool { colorScheme == .dark }

    /// Inline Markdown (bold, italic, code, links) with inline formulas drawn in the line; plain text where it doesn't
    /// parse.
    static func inline(_ text: String, dark: Bool) -> Text {
        let pieces = InlineMath.split(text)
        guard pieces.contains(where: { if case .math = $0 { true } else { false } }) else { return markdown(text) }
        return pieces.reduce(Text(verbatim: "")) { line, piece in
            switch piece {
            case .text(let text):
                return Text("\(line)\(markdown(text))")
            case .math(let latex):
                let size = NSFont.preferredFont(forTextStyle: .body).pointSize
                guard let image = MathRenderer.image(latex: latex, fontSize: size, inline: true, dark: dark) else {
                    return Text("\(line)\(Text(verbatim: "$\(latex)$"))")
                }
                let descent = MathRenderer.descent(latex: latex, fontSize: size, dark: dark)
                return Text("\(line)\(Text(Image(nsImage: image)).baselineOffset(-descent))")
            }
        }
    }

    private static func markdown(_ text: String) -> Text {
        let options = AttributedString.MarkdownParsingOptions(interpretedSyntax: .inlineOnlyPreservingWhitespace)
        if let attributed = try? AttributedString(markdown: text, options: options) {
            return Text(attributed)
        }
        return Text(verbatim: text)
    }
}
