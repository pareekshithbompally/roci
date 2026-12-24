import SwiftUI

/// Every list's body, a list or grid screen's or an item page's tab: its rows or tiles in the page's column, or its note, centred; its
/// count, filters and search are its surface's.
public struct ListPage<Rows: View>: View {
    private let width: PageWidth
    private let phase: ListPhase
    private let empty: ListNote
    private let noMatch: ListNote
    private let failure: String?
    private let placeholder: PagePlaceholder
    private let paging: Paging?
    private let place: PagePlace?
    private let rows: Rows

    /// `width`: `.reading` inside an item page; `failure` over the rows; `placeholder`: `.tiles` for a grid; `paging` reads on at the end.
    public init(
        width: PageWidth = .wide, phase: ListPhase, empty: ListNote, noMatch: ListNote, failure: String? = nil,
        placeholder: PagePlaceholder = .rows, paging: Paging? = nil, place: PagePlace? = nil,
        @ViewBuilder rows: () -> Rows
    ) {
        self.width = width
        self.phase = phase
        self.empty = empty
        self.noMatch = noMatch
        self.failure = failure
        self.placeholder = placeholder
        self.paging = paging
        self.place = place
        self.rows = rows()
    }

    // The page or a note, one crossfade; the page's own placeholder-to-rows swap is `DestinationPage`'s.
    public var body: some View {
        ZStack {
            switch phase.stage {
            case .empty: empty.frame(maxWidth: .infinity, maxHeight: .infinity).transition(.opacity)
            case .noMatch: noMatch.frame(maxWidth: .infinity, maxHeight: .infinity).transition(.opacity)
            case .loading, .content:
                DestinationPage(
                    width: width, failure: failure ?? failedMessage, isLoading: phase.stage == .loading,
                    placeholder: placeholder, paging: paging, place: place
                ) {
                    rows
                    if phase == .loadingMore { more }
                }
                .measuresWidthClass()
                .transition(.opacity)
            }
        }
        .motion(Motion.standard, value: phase.note)
    }

    /// The next page's stand-ins, in the page's own shape.
    @ViewBuilder private var more: some View {
        switch placeholder {
        case .tiles: TileGrid { PlaceholderTiles(count: Layout.placeholderMoreTiles) }
        case .rows, .turns: PlaceholderRows(.item, count: Layout.placeholderMoreRows)
        }
    }

    private var failedMessage: String? {
        if case .failed(let message) = phase { message } else { nil }
    }
}

#Preview("List page", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    Page(title: "Knowledge") {
        ListPage(
            phase: .loaded, empty: ListNote("Knowledge", systemImage: "books.vertical"),
            noMatch: ListNote("No files match", systemImage: "magnifyingglass")
        ) {
            PageGroup("Saturday, 28 November") {
                ForEach(["8.2 Sound to numbers.md", "Q3 plan.pdf", "pricing.csv"], id: \.self) { name in
                    ItemRow(name, context: "Document", when: "2:02 PM", isSelected: name == "Q3 plan.pdf") {
                        FileTypeIcon(name: name)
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
            phase: .empty,
            empty: ListNote("No To-dos", systemImage: "checklist", message: "To-dos you add appear here."),
            noMatch: ListNote("No to-dos match", systemImage: "magnifyingglass")
        ) {
            EmptyView()
        }
    }
}
