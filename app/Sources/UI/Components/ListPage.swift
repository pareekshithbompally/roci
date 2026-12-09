import SwiftUI

/// Every list screen (design-system §7): count as the window subtitle, filters in the toolbar, then a `ColumnList`.
public struct ListPage<Rows: View>: View {
    private let count: String
    private let filters: [ListFilter]
    private let list: ColumnList<Rows>

    public init(
        count: String, filters: [ListFilter] = [], columns: ListColumns?, phase: ListPhase, empty: ListNote,
        noMatch: ListNote, failure: String? = nil, paging: Paging? = nil, @ViewBuilder rows: () -> Rows
    ) {
        self.count = count
        self.filters = filters
        list = ColumnList(
            columns: columns, phase: phase, empty: empty, noMatch: noMatch, failure: failure, paging: paging,
            rows: rows)
    }

    public var body: some View {
        list.listChrome(count: count, filters: filters)
    }
}

extension View {
    /// A list or grid screen's chrome: its count as the window's subtitle, its filters as the toolbar's filter menu.
    public func listChrome(count: String, filters: [ListFilter]) -> some View {
        navigationSubtitle(count)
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
            columns: columns, phase: .loaded, empty: ListNote("Knowledge", systemImage: "books.vertical"),
            noMatch: ListNote("No files match", systemImage: "magnifyingglass")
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

#Preview("List page, empty", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    Page(title: "To-dos") {
        ListPage(
            count: "0 open · 0 done", columns: ListColumns(name: "To-do", columns: []), phase: .empty,
            empty: ListNote("No To-dos", systemImage: "checklist", message: "To-dos you add appear here."),
            noMatch: ListNote("No to-dos match", systemImage: "magnifyingglass")
        ) {
            EmptyView()
        }
    }
}
