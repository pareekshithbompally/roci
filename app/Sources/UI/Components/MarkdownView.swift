import SwiftUI

/// Markdown drawn natively: headings, paragraphs with inline styles, links and formulas, lists, quotes, code with a
/// copy button, tables, display math. Text is selectable. Blocks are compared, so while a reply streams only the block
/// that changed is drawn again.
public struct MarkdownView: View {
    private let blocks: [MarkdownBlock]
    private let style: MarkdownStyle
    /// Its last block is the end of text still arriving (`RevealFade`), or was: `growing` says whether it still is.
    private let edge: LiveEdge?
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    /// The end of a reply that is (or was just) streaming in.
    public struct LiveEdge: Equatable, Sendable {
        public var growing: Bool

        public init(growing: Bool) {
            self.growing = growing
        }
    }

    public init(_ markdown: String, style: MarkdownStyle = .prose) {
        blocks = MarkdownBlock.parse(markdown)
        self.style = style
        edge = nil
    }

    /// Text that grows at its end: its blocks parsed as they close, its newest words fading in while `edge` grows.
    public init(_ document: MarkdownDocument, style: MarkdownStyle = .prose, edge: LiveEdge?) {
        blocks = document.blocks
        self.style = style
        self.edge = edge
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(blocks.enumerated()), id: \.offset) { index, block in
                let view = MarkdownBlockView(block: block, style: style).equatable()
                    .padding(.top, spacing(before: index))
                if let edge, !reduceMotion, index == blocks.count - 1 {
                    view
                        .textRenderer(RevealFade(strength: edge.growing ? 1 : 0))
                        .animation(Motion.standard, value: edge.growing)
                } else {
                    view
                }
            }
        }
        .font(style.font)
        .lineSpacing(style.lineSpacing)
        .foregroundStyle(style.color)
        .textSelection(.enabled)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// The room above block `index`: none first; a heading's room above it; a heading's next block sits close under it.
    private func spacing(before index: Int) -> CGFloat {
        guard index > 0 else { return 0 }
        if case .heading = blocks[index] { return style.headingSpacing }
        if case .heading = blocks[index - 1] { return style.itemSpacing }
        return style.blockSpacing
    }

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
                let size = Typography.proseSize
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
        guard var attributed = try? AttributedString(markdown: text, options: options) else {
            return Text(verbatim: text)
        }
        for run in attributed.runs {
            if run.inlinePresentationIntent?.contains(.code) == true {
                attributed[run.range].font = Typography.inlineCode
                attributed[run.range].backgroundColor = Palette.layer2
            }
            if run.link != nil { attributed[run.range].foregroundColor = Palette.copper }
        }
        return Text(attributed)
    }
}

/// One block of Markdown; equal blocks aren't drawn again.
struct MarkdownBlockView: View, Equatable {
    let block: MarkdownBlock
    let style: MarkdownStyle
    @Environment(\.colorScheme) private var colorScheme

    nonisolated static func == (lhs: MarkdownBlockView, rhs: MarkdownBlockView) -> Bool {
        lhs.block == rhs.block && lhs.style == rhs.style
    }

    var body: some View {
        switch block {
        case .heading(let level, let text):
            inline(text).font(style.headingFont(level: level))
        case .paragraph(let text):
            inline(text)
        case .bulletList(let items):
            list(items.map { ("•", $0) })
        case .numberedList(let start, let items):
            list(items.enumerated().map { ("\(start + $0.offset).", $0.element) })
        case .quote(let text):
            inline(text)
                .foregroundStyle(Palette.secondaryText)
                .padding(.leading, Spacing.large)
                .overlay(alignment: .leading) {
                    Rectangle().fill(Palette.strongHairline).frame(width: Layout.quoteRule)
                }
        case .code(let language, let code):
            CodeBlockView(language: language, code: code)
        case .math(let latex):
            MathBlockView(latex: latex)
        case .table(let header, let rows):
            MarkdownTableView(header: header, rows: rows)
        case .rule:
            Divider().padding(.vertical, Spacing.large)
        }
    }

    private func inline(_ text: String) -> Text {
        MarkdownView.inline(text, dark: colorScheme == .dark)
    }

    private func list(_ items: [(marker: String, text: String)]) -> some View {
        VStack(alignment: .leading, spacing: style.itemSpacing) {
            ForEach(Array(items.enumerated()), id: \.offset) { _, item in
                HStack(alignment: .firstTextBaseline, spacing: Spacing.compact) {
                    Text(item.marker).monospacedDigit().frame(minWidth: Layout.listMarker, alignment: .trailing)
                    inline(item.text)
                }
            }
        }
    }
}

#Preview("Markdown: reply", traits: .fixedLayout(width: Layout.chatColumn, height: Layout.previewTall)) {
    ScrollView {
        MarkdownView(
            """
            # A heading
            A paragraph with **bold**, *italic*, `code` and a [link](https://example.com), and $E = mc^2$ inline.

            - First point
            - Second point

            1. Step one
            2. Step two

            > A quote that runs a little long to show how it wraps across the column's width.

            | Name | Value |
            |---|---|
            | Alpha | 1 |

            ```swift
            let answer = 42
            ```

            $$\\frac{a}{b}$$
            """
        )
        .padding(Spacing.xLarge)
    }
    .background(Palette.page)
}

#Preview("Markdown: thinking", traits: .fixedLayout(width: Layout.chatColumn, height: Layout.previewShort)) {
    MarkdownView("**Comparing frameworks**\n\nI'm weighing the two architectures and their data layers.", style: .aside)
        .padding(Spacing.xLarge)
        .background(Palette.page)
}
