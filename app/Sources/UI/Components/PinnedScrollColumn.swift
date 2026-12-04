import SwiftUI

/// A column with a fixed top and bottom and everything between them scrolling: the sidebar's mark and Search above,
/// Settings below (docs/design-system.md §7). The middle fades at an edge only while content lies past it and never
/// scrolls under the fixed parts. With `paging`, the middle loads its next page as its end comes near, showing
/// placeholder rows while it loads.
public struct PinnedScrollColumn<Header: View, Content: View, Footer: View>: View {
    private let header: Header
    private let content: Content
    private let footer: Footer
    private let paging: Paging?

    public init(
        paging: Paging? = nil, @ViewBuilder header: () -> Header, @ViewBuilder content: () -> Content,
        @ViewBuilder footer: () -> Footer
    ) {
        self.header = header()
        self.content = content()
        self.footer = footer()
        self.paging = paging
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            header
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    content
                    if paging?.isLoading == true { PlaceholderRows() }
                }
            }
            .scrollIndicators(.never)
            .loadsMore(paging ?? Paging(hasMore: false, isLoading: false) {})
            .scrollEdgeFade()
            footer
        }
    }
}

extension PinnedScrollColumn where Footer == EmptyView {
    public init(
        paging: Paging? = nil, @ViewBuilder header: () -> Header, @ViewBuilder content: () -> Content
    ) {
        self.init(paging: paging, header: header, content: content) { EmptyView() }
    }
}

#Preview("Pinned scroll column", traits: .fixedLayout(width: Layout.sidebarIdeal, height: Layout.previewShort)) {
    PinnedScrollColumn {
        Row("Fixed at the top", systemImage: "pin")
    } content: {
        ForEach(1..<12) { Row("Scrolling row \($0)", systemImage: "bubble.left") }
    } footer: {
        Row("Fixed at the bottom", systemImage: "gearshape")
    }
    .padding(.horizontal, Spacing.small)
    .background(Palette.sidebar)
}
