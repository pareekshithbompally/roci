import SwiftUI

/// The one frame every sidebar screen sits in, inside `Page` (docs/design-system.md §7, Destinations): a centred column
/// at the chat's width (or the wide one, for grids), the section gap around it, groups the chat's turn gap apart with
/// their labels pinned while they scroll, the scroll's edges fading, and the screen's loading and failed states. A
/// screen supplies its groups and rows, nothing else.
/// A page's placeholder on its first load, in its own shape: rows (under a list's columns, if it has them) or tiles.
public enum PagePlaceholder {
    case rows(ListColumns?)
    case tiles
    /// A meeting's or chat's turns.
    case turns
}

public struct DestinationPage<Content: View>: View {
    private let width: PageWidth
    private let failure: String?
    private let isLoading: Bool
    private let placeholder: PagePlaceholder
    private let paging: Paging?
    private let outline: Outline
    private let content: Content
    @State private var position = ScrollPosition(idType: String.self)
    @Environment(\.widthClass) private var widthClass

    /// `failure` over the content, `placeholder` on a first load (docs/UI.md §6), `paging` pages, `outline` for the rail.
    public init(
        width: PageWidth = .reading, failure: String? = nil, isLoading: Bool = false,
        placeholder: PagePlaceholder = .rows(nil), paging: Paging? = nil, outline: Outline = Outline(),
        @ViewBuilder content: () -> Content
    ) {
        self.width = width
        self.failure = failure
        self.isLoading = isLoading
        self.placeholder = placeholder
        self.paging = paging
        self.outline = outline
        self.content = content()
    }

    private var maxWidth: CGFloat {
        switch width {
        case .reading: Layout.pageColumn
        case .wide: Layout.pageWideColumn
        case .full: .infinity
        }
    }

    public var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: Spacing.hairline, pinnedViews: .sectionHeaders) {
                if let failure { FailureNote(failure) }
                LoadingGate(isLoading: isLoading) { show in
                    if show == .placeholder { placeholderView } else { content }
                }
            }
            .frame(maxWidth: maxWidth, alignment: .leading)
            .padding(width == .full ? [.horizontal, .bottom] : .all, widthClass.gutter)
            .padding(.top, width == .full ? Spacing.small : .zero)
            .frame(maxWidth: .infinity)
        }
        .scrollPosition($position)
        .loadsMore(paging ?? Paging(hasMore: false, isLoading: false) {})
        .scrollEdgeFade()
        .outlineRail(outline, position: $position)
    }

    @ViewBuilder private var placeholderView: some View {
        switch placeholder {
        case .rows(let columns): PlaceholderRows(columns.map(PlaceholderShape.columns) ?? .row)
        case .tiles: TileGrid { PlaceholderTiles() }
        case .turns: PlaceholderRows(.turn)
        }
    }
}

/// A group on a destination page: its rows under its label (pinned while they scroll), the next group the chat's turn
/// gap below.
public struct PageGroup<Content: View>: View {
    private let title: String
    private let content: Content

    public init(_ title: String, @ViewBuilder content: () -> Content) {
        self.title = title
        self.content = content()
    }

    public var body: some View {
        Section {
            content
        } header: {
            PageSectionLabel(title)
        } footer: {
            Color.clear.frame(height: Layout.pageGroupGap)
        }
    }
}

/// A group's label on a destination page (a day, a kind): pinned at the top while its group scrolls, the page ground
/// behind it so rows pass under it.
public struct PageSectionLabel: View {
    private let title: String

    public init(_ title: String) {
        self.title = title
    }

    public var body: some View {
        Text(title)
            .font(Typography.captionStrong)
            .foregroundStyle(Palette.secondaryText)
            .textCase(.uppercase)
            .padding(.horizontal, Spacing.snug)
            .padding(.vertical, Spacing.xSmall)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Palette.page)
            .accessibilityAddTraits(.isHeader)
    }
}

#Preview("Destination page", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    let columns = ListColumns(
        name: "Words", columns: [.init("Time", width: Layout.listColumnRegular, alignment: .trailing)])
    Page(title: "Dictations") {
        DestinationPage {
            PageGroup("Today") {
                ColumnRow("Draft the Crestline update email with the new meter numbers.", columns: columns) {
                    Text("2:41 PM")
                }
                ColumnRow(
                    "Ask Priya whether the meter shipment can move to Thursday.", columns: columns, isSelected: true,
                    details: .preview
                ) {
                    Text("11:02 AM")
                }
            }
            PageGroup("Yesterday") {
                ColumnRow("Remind the team about the launch review on Friday.", columns: columns) { Text("6:15 PM") }
            }
        }
    }
}
