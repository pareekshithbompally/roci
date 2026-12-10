import SwiftUI

/// Markdown drawn natively: headings, paragraphs with inline styles, links and formulas, lists, quotes, code with a
/// copy button, tables, display math. Text is selectable. Blocks are compared, so while a reply streams only the block
/// that changed is drawn again.
public struct MarkdownView: View {
    private let blocks: [MarkdownBlock]
    private let style: MarkdownStyle
    /// Its last block is the end of text still arriving: its newest words fade in (`RevealFade`).
    private let edge: LiveEdge?
    /// What Read Aloud is saying now, lit where it is found.
    private let highlight: SpokenHighlight?

    /// The end of a reply streaming in: its newest characters' ages, newest first (`RevealFade`).
    public struct LiveEdge: Equatable, Sendable {
        public var ages: [Double]

        public init(ages: [Double]) {
            self.ages = ages
        }
    }

    public init(_ markdown: String, style: MarkdownStyle = .prose, highlight: SpokenHighlight? = nil) {
        blocks = MarkdownBlock.parse(markdown)
        self.style = style
        edge = nil
        self.highlight = highlight
    }

    /// Text that grows at its end: its blocks parsed as they close, its newest words fading in (`edge`).
    public init(_ document: MarkdownDocument, style: MarkdownStyle = .prose, edge: LiveEdge?) {
        blocks = document.blocks
        self.style = style
        self.edge = edge
        highlight = nil
    }

    public var body: some View {
        let lit = highlight.flatMap { highlight in blocks.firstIndex { $0.holds(highlight.sentence) } }
        return VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(blocks.enumerated()), id: \.offset) { index, block in
                MarkdownBlockView(
                    block: block, style: style, edge: index == blocks.count - 1 ? edge : nil,
                    highlight: index == lit ? highlight : nil
                )
                .equatable()
                .padding(.top, spacing(before: index))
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
        if case .heading = blocks[index - 1] { return style.headingGap }
        if blocks[index].isList { return style.blockSpacing + style.listLead }
        if blocks[index - 1].isList { return style.blockSpacing + style.listTrail }
        return style.blockSpacing
    }

    /// Inline Markdown (bold, italic, code, links) with inline formulas drawn in the line; plain text where it doesn't
    /// parse.
    static func inline(_ text: String, dark: Bool, scale: CGFloat = 1, highlight: SpokenHighlight? = nil) -> Text {
        let pieces = InlineMath.split(text)
        guard pieces.contains(where: { if case .math = $0 { true } else { false } }) else {
            return markdown(text, scale: scale, highlight: highlight)
        }
        return pieces.reduce(Text(verbatim: "")) { line, piece in
            switch piece {
            case .text(let text):
                return Text("\(line)\(markdown(text, scale: scale, highlight: highlight))")
            case .math(let latex):
                let size = Typography.proseSize * scale
                guard let image = MathRenderer.image(latex: latex, fontSize: size, inline: true, dark: dark) else {
                    return Text("\(line)\(Text(verbatim: "$\(latex)$"))")
                }
                let descent = MathRenderer.descent(latex: latex, fontSize: size, dark: dark)
                return Text("\(line)\(Text(Image(nsImage: image)).baselineOffset(-descent))")
            }
        }
    }

    private static func markdown(_ text: String, scale: CGFloat = 1, highlight: SpokenHighlight? = nil) -> Text {
        let options = AttributedString.MarkdownParsingOptions(interpretedSyntax: .inlineOnlyPreservingWhitespace)
        guard var attributed = try? AttributedString(markdown: text, options: options) else {
            return Text(verbatim: text)
        }
        for run in attributed.runs {
            if run.inlinePresentationIntent?.contains(.code) == true {
                attributed[run.range].font = Typography.inlineCode.font(scale: scale)
                attributed[run.range].backgroundColor = Palette.layer2
            }
            if run.link != nil { attributed[run.range].foregroundColor = Palette.copper }
        }
        highlight?.apply(to: &attributed)
        // Strong runs take the prose's strong weight at whatever size the text is set in.
        return attributed.runs.reduce(Text(verbatim: "")) { line, run in
            var piece = AttributedString(attributed[run.range])
            guard var intent = run.inlinePresentationIntent, intent.contains(.stronglyEmphasized) else {
                return Text("\(line)\(Text(piece))")
            }
            intent.remove(.stronglyEmphasized)
            piece.inlinePresentationIntent = intent
            return Text("\(line)\(Text(piece).fontWeight(Typography.strongWeight))")
        }
    }
}

/// One block of Markdown; equal blocks aren't drawn again. `edge`: the block is the end of text still arriving, and only
/// the words being written fade in (the paragraph's own, or a list's last item), never earlier items or a marker.
struct MarkdownBlockView: View, Equatable {
    let block: MarkdownBlock
    let style: MarkdownStyle
    var edge: MarkdownView.LiveEdge?
    var highlight: SpokenHighlight?
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.textScale) private var textScale
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    nonisolated static func == (lhs: MarkdownBlockView, rhs: MarkdownBlockView) -> Bool {
        lhs.block == rhs.block && lhs.style == rhs.style && lhs.edge == rhs.edge && lhs.highlight == rhs.highlight
    }

    var body: some View {
        switch block {
        case .heading(let level, let text):
            writing(inline(text).font(style.headingFont(level: level).font(scale: textScale)))
        case .paragraph(let text):
            writing(inline(text))
        case .bulletList(let items):
            list(items.map { ("•", $0) })
        case .numberedList(let start, let items):
            list(items.enumerated().map { ("\(start + $0.offset).", $0.element) })
        case .quote(let text):
            writing(inline(text))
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
        MarkdownView.inline(text, dark: colorScheme == .dark, scale: textScale, highlight: highlight)
    }

    /// Text being written: its newest words fade in. Text already written, and any text under Reduce Motion, as is.
    @ViewBuilder private func writing(_ text: Text, isWriting: Bool = true) -> some View {
        if isWriting, let edge, !edge.ages.isEmpty, !reduceMotion {
            text.textRenderer(RevealFade(ages: edge.ages))
        } else {
            text
        }
    }

    private func list(_ items: [(marker: String, text: String)]) -> some View {
        VStack(alignment: .leading, spacing: style.itemSpacing) {
            ForEach(Array(items.enumerated()), id: \.offset) { index, item in
                HStack(alignment: .firstTextBaseline, spacing: Spacing.medium) {
                    Text(item.marker).monospacedDigit().frame(minWidth: Layout.listMarker, alignment: .trailing)
                    writing(inline(item.text), isWriting: index == items.count - 1)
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
