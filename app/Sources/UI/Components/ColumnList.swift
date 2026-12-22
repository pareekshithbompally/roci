import SwiftUI

/// Rows under their columns' titles in every state (design-system §7); empty or no match is the centred empty view.
public struct ColumnList<Rows: View>: View {
    /// Its columns' titles; nil for rows that carry their own facts (recordings): no titles over them.
    private let columns: ListColumns?
    private let width: PageWidth
    private let phase: ListPhase
    private let empty: ListNote
    private let noMatch: ListNote
    private let failure: String?
    private let paging: Paging?
    private let place: PagePlace?
    private let rows: Rows
    @State private var widthClass = WidthClass.regular
    /// The columns a list this narrow leaves out.
    @State private var hidden: Set<String> = []

    /// `width`: the whole page (list screen) or the page column (item page); `failure` over the rows; `paging` pages.
    public init(
        columns: ListColumns?, width: PageWidth = .full, phase: ListPhase, empty: ListNote,
        noMatch: ListNote, failure: String? = nil, paging: Paging? = nil, place: PagePlace? = nil,
        @ViewBuilder rows: () -> Rows
    ) {
        self.columns = columns
        self.width = width
        self.phase = phase
        self.empty = empty
        self.noMatch = noMatch
        self.failure = failure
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
                VStack(spacing: .zero) {
                    header
                    DestinationPage(
                        width: width, isUnderHeader: columns != nil, failure: failure ?? failedMessage,
                        isLoading: phase.stage == .loading,
                        placeholder: .rows(columns), paging: paging, place: place
                    ) {
                        rows
                        if phase == .loadingMore {
                            PlaceholderRows(
                                columns.map(PlaceholderShape.columns) ?? .row, count: Layout.placeholderMoreRows)
                        }
                    }
                }
                .measuresWidthClass($widthClass)
                .onGeometryChange(for: Set<String>.self) { [columns, widthClass] in
                    columns?.hidden(in: $0.size.width - 2 * widthClass.gutter) ?? []
                } action: {
                    hidden = $0
                }
                .environment(\.hiddenColumns, hidden)
                .transition(.opacity)
            }
        }
        .motion(Motion.standard, value: phase.note)
    }

    /// The columns' titles: across the page, or in the page column.
    @ViewBuilder private var header: some View {
        if let columns, width == .full {
            ListColumnHeader(columns).padding(.horizontal, widthClass.gutter).padding(.top, Spacing.large)
        } else if let columns {
            ListColumnHeader(columns).pageColumn().padding(.top, Spacing.large)
        }
    }

    private var failedMessage: String? {
        if case .failed(let message) = phase { message } else { nil }
    }
}

#Preview("Column list", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    let columns = ListColumns(name: "To-do", hasGlyph: true, columns: [.init("Due", width: Layout.listColumnWide)])
    HStack(spacing: .zero) {
        ColumnList(
            columns: columns, width: .reading, phase: .loaded, empty: ListNote("No To-dos", systemImage: "checklist"),
            noMatch: ListNote("No to-dos match", systemImage: "magnifyingglass")
        ) {
            PageGroup("Today") {
                ColumnRow("Send the deck", columns: columns) {
                    CheckCircle(isOn: false, label: "Done") {}
                } cells: {
                    Text("Today")
                }
            }
        }
        Divider()
        ColumnList(
            columns: columns, phase: .empty,
            empty: ListNote("No To-dos", systemImage: "checklist", message: "To-dos you add appear here."),
            noMatch: ListNote("No to-dos match", systemImage: "magnifyingglass")
        ) { EmptyView() }
    }
    .background(Palette.page)
}
