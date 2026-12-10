import AppKit
import SwiftUI

/// A Markdown table as a grid, with copy as Markdown or tab-separated values.
struct MarkdownTableView: View {
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.textScale) private var textScale
    let header: [InlineMarkdown]
    let rows: [[InlineMarkdown]]

    var body: some View {
        VStack(alignment: .leading, spacing: Spacing.xSmall) {
            ScrollView(.horizontal) {
                Grid(alignment: .leading, horizontalSpacing: Spacing.large, verticalSpacing: Spacing.small) {
                    GridRow {
                        ForEach(Array(header.enumerated()), id: \.offset) { _, cell in
                            cell.text(dark: colorScheme == .dark, scale: textScale, highlight: nil).font(
                                Typography.proseStrong)
                        }
                    }
                    Divider()
                    ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                        GridRow {
                            ForEach(Array(row.enumerated()), id: \.offset) { _, cell in
                                cell.text(dark: colorScheme == .dark, scale: textScale, highlight: nil)
                            }
                        }
                    }
                }
                .padding(Spacing.medium)
            }
            .background(Palette.fill, in: .rect(cornerRadius: Radius.medium))
            .contextMenu {
                Button("Copy as Markdown") { copy(markdown) }
                Button("Copy as TSV") { copy(separated(by: "\t")) }
                Button("Copy as CSV") { copy(separated(by: ",")) }
            }
        }
    }

    private var markdown: String {
        let line = { (cells: [String]) in "| " + cells.joined(separator: " | ") + " |" }
        let header = header.map(\.source)
        let rows = rows.map { $0.map(\.source) }
        return ([line(header), line(header.map { _ in "---" })] + rows.map(line)).joined(separator: "\n")
    }

    private func separated(by separator: String) -> String {
        ([header] + rows).map { row in
            row.map(\.source).map { cell in
                separator == "," && (cell.contains(",") || cell.contains("\""))
                    ? "\"" + cell.replacingOccurrences(of: "\"", with: "\"\"") + "\"" : cell
            }.joined(separator: separator)
        }.joined(separator: "\n")
    }

    private func copy(_ text: String) {
        Clipboard.copy(text)
    }
}

#Preview("Table") {
    MarkdownTableView(header: ["Name", "Role"], rows: [["Sam", "Docs"], ["Alex", "Launch"]])
        .frame(width: Layout.chatColumn)
        .padding(Spacing.large)
        .background(Palette.page)
}
