import SwiftUI

/// Every list screen (design-system §7): a `ColumnList`; its count, filters and search are its surface's
/// (`pageSurface`).
public struct ListPage<Rows: View>: View {
    private let list: ColumnList<Rows>

    public init(
        columns: ListColumns?, phase: ListPhase, empty: ListNote, noMatch: ListNote, failure: String? = nil,
        paging: Paging? = nil, place: PagePlace? = nil, @ViewBuilder rows: () -> Rows
    ) {
        list = ColumnList(
            columns: columns, phase: phase, empty: empty, noMatch: noMatch, failure: failure, paging: paging,
            place: place, rows: rows)
    }

    public var body: some View { list }
}

#Preview("List page", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    let columns = ListColumns(
        name: "Name", hasGlyph: true,
        columns: [
            .init("Kind", width: Layout.listColumnWide),
            .init("Pages", width: Layout.listColumnNarrow, alignment: .trailing),
            .init("Added", width: Layout.listColumnWide),
        ])
    Page(title: "Knowledge") {
        ListPage(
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
        .pageSurface(PageSurface(subtitle: "3 files")) { _ in }
    }
}

#Preview("List page, empty", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    Page(title: "To-dos") {
        ListPage(
            columns: ListColumns(name: "To-do", columns: []), phase: .empty,
            empty: ListNote("No To-dos", systemImage: "checklist", message: "To-dos you add appear here."),
            noMatch: ListNote("No to-dos match", systemImage: "magnifyingglass")
        ) {
            EmptyView()
        }
    }
}
