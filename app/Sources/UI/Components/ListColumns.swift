import SwiftUI

/// A list page's columns (`ListPage`): the name column, which takes the room left, after an optional glyph column,
/// then fact columns at their `Layout` widths, aligned through every row and the header line.
public struct ListColumns: Sendable {
    /// A fact column: its title in the header, its width, and where its facts sit (figures and times trail).
    public struct Column: Sendable, Identifiable {
        public let title: String
        public let width: CGFloat
        public let alignment: Alignment

        public init(_ title: String, width: CGFloat, alignment: Alignment = .leading) {
            self.title = title
            self.width = width
            self.alignment = alignment
        }

        public var id: String { title }
    }

    public let name: String
    public let hasGlyph: Bool
    public let columns: [Column]

    public init(name: String, hasGlyph: Bool = false, columns: [Column]) {
        self.name = name
        self.hasGlyph = hasGlyph
        self.columns = columns
    }
}

/// The columns' titles over a list page's rows, a hairline under them.
public struct ListColumnHeader: View {
    private let columns: ListColumns

    public init(_ columns: ListColumns) {
        self.columns = columns
    }

    public var body: some View {
        HStack(spacing: Spacing.medium) {
            if columns.hasGlyph { Color.clear.frame(width: IconSize.rowGlyph, height: .zero) }
            Text(columns.name).frame(maxWidth: .infinity, alignment: .leading)
            ForEach(columns.columns) { column in
                Text(column.title).frame(width: column.width, alignment: column.alignment)
            }
        }
        .font(Typography.caption)
        .foregroundStyle(Palette.secondaryText)
        .lineLimit(1)
        .padding(.horizontal, Spacing.snug)
        .padding(.vertical, Spacing.compact)
        .overlay(alignment: .bottom) { Divider() }
        .accessibilityHidden(true)
    }
}

/// A row on a list page: its glyph, its name on one line (a search's matched words strong), and one view per fact
/// column in `cells`, in order; a row that opens in place shows its whole name and `expanded` (its actions) under it.
public struct ColumnRow<Leading: View, Cells: View, Expanded: View>: View {
    private let name: String
    private let ranges: [Range<Int>]
    private let columns: ListColumns
    private let isSelected: Bool
    private let isExpanded: Bool
    private let leading: Leading
    private let cells: Cells
    private let expanded: Expanded
    @State private var isHovered = false

    public init(
        _ name: String, ranges: [Range<Int>] = [], columns: ListColumns, isSelected: Bool = false,
        isExpanded: Bool = false, @ViewBuilder leading: () -> Leading, @ViewBuilder cells: () -> Cells,
        @ViewBuilder expanded: () -> Expanded
    ) {
        self.name = name
        self.ranges = ranges
        self.columns = columns
        self.isSelected = isSelected
        self.isExpanded = isExpanded
        self.leading = leading()
        self.cells = cells()
        self.expanded = expanded()
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.small) {
            HStack(spacing: Spacing.medium) {
                if columns.hasGlyph { leading.frame(width: IconSize.rowGlyph) }
                // Open, the name shows whole in place; closed, it keeps to one line.
                HighlightedText(text: name, ranges: ranges)
                    .font(Typography.body)
                    .foregroundStyle(Palette.primaryText)
                    .lineLimit(isExpanded ? nil : 1)
                    .truncationMode(.tail)
                    .frame(maxWidth: .infinity, alignment: .leading)
                Group(subviews: cells) { subviews in
                    ForEach(columns.columns.indices, id: \.self) { index in
                        let column = columns.columns[index]
                        Group {
                            if index < subviews.count { subviews[index] } else { Color.clear.frame(height: .zero) }
                        }
                        .frame(width: column.width, alignment: column.alignment)
                    }
                }
                .font(Typography.figure)
                .foregroundStyle(Palette.secondaryText)
                .lineLimit(1)
            }
            if isExpanded { expanded.frame(maxWidth: .infinity, alignment: .trailing) }
        }
        .padding(.horizontal, Spacing.snug)
        .padding(.vertical, Spacing.small)
        .frame(minHeight: Control.medium)
        .background(
            isSelected ? Palette.pressed : isHovered ? Palette.fill : .clear, in: .rect(cornerRadius: Radius.small)
        )
        .contentShape(.rect)
        .onHover { isHovered = $0 }
    }
}

extension ColumnRow where Expanded == EmptyView {
    public init(
        _ name: String, ranges: [Range<Int>] = [], columns: ListColumns, isSelected: Bool = false,
        @ViewBuilder leading: () -> Leading, @ViewBuilder cells: () -> Cells
    ) {
        self.init(
            name, ranges: ranges, columns: columns, isSelected: isSelected, leading: leading, cells: cells
        ) { EmptyView() }
    }
}

extension ColumnRow where Leading == EmptyView {
    /// A row with no glyph column.
    public init(
        _ name: String, ranges: [Range<Int>] = [], columns: ListColumns, isSelected: Bool = false,
        isExpanded: Bool = false, @ViewBuilder cells: () -> Cells, @ViewBuilder expanded: () -> Expanded
    ) {
        self.init(
            name, ranges: ranges, columns: columns, isSelected: isSelected, isExpanded: isExpanded,
            leading: { EmptyView() }, cells: cells, expanded: expanded)
    }
}

#Preview("Column rows", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewShort)) {
    let files = ListColumns(
        name: "Name", hasGlyph: true,
        columns: [
            .init("Kind", width: Layout.listColumnWide),
            .init("Pages", width: Layout.listColumnNarrow, alignment: .trailing),
            .init("Added", width: Layout.listColumnWide), .init("State", width: Layout.listColumnRegular),
        ])
    VStack(spacing: .zero) {
        ListColumnHeader(files)
        ColumnRow("8.2 Sound to numbers.md", columns: files, isSelected: true) {
            FileTypeIcon(name: "8.2 Sound to numbers.md")
        } cells: {
            Text("Markdown")
            Text("1")
            Text("28 Nov, 14:02")
        }
        ColumnRow("Q3 plan.pdf", columns: files) {
            FileTypeIcon(name: "Q3 plan.pdf")
        } cells: {
            Text("PDF document")
            Text("12")
            Text("28 Nov, 13:40")
            StatusBadge("Indexing", tone: .active)
        }
    }
    .padding(Layout.sectionGap)
    .frame(maxHeight: .infinity, alignment: .top)
    .background(Palette.page)
}
