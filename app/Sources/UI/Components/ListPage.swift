import SwiftUI

/// The one layout of every list screen (docs/plans/knowledge-dictations-ui.md): full width at the page's margins, a
/// header line (the count, the main action, a ⋯ menu of filters), the columns' titles, then the rows in day groups in
/// `DestinationPage`'s scroll, loading and failure states. Search stays the toolbar's `.searchable`.
public struct ListPage<Content: View>: View {
    private let count: String
    private let action: PageAction?
    private let filters: [ListFilter]
    private let columns: ListColumns
    private let failure: String?
    private let isLoading: Bool
    private let paging: Paging?
    private let content: Content
    @State private var widthClass = WidthClass.regular

    public init(
        count: String, action: PageAction? = nil, filters: [ListFilter] = [], columns: ListColumns,
        failure: String? = nil, isLoading: Bool = false, paging: Paging? = nil, @ViewBuilder content: () -> Content
    ) {
        self.count = count
        self.action = action
        self.filters = filters
        self.columns = columns
        self.failure = failure
        self.isLoading = isLoading
        self.paging = paging
        self.content = content()
    }

    public var body: some View {
        VStack(spacing: .zero) {
            VStack(spacing: Spacing.xSmall) {
                ListPageHeader(count: count, action: action, filters: filters)
                ListColumnHeader(columns)
            }
            .padding(.horizontal, widthClass.gutter)
            .padding(.top, Spacing.large)
            DestinationPage(width: .full, failure: failure, isLoading: isLoading, paging: paging) { content }
        }
        .measuresWidthClass($widthClass)
    }
}

/// A list page's header line: the count, then the main action, then a native ⋯ menu holding the filters.
public struct ListPageHeader: View {
    private let count: String
    private let action: PageAction?
    private let filters: [ListFilter]

    public init(count: String, action: PageAction? = nil, filters: [ListFilter] = []) {
        self.count = count
        self.action = action
        self.filters = filters
    }

    public var body: some View {
        HStack(spacing: Spacing.small) {
            Text(count)
                .font(Typography.callout)
                .foregroundStyle(Palette.secondaryText)
                .frame(maxWidth: .infinity, alignment: .leading)
            if let action {
                Button(action: action.action) { action.label }
                    .buttonStyle(.borderedProminent)
            }
            if !filters.isEmpty {
                Menu {
                    ForEach(filters) { filter in
                        Picker(filter.title, selection: filter.selection) {
                            ForEach(filter.options, id: \.value) { option in
                                Text(option.title).tag(option.value)
                            }
                        }
                        .pickerStyle(.inline)
                    }
                } label: {
                    Label(filters.map(\.title).joined(separator: MenuOption.factSeparator), systemImage: "ellipsis")
                        .labelStyle(.iconOnly)
                }
                .menuStyle(.button)
                .menuIndicator(.hidden)
                .buttonStyle(.bordered)
                .buttonBorderShape(.circle)
                .fixedSize()
                .help(filters.map(\.title).joined(separator: MenuOption.factSeparator))
                .accessibilityLabel(filters.map(\.title).joined(separator: MenuOption.factSeparator))
            }
        }
        .frame(minHeight: Control.small)
    }
}

/// One filter in a list page's ⋯ menu: its title and its options, one of them chosen.
public struct ListFilter: Identifiable {
    public let title: String
    let options: [(value: AnyHashable, title: String)]
    let selection: Binding<AnyHashable>

    public init<Value: Hashable>(_ title: String, selection: Binding<Value>, options: [(Value, String)]) {
        self.title = title
        self.options = options.map { (AnyHashable($0.0), $0.1) }
        self.selection = Binding(
            get: { AnyHashable(selection.wrappedValue) },
            set: { if let value = $0.base as? Value { selection.wrappedValue = value } })
    }

    public var id: String { title }
}

#Preview("List page", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    @Previewable @State var scope = "All"
    let columns = ListColumns(
        name: "Name", hasGlyph: true,
        columns: [
            .init("Kind", width: Layout.listColumnWide),
            .init("Pages", width: Layout.listColumnNarrow, alignment: .trailing),
            .init("Added", width: Layout.listColumnWide),
        ])
    Page(title: "Knowledge") {
        ListPage(
            count: "3 files", action: PageAction("Add files", systemImage: "plus") {},
            filters: [ListFilter("Show", selection: $scope, options: ["All", "Documents", "Notes"].map { ($0, $0) })],
            columns: columns
        ) {
            PageGroup("Saturday, 28 November") {
                ForEach(["8.2 Sound to numbers.md", "Q3 plan.pdf", "pricing.csv"], id: \.self) { name in
                    ColumnRow(name, columns: columns, isSelected: name == "Q3 plan.pdf") {
                        FileTypeIcon(name: name)
                    } cells: {
                        Text("Document")
                        Text("1")
                        Text("28 Nov, 14:02")
                    }
                }
            }
        }
    }
}
