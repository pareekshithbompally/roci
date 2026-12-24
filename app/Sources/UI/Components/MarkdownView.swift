import SwiftUI

/// Markdown drawn natively; while a reply streams, only the block that changed is drawn again.
public struct MarkdownView: View {
    private let blocks: [MarkdownBlock]
    private let style: MarkdownStyle
    /// The end of text still arriving: its newest words fade in (`RevealFade`), and it can be selected once done.
    private let edge: LiveEdge?
    /// What Read Aloud is saying now, lit where it is found.
    private let highlight: SpokenHighlight?
    /// Its headings are marked as `Outline.headings(of:anchor:)` names them, for a page's outline rail.
    private let anchor: String?

    /// The end of a reply streaming in: its newest characters' ages, newest first (`RevealFade`).
    public struct LiveEdge: Equatable, Sendable {
        public var ages: [Double]

        public init(ages: [Double]) {
            self.ages = ages
        }
    }

    public init(
        _ markdown: String, style: MarkdownStyle = .prose, highlight: SpokenHighlight? = nil, anchor: String? = nil
    ) {
        blocks = Self.blocks(of: markdown)
        self.style = style
        edge = nil
        self.highlight = highlight
        self.anchor = anchor
    }

    /// Text that grows at its end: its blocks parsed as they close, its newest words fading in (`edge`).
    public init(_ document: MarkdownDocument, style: MarkdownStyle = .prose, edge: LiveEdge?, anchor: String? = nil) {
        blocks = document.blocks
        self.style = style
        self.edge = edge
        highlight = nil
        self.anchor = anchor
    }

    /// `markdown`'s headings as this view marks them under `anchor`.
    public static func outline(of markdown: String, anchor: String) -> [Outline.Heading] {
        Outline.headings(of: blocks(of: markdown), anchor: anchor)
    }

    public var body: some View {
        let lit = highlight.flatMap { highlight in blocks.firstIndex { $0.holds(highlight.sentence) } }
        let headings = headingOrdinals
        let edges = edges
        return VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(blocks.enumerated()), id: \.offset) { index, block in
                MarkdownBlockView(
                    block: block, style: style, edge: edges?[index],
                    highlight: index == lit ? highlight : nil
                )
                .equatable()
                .outlineAnchor(anchor.flatMap { anchor in headings[index].map { Outline.id(anchor, $0) } })
                .padding(.top, spacing(before: index))
            }
        }
        .font(style.font)
        .lineSpacing(style.lineSpacing)
        .foregroundStyle(style.color)
        .modifier(SelectableText(isOn: edge == nil))
        // Its own full height, always: at the height from before a new line, the text is cut and the reply jumps.
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// Each block's share of the newest characters' ages, from the end back.
    private var edges: [LiveEdge]? {
        guard var ages = edge?.ages[...] else { return nil }
        var shares: [LiveEdge] = []
        for block in blocks.reversed() {
            let count = ages.isEmpty ? 0 : block.shownCount
            shares.append(LiveEdge(ages: Array(ages.prefix(count))))
            ages = ages.dropFirst(count)
        }
        return shares.reversed()
    }

    /// Each block's place among the headings, nil for other blocks.
    private var headingOrdinals: [Int?] {
        var next = 0
        return blocks.map { block in
            guard case .heading = block else { return nil }
            defer { next += 1 }
            return next
        }
    }

    /// Each text's blocks, parsed once: a view made again (its parent redrawn, a row scrolled back) reuses them.
    private static let parsed = NSCache<NSString, ParsedBlocks>()

    private final class ParsedBlocks {
        let blocks: [MarkdownBlock]
        init(_ blocks: [MarkdownBlock]) { self.blocks = blocks }
    }

    /// Parses `markdown` and colours its code ahead, so the view is complete from its first frame.
    public static func prepare(_ markdown: String) async {
        for case .code(let language, let code) in blocks(of: markdown) {
            _ = await CodeHighlighter.colored(code, language: language)
        }
    }

    private static func blocks(of markdown: String) -> [MarkdownBlock] {
        if let hit = parsed.object(forKey: markdown as NSString) { return hit.blocks }
        let blocks = MarkdownBlock.parse(markdown)
        parsed.setObject(ParsedBlocks(blocks), forKey: markdown as NSString)
        return blocks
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
}

