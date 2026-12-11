import SwiftUI

/// Every grid screen (Gallery; design-system §7): `ListPage`'s chrome and phases, its groups in the wide column.
public struct GridPage<Content: View>: View {
    private let count: String
    private let filters: [ListFilter]
    private let phase: ListPhase
    private let empty: ListNote
    private let noMatch: ListNote
    private let failure: String?
    private let paging: Paging?
    private let content: Content

    public init(
        count: String, filters: [ListFilter] = [], phase: ListPhase, empty: ListNote, noMatch: ListNote,
        failure: String? = nil, paging: Paging? = nil, @ViewBuilder content: () -> Content
    ) {
        self.count = count
        self.filters = filters
        self.phase = phase
        self.empty = empty
        self.noMatch = noMatch
        self.failure = failure
        self.paging = paging
        self.content = content()
    }

    public var body: some View {
        page.listChrome(count: count, filters: filters)
    }

    // The page or a note, one crossfade; the page's own placeholder-to-tiles swap is `DestinationPage`'s.
    private var page: some View {
        ZStack {
            switch phase.stage {
            case .empty: empty.frame(maxWidth: .infinity, maxHeight: .infinity).transition(.opacity)
            case .noMatch: noMatch.frame(maxWidth: .infinity, maxHeight: .infinity).transition(.opacity)
            case .loading, .content:
                DestinationPage(
                    width: .wide, failure: failure ?? failedMessage, isLoading: phase.stage == .loading,
                    placeholder: .tiles, paging: paging
                ) {
                    content
                    if phase == .loadingMore { TileGrid { PlaceholderTiles(count: Layout.placeholderMoreTiles) } }
                }
                .measuresWidthClass()
                .transition(.opacity)
            }
        }
        .motion(Motion.standard, value: phase.note)
    }

    private var failedMessage: String? {
        if case .failed(let message) = phase { message } else { nil }
    }
}

/// A group's tiles in rows: as many as fit at `Layout.tileMinWidth`, three a row when the width is compact.
public struct TileGrid<Content: View>: View {
    private let content: Content
    @Environment(\.widthClass) private var widthClass

    public init(@ViewBuilder content: () -> Content) {
        self.content = content()
    }

    public var body: some View {
        LazyVGrid(columns: columns, spacing: Spacing.small) { content }
    }

    private var columns: [GridItem] {
        guard widthClass == .regular else {
            return Array(
                repeating: GridItem(.flexible(), spacing: Spacing.small), count: Layout.tileCompactColumns)
        }
        return [GridItem(.adaptive(minimum: Layout.tileMinWidth), spacing: Spacing.small)]
    }
}

#Preview("Grid page", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    @Previewable @State var kind = "Images"
    Page(title: "Gallery") {
        GridPage(
            count: "9 images",
            filters: [ListFilter("Kind", selection: $kind, options: ["Images", "Audio"].map { ($0, $0) })],
            phase: .loaded, empty: ListNote("No images", systemImage: "photo.on.rectangle"),
            noMatch: ListNote("No images match", systemImage: "magnifyingglass")
        ) {
            PageGroup("Today") {
                TileGrid {
                    ForEach(0..<9, id: \.self) { index in
                        ImageTile(url: nil, label: "Image \(index)", isSelected: index == 2)
                    }
                }
            }
        }
    }
}

#Preview("Grid page, empty", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    Page(title: "Gallery") {
        GridPage(
            count: "", phase: .empty,
            empty: ListNote(
                "No images yet", systemImage: "photo.on.rectangle", message: "Images you make appear here."),
            noMatch: ListNote("No images match", systemImage: "magnifyingglass")
        ) {
            EmptyView()
        }
    }
}
