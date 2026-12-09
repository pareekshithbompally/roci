import SwiftUI

/// Every list screen (design-system §7): count as the window subtitle, filters in the toolbar, then columns and rows.
public struct ListPage<Content: View>: View {
    private let count: String
    private let filters: [ListFilter]
    private let columns: ListColumns
    private let failure: String?
    private let isLoading: Bool
    private let paging: Paging?
    private let content: Content
    @State private var widthClass = WidthClass.regular

    public init(
        count: String, filters: [ListFilter] = [], columns: ListColumns, failure: String? = nil,
        isLoading: Bool = false, paging: Paging? = nil, @ViewBuilder content: () -> Content
    ) {
        self.count = count
        self.filters = filters
        self.columns = columns
        self.failure = failure
        self.isLoading = isLoading
        self.paging = paging
        self.content = content()
    }

    public var body: some View {
        VStack(spacing: .zero) {
            ListColumnHeader(columns)
                .padding(.horizontal, widthClass.gutter)
                .padding(.top, Spacing.small)
            DestinationPage(width: .full, failure: failure, isLoading: isLoading, paging: paging) { content }
        }
        .measuresWidthClass($widthClass)
        .navigationSubtitle(count)
        .toolbar {
            if !filters.isEmpty {
                ToolbarItem { ListFilterMenu(filters) }
            }
        }
    }
}

/// A list page's filters as the toolbar's filter menu, as Mail and Finder show theirs.
public struct ListFilterMenu: View {
    private let filters: [ListFilter]

    public init(_ filters: [ListFilter]) {
        self.filters = filters
    }

    public var body: some View {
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
            Label(title, systemImage: "line.3.horizontal.decrease")
        }
        .help(title)
    }

    private var title: String { filters.map(\.title).joined(separator: MenuOption.factSeparator) }
}

/// One filter in a list page's filter menu: its title and its options, one of them chosen.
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
            count: "3 files",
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
