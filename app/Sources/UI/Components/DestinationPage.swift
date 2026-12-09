import SwiftUI

/// The one frame every sidebar screen sits in, inside `Page` (docs/design-system.md §7, Destinations): a centred column
/// at the chat's width (or the wide one, for grids), the section gap around it, groups the chat's turn gap apart with
/// their labels pinned while they scroll, the scroll's edges fading, and the screen's loading and failed states. A
/// screen supplies its groups and rows, nothing else.
public struct DestinationPage<Content: View>: View {
    public enum Width: Sendable {
        /// Text: lists, documents.
        case reading
        /// Grids: images, files.
        case wide
        /// A list page (`ListPage`): the whole width, under its header.
        case full
    }

    private let width: Width
    private let failure: String?
    private let isLoading: Bool
    private let paging: Paging?
    private let content: Content
    @Environment(\.widthClass) private var widthClass

    /// `failure`: the screen's last failed action, over its content; while `isLoading` the content waits as
    /// placeholder rows; `paging` loads the next page as the end comes near (`PhasedList` draws its rows).
    public init(
        width: Width = .reading, failure: String? = nil, isLoading: Bool = false, paging: Paging? = nil,
        @ViewBuilder content: () -> Content
    ) {
        self.width = width
        self.failure = failure
        self.isLoading = isLoading
        self.paging = paging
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
                if isLoading {
                    VStack(spacing: .zero) { PlaceholderRows() }
                } else {
                    content
                }
            }
            .frame(maxWidth: maxWidth, alignment: .leading)
            .padding(width == .full ? [.horizontal, .bottom] : .all, widthClass.gutter)
            .padding(.top, width == .full ? Spacing.small : .zero)
            .frame(maxWidth: .infinity)
        }
        .loadsMore(paging ?? Paging(hasMore: false, isLoading: false) {})
        .scrollEdgeFade(top: Layout.pageScrollFade, bottom: Layout.scrollFade)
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

/// A row on a destination page: a glyph, up to two lines of text, a facts line, a trailing figure, hover and selection.
public struct PageRow<Trailing: View, Expanded: View>: View {
    private let text: String
    private let ranges: [Range<Int>]
    private let glyph: Glyph?
    /// Facts under the text ("PDF · 12 pages").
    private let detail: String?
    private let isSelected: Bool
    private let isExpanded: Bool
    private let trailing: Trailing
    private let expanded: Expanded
    @State private var isHovered = false

    public init(
        _ text: String, ranges: [Range<Int>] = [], glyph: Glyph? = nil, detail: String? = nil, isSelected: Bool = false,
        isExpanded: Bool = false, @ViewBuilder trailing: () -> Trailing, @ViewBuilder expanded: () -> Expanded
    ) {
        self.text = text
        self.ranges = ranges
        self.glyph = glyph
        self.detail = detail
        self.isSelected = isSelected
        self.isExpanded = isExpanded
        self.trailing = trailing()
        self.expanded = expanded()
    }

    /// `ranges`: a search's matched words in `text` (`HighlightedText`).
    private var label: some View {
        HighlightedText(text: text, ranges: ranges)
            .font(Typography.body)
            .foregroundStyle(Palette.primaryText)
            .frame(maxWidth: .infinity, alignment: .leading)
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.medium) {
            HStack(alignment: .firstTextBaseline, spacing: Spacing.medium) {
                glyph?.view(style: .line, tint: Palette.tertiaryText)
                VStack(alignment: .leading, spacing: Spacing.xSmall) {
                    // Open, the whole text shows and can be selected.
                    if isExpanded {
                        label.lineLimit(nil).textSelection(.enabled)
                    } else {
                        label.lineLimit(2)
                    }
                    if let detail {
                        Text(detail).font(Typography.caption).foregroundStyle(Palette.tertiaryText).lineLimit(1)
                    }
                }
                trailing
                    .font(Typography.figure)
                    .foregroundStyle(Palette.tertiaryText)
            }
            if isExpanded { expanded }
        }
        .padding(.horizontal, Spacing.snug)
        .padding(.vertical, Spacing.small)
        .background(
            isSelected ? Palette.pressed : isHovered ? Palette.fill : .clear, in: .rect(cornerRadius: Radius.small)
        )
        .contentShape(.rect)
        .onHover { isHovered = $0 }
    }
}

extension PageRow where Expanded == EmptyView {
    public init(_ text: String, isSelected: Bool = false, @ViewBuilder trailing: () -> Trailing) {
        self.init(text, isSelected: isSelected, isExpanded: false, trailing: trailing) { EmptyView() }
    }
}

#Preview("Destination page", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    Page(title: "Dictations") {
        DestinationPage {
            PageGroup("Today") {
                PageRow("Draft the Crestline update email with the new meter numbers and the shipment date.") {
                    Text("2:41 PM")
                }
                PageRow(
                    "Ask Priya whether the meter shipment can move to Thursday, and if not, what it would take.",
                    isSelected: true, isExpanded: true
                ) {
                    Text("11:02 AM")
                } expanded: {
                    Text("Mon 7 Dec · 0:42 · Parakeet").font(Typography.callout).foregroundStyle(Palette.secondaryText)
                }
            }
            PageGroup("Yesterday") {
                PageRow("Remind the team about the launch review on Friday.") { Text("6:15 PM") }
            }
        }
    }
}
