import SwiftUI

/// A list page's columns: the name column takes the room left, then fact columns at their `Layout` widths; where the
/// name would get too narrow, the columns that may go do, in their turn.
public struct ListColumns: Sendable {
    /// A fact column: its title in the header, its width (nil shares the name's room), and where its facts sit
    /// (figures and times trail).
    public struct Column: Sendable, Identifiable {
        public let title: String
        public let width: CGFloat?
        public let alignment: Alignment
        /// Its turn to go in a narrow list, 1 first; nil always shows.
        let leaves: Int?

        public init(_ title: String, width: CGFloat?, alignment: Alignment = .leading, leaves: Int? = nil) {
            self.title = title
            self.width = width
            self.alignment = alignment
            self.leaves = leaves
        }

        /// The least room it needs.
        fileprivate var minWidth: CGFloat { width ?? Layout.listColumnFlexible }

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

    /// The columns that go, by title, in a list `width` wide.
    func hidden(in width: CGFloat) -> Set<String> {
        var shown = columns
        for next in columns.filter({ $0.leaves != nil }).sorted(by: { ($0.leaves ?? 0) < ($1.leaves ?? 0) }) {
            guard width > 0, room(for: shown) > width else { break }
            shown.removeAll { $0.id == next.id }
        }
        return Set(columns.map(\.id)).subtracting(shown.map(\.id))
    }

    /// What a row with `shown` needs, its name still readable.
    private func room(for shown: [Column]) -> CGFloat {
        let glyph = hasGlyph ? IconSize.rowGlyph + Spacing.medium : 0
        let facts = shown.reduce(0) { $0 + $1.minWidth + Spacing.medium }
        return 2 * Spacing.snug + glyph + Layout.listNameMin + facts
    }
}

extension EnvironmentValues {
    /// The columns a narrow list leaves out, by title; `ColumnList` measures them for its header and rows.
    @Entry var hiddenColumns: Set<String> = []
}

extension View {
    /// One column's cell: its own width, or its share of the name's room.
    @ViewBuilder fileprivate func columnFrame(_ column: ListColumns.Column) -> some View {
        if let width = column.width {
            frame(width: width, alignment: column.alignment)
        } else {
            frame(maxWidth: .infinity, alignment: column.alignment)
        }
    }
}

/// The columns' titles over a list page's rows, a hairline under them.
public struct ListColumnHeader: View {
    private let columns: ListColumns
    @Environment(\.hiddenColumns) private var hidden

    public init(_ columns: ListColumns) {
        self.columns = columns
    }

    public var body: some View {
        HStack(spacing: Spacing.medium) {
            if columns.hasGlyph { Color.clear.frame(width: IconSize.rowGlyph, height: .zero) }
            Text(columns.name).frame(maxWidth: .infinity, alignment: .leading)
            ForEach(columns.columns.filter { !hidden.contains($0.id) }) { column in
                Text(column.title).columnFrame(column)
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

/// A list row: its glyph, its name on one line (matched words strong), one view per column in `cells`, and its ⓘ.
public struct ColumnRow<Leading: View, Cells: View>: View {
    private let name: String
    private let ranges: [Range<Int>]
    private let columns: ListColumns
    private let isSelected: Bool
    private let details: RowDetails?
    private let leading: Leading
    private let cells: Cells
    @State private var isHovered = false
    @Environment(\.hiddenColumns) private var hidden

    /// `details`: what the row's ⓘ shows; nil for a row whose item opens elsewhere.
    public init(
        _ name: String, ranges: [Range<Int>] = [], columns: ListColumns, isSelected: Bool = false,
        details: RowDetails? = nil, @ViewBuilder leading: () -> Leading, @ViewBuilder cells: () -> Cells
    ) {
        self.name = name
        self.ranges = ranges
        self.columns = columns
        self.isSelected = isSelected
        self.details = details
        self.leading = leading()
        self.cells = cells()
    }

    public var body: some View {
        HStack(spacing: Spacing.medium) {
            if columns.hasGlyph { leading.frame(width: IconSize.rowGlyph) }
            HighlightedText(text: name, ranges: ranges)
                .font(Typography.body)
                .foregroundStyle(Palette.primaryText)
                .lineLimit(1)
                .truncationMode(.tail)
                .frame(maxWidth: .infinity, alignment: .leading)
            Group(subviews: cells) { subviews in
                ForEach(columns.columns.indices, id: \.self) { index in
                    let column = columns.columns[index]
                    if !hidden.contains(column.id) {
                        Group {
                            if index < subviews.count { subviews[index] } else { Color.clear.frame(height: .zero) }
                        }
                        .columnFrame(column)
                    }
                }
            }
            .font(Typography.figure)
            .foregroundStyle(Palette.secondaryText)
            .lineLimit(1)
            if let details { InfoButton(isVisible: isHovered || isSelected, details: details) }
        }
        .padding(.horizontal, Spacing.snug)
        .padding(.vertical, Spacing.small)
        .frame(minHeight: Control.medium)
        .background(
            isSelected ? Palette.pressed : isHovered ? Palette.fill : .clear, in: .rect(cornerRadius: Radius.small)
        )
        .contentShape(.rect)
        .onHover { isHovered = $0 }
        .motion(Motion.quick, value: isHovered)
    }
}

extension ColumnRow where Leading == EmptyView {
    /// A row with no glyph column.
    public init(
        _ name: String, ranges: [Range<Int>] = [], columns: ListColumns, isSelected: Bool = false,
        details: RowDetails? = nil, @ViewBuilder cells: () -> Cells
    ) {
        self.init(
            name, ranges: ranges, columns: columns, isSelected: isSelected, details: details,
            leading: { EmptyView() }, cells: cells)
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