/// Selection on or off: text that fades in is selectable only once it has settled.
private struct SelectableText: ViewModifier {
    let isOn: Bool

    func body(content: Content) -> some View {
        if isOn { content.textSelection(.enabled) } else { content }
    }
}

/// One block of Markdown; equal blocks aren't drawn again.
struct MarkdownBlockView: View, Equatable {
    let block: MarkdownBlock
    let style: MarkdownStyle
    var edge: MarkdownView.LiveEdge?
    var highlight: SpokenHighlight?
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.textAction) private var action

    nonisolated static func == (lhs: MarkdownBlockView, rhs: MarkdownBlockView) -> Bool {
        lhs.block == rhs.block && lhs.style == rhs.style && lhs.edge == rhs.edge && lhs.highlight == rhs.highlight
    }

    var body: some View {
        switch block {
        case .heading(let level, let text):
            let font = style.headingFont(level: level)
            settled(text, font: font) { writing(inline(text).font(font.font())) }
        case .paragraph(let text):
            settled(text) { writing(inline(text)) }
        case .bulletList(let items):
            list(items.map { ("•", $0) })
        case .numberedList(let start, let items):
            list(items.enumerated().map { ("\(start + $0.offset).", $0.element) })
        case .quote(let text):
            settled(text, color: Palette.secondaryText) { writing(inline(text)) }
                .foregroundStyle(Palette.secondaryText)
                .padding(.leading, Spacing.large)
                .overlay(alignment: .leading) {
                    Rectangle().fill(Palette.strongHairline).frame(width: Layout.quoteRule)
                }
        case .code(let language, let code):
            CodeBlockView(language: language, code: code, edge: live)
        case .math(let latex):
            MathBlockView(latex: latex)
        case .table(let header, let rows):
            MarkdownTableView(header: header, rows: rows, isLive: live != nil)
        case .rule:
            Divider().padding(.vertical, Spacing.large)
        }
    }

    private func inline(_ text: InlineMarkdown) -> Text {
        text.text(dark: colorScheme == .dark, highlight: highlight)
    }

    /// A line on the system text view where the page has a `textAction` and nothing in it moves; else as SwiftUI draws it.
    @ViewBuilder private func settled<Line: View>(
        _ text: InlineMarkdown, font: TextStyle? = nil, color: Color? = nil, @ViewBuilder line: () -> Line
    ) -> some View {
        if let action, edge == nil, highlight == nil,
            let words = ProseWords.markdown(
                text, style: font ?? style.font, color: color ?? style.color, lineSpacing: style.lineSpacing)
        {
            ProseText(words: words, action: action)
        } else {
            line()
        }
    }

    /// The edge to fade in with; none under Reduce Motion.
    private var live: MarkdownView.LiveEdge? { reduceMotion ? nil : edge }

    /// Text still arriving: its newest words fade in, `later` characters from the block's end. Text being read aloud:
    /// its sentence's wash. Other text, as is.
    @ViewBuilder private func writing(_ text: Text, later: Int = 0) -> some View {
        if let live {
            text.textRenderer(RevealFade(ages: Array(live.ages.dropFirst(later)), rises: true))
        } else if highlight != nil {
            text.textRenderer(HeardWash())
        } else {
            text
        }
    }

    private func list(_ items: [(marker: String, text: InlineMarkdown)]) -> some View {
        let later = later(than: items.map(\.text))
        return VStack(alignment: .leading, spacing: style.itemSpacing) {
            ForEach(Array(items.enumerated()), id: \.offset) { index, item in
                HStack(alignment: .firstTextBaseline, spacing: Spacing.medium) {
                    Text(item.marker).monospacedDigit().frame(minWidth: Layout.listMarker, alignment: .trailing)
                    settled(item.text) { writing(inline(item.text), later: later[index]) }
                }
            }
        }
    }
}

extension MarkdownBlockView {
    /// How many characters follow each item in its list; not worked out once nothing fades.
    private func later(than items: [InlineMarkdown]) -> [Int] {
        guard live?.ages.isEmpty == false else { return Array(repeating: 0, count: items.count) }
        var total = 0
        return items.reversed().map { item in
            defer { total += item.shown.count }
            return total
        }.reversed()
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
