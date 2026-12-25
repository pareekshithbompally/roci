import AppKit
import SwiftUI

/// A Markdown table: columns set once, held still as rows arrive; too wide, it widens into the page, then scrolls.
struct MarkdownTableView: View {
    let header: [InlineMarkdown]
    let rows: [[InlineMarkdown]]
    var style = MarkdownStyle.prose
    /// Still arriving: a new row fades in.
    var isLive = false
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        let columns = TableColumns(header: header, first: rows.first ?? [])
        // Settled from the width it is given, in one pass: it fills its place, or scrolls when its columns can't fit.
        ViewThatFits(in: .horizontal) {
            table(columns, isScrolling: false)
            ScrollView(.horizontal) {
                table(columns, isScrolling: true).frame(width: columns.total)
            }
        }
        .clipShape(.rect(cornerRadius: Radius.block))
        .overlay { RoundedRectangle(cornerRadius: Radius.block).strokeBorder(Palette.hairline) }
        .contextMenu {
            Button("Copy as Markdown") { copy(markdown) }
            Button("Copy as TSV") { copy(separated(by: "\t")) }
            Button("Copy as CSV") { copy(separated(by: ",")) }
        }
        .pageOutset(wanting: columns.total)
    }

    private func table(_ columns: TableColumns, isScrolling: Bool) -> some View {
        VStack(alignment: .leading, spacing: .zero) {
            row(
                header, font: Typography.proseStrong, columns: columns, ground: Palette.layer2, isPinned: isScrolling)
            ForEach(Array(rows.enumerated()), id: \.offset) { index, cells in
                row(
                    cells, font: style.font, columns: columns,
                    ground: index.isMultiple(of: 2) ? Palette.page : Palette.raised,
                    isPinned: isScrolling
                )
                .transition(.opacity)
            }
        }
        .motion(Motion.standard, value: isLive ? rows.count : 0)
    }

    private func row(
        _ cells: [InlineMarkdown], font: TextStyle, columns: TableColumns, ground: Color, isPinned: Bool
    ) -> some View {
        TableRowLayout(columns: columns) {
            ForEach(header.indices, id: \.self) { index in
                let cell = cell(index < cells.count ? cells[index] : "", font: font)
                if index == 0, isPinned {
                    // Held at the leading edge, over the columns passing under it.
                    cell.background(ground)
                        .visualEffect { content, proxy in
                            content.offset(x: max(0, -proxy.frame(in: .scrollView(axis: .horizontal)).minX))
                        }
                        .zIndex(1)
                } else {
                    cell
                }
            }
        }
        .background(ground)
    }

    private func cell(_ text: InlineMarkdown, font: TextStyle) -> some View {
        ProseLine(text: text, style: font, color: style.color, lineSpacing: style.lineSpacing, isStill: !isLive) {
            text.text(dark: colorScheme == .dark, highlight: nil).font(font)
        }
        // A right-click in a table copies the table: a page's action stays with its prose.
        .environment(\.textAction, nil)
        .padding(.horizontal, Spacing.medium)
        .padding(.vertical, Spacing.small)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    private var markdown: String {
        let line = { (cells: [String]) in
            "| " + cells.map { $0.replacingOccurrences(of: "|", with: "\\|") }.joined(separator: " | ") + " |"
        }
        let header = header.map { copied($0) }
        let rows = rows.map { row in row.map { copied($0) } }
        return ([line(header), line(header.map { _ in "---" })] + rows.map(line)).joined(separator: "\n")
    }

    private func separated(by separator: String) -> String {
        ([header] + rows).map { row in
            row.map { copied($0) }.map { cell in
                separator == "," && (cell.contains(",") || cell.contains("\""))
                    ? "\"" + cell.replacingOccurrences(of: "\"", with: "\"\"") + "\"" : cell
            }.joined(separator: separator)
        }.joined(separator: "\n")
    }

    /// A cell as it is copied: its links to passages open only here.
    private func copied(_ cell: InlineMarkdown) -> String { PassageLink.strip(cell.source) }

    private func copy(_ text: String) {
        Clipboard.copy(text)
    }
}

/// A table's columns, sized once from its header and first row alone.
private struct TableColumns {
    private let least: CGFloat
    private let wanted: [CGFloat]
    /// Its columns at their own widths, together; and the least they can narrow to.
    var total: CGFloat { wanted.reduce(0, +) }
    var floor: CGFloat { least * CGFloat(wanted.count) }

    init(header: [InlineMarkdown], first: [InlineMarkdown]) {
        let least = Layout.tableColumnMin
        self.least = least
        wanted = header.indices.map { index in
            let longest = max(header[index].shown.count, index < first.count ? first[index].shown.count : 0)
            let text = CGFloat(longest) * Layout.tableCharacterWidth + Spacing.medium * 2
            return min(max(text, least), Layout.tableColumnMax)
        }
    }

    /// They stretch to fill `width`, or narrow to fit it, down to the least a column reads at.
    func widths(filling width: CGFloat) -> [CGFloat] {
        if total <= width { return wanted.map { $0 * width / total } }
        guard floor < width else { return wanted.map { _ in least } }
        return wanted.map { least + ($0 - least) * (width - floor) / (total - floor) }
    }
}

/// A row's cells side by side, each at its column's width for the row's own, all as tall as the tallest.
private struct TableRowLayout: SwiftUI.Layout {
    let columns: TableColumns

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let widths = columns.widths(filling: proposal.width ?? columns.floor)
        let height = zip(subviews, widths).map { cell, width in
            cell.sizeThatFits(ProposedViewSize(width: width, height: nil)).height
        }
        return CGSize(width: widths.reduce(0, +), height: height.max() ?? 0)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var x = bounds.minX
        for (cell, width) in zip(subviews, columns.widths(filling: bounds.width)) {
            cell.place(
                at: CGPoint(x: x, y: bounds.minY), proposal: ProposedViewSize(width: width, height: bounds.height))
            x += width
        }
    }
}

#Preview("Table", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewTall)) {
    VStack(spacing: Spacing.large) {
        MarkdownTableView(
            header: ["Factor", "What sources report"],
            rows: [
                ["**Large cash burn**", "Projected burn is higher than last year's, and most of it goes on compute."],
                ["**Funding**", "A new round closed in March."], ["**Revenue**", "Below the internal target."],
            ])
        MarkdownTableView(
            header: ["Method", "Best for", "Efficiency", "Drawback", "Lifespan", "Cost", "Notes"],
            rows: [["Battery", "Backup", "90%", "Price", "10 years", "High", "Common"]])
    }
    .frame(width: Layout.chatColumn)
    .padding(Spacing.large)
    .background(Palette.page)
}
