import SwiftUI

/// The shape a page loads in.
public enum PagePlaceholder {
    case rows
    case tiles
    /// A meeting's or chat's turns.
    case turns
}

/// The one frame every sidebar screen sits in, inside `Page`.
public struct DestinationPage<Lead: View, Content: View>: View {
    private let width: PageWidth
    private let failure: String?
    private let isLoading: Bool
    private let placeholder: PagePlaceholder
    private let paging: Paging?
    private let outline: Outline
    private let place: PagePlace?
    private let newest: AnyHashable?
    private let lead: Lead
    private let content: Content
    @State private var position: ScrollPosition
    /// Where it opens.
    @State private var spot: PagePlace.Spot
    @Environment(\.widthClass) private var widthClass
    @Environment(\.pageLoadDelay) private var loadDelay

    /// `newest`: a live page opens at its end and keeps to it as that changes (`followsEnd`); `lead`: what stands over
    /// the rows, laid out whole.
    public init(
        width: PageWidth = .reading, failure: String? = nil, isLoading: Bool = false,
        placeholder: PagePlaceholder = .rows, paging: Paging? = nil, outline: Outline = Outline(),
        place: PagePlace? = nil, newest: AnyHashable? = nil, @ViewBuilder lead: () -> Lead,
        @ViewBuilder content: () -> Content
    ) {
        self.width = width
        self.failure = failure
        self.isLoading = isLoading
        self.placeholder = placeholder
        self.paging = paging
        self.outline = outline
        self.place = place
        self.newest = newest
        let spot = place?.spot ?? (newest == nil ? .top : .end)
        _spot = State(initialValue: spot)
        _position = State(initialValue: spot.position)
        self.lead = lead()
        self.content = content()
    }

    private var maxWidth: CGFloat {
        switch width {
        case .reading: Layout.pageColumn
        case .wide: Layout.pageWideColumn
        }
    }

    // One position, the page's own: a live page's follows the newest through it.
    public var body: some View {
        if let newest {
            scroll.followsEnd($position, newest: newest)
        } else {
            scroll.scrollPosition($position)
        }
    }

    private var scroll: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: .zero) {
                lead.leadsPlace()
                LazyVStack(alignment: .leading, spacing: Spacing.hairline, pinnedViews: .sectionHeaders) {
                    if let failure { FailureNote(failure) }
                    LoadingGate(isLoading: isLoading, delay: loadDelay) { show in
                        if show == .placeholder { placeholderView } else { content }
                    }
                }
                .scrollTargetLayout(isEnabled: place?.holdsRows == true)
            }
            .padding(.bottom, widthClass.gutter)
            .padding(.top, width == .wide ? Spacing.large : widthClass.gutter)
            .pageColumn(maxWidth, alignment: .leading)
        }
        .keepsPlace(place)
        // Again once the rows around it have their real heights, before anything is drawn.
        .onAppear { spot.scroll(&position) }
        .loadsMore(paging ?? Paging(hasMore: false, isLoading: false) {})
        .scrollEdgeFade()
        .outlineRail(outline, position: $position)
    }

    @ViewBuilder private var placeholderView: some View {
        switch placeholder {
        case .rows: PlaceholderRows(.item)
        case .tiles: TileGrid { PlaceholderTiles() }
        case .turns: PlaceholderRows(.turn)
        }
    }
}

extension DestinationPage where Lead == EmptyView {
    /// A page of rows alone.
    public init(
        width: PageWidth = .reading, failure: String? = nil, isLoading: Bool = false,
        placeholder: PagePlaceholder = .rows, paging: Paging? = nil, outline: Outline = Outline(),
        place: PagePlace? = nil, newest: AnyHashable? = nil, @ViewBuilder content: () -> Content
    ) {
        self.init(
            width: width, failure: failure, isLoading: isLoading,
            placeholder: placeholder, paging: paging, outline: outline, place: place, newest: newest,
            lead: { EmptyView() }, content: content)
    }
}

/// A group on a destination page: its rows under its heading, pinned while they scroll, a section's gap after them.
public struct PageGroup<Content: View>: View {
    private let title: String
    private let count: Int?
    private let content: Content

    /// `count`: only where the list holds the whole group; a list still reading on doesn't know it.
    public init(_ title: String, count: Int? = nil, @ViewBuilder content: () -> Content) {
        self.title = title
        self.count = count
        self.content = content()
    }

    public var body: some View {
        Section {
            content
        } header: {
            SectionHeading(title, count: count)
                .frame(maxWidth: .infinity, alignment: .leading)
                // As wide as the rows' grounds, so none shows beside it as they pass under.
                .background { Palette.page.padding(.horizontal, -Spacing.snug) }
        } footer: {
            // The list's own spacing stands on both sides of it.
            Color.clear.frame(height: Layout.sectionGap - 2 * Spacing.hairline)
        }
    }
}

#Preview("Destination page", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    Page(title: "Dictations") {
        DestinationPage(width: .wide) {
            PageGroup("Today", count: 2) {
                ItemRow(
                    "Draft the Crestline update email with the new meter numbers.", systemImage: "mic", when: "2:41 PM")
                ItemRow(
                    "Ask Priya whether the meter shipment can move to Thursday.", systemImage: "mic", when: "11:02 AM",
                    isSelected: true)
            }
            PageGroup("Yesterday", count: 1) {
                ItemRow("Remind the team about the launch review on Friday.", systemImage: "mic", when: "6:15 PM")
            }
        }
    }
}
