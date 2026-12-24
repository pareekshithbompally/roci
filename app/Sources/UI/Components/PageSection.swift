import SwiftUI

/// A section of a page of sections (a person, the Overview): its heading and count, its rows flush, then what ends it.
public struct PageSection<Rows: View, Footer: View>: View {
    private let title: String
    private let count: Int?
    private let anchor: String?
    private let rows: Rows
    private let footer: Footer

    /// `anchor`: its heading's place for the page's outline rail; `footer`: what follows the rows, such as a link to all of them or a note that only some are shown.
    public init(
        _ title: String, count: Int? = nil, anchor: String? = nil, @ViewBuilder rows: () -> Rows,
        @ViewBuilder footer: () -> Footer
    ) {
        self.title = title
        self.count = count
        self.anchor = anchor
        self.rows = rows()
        self.footer = footer()
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.hairline) {
            SectionHeading(title, count: count, anchor: anchor)
            rows
            footer
        }
    }
}

extension PageSection where Footer == EmptyView {
    public init(_ title: String, count: Int? = nil, anchor: String? = nil, @ViewBuilder rows: () -> Rows) {
        self.init(title, count: count, anchor: anchor, rows: rows) { EmptyView() }
    }
}

#Preview("Page section", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    PageSection("Waiting On", count: 2) {
        ItemRow("Priya Raman", systemImage: "person")
        ItemRow("Sam Rivera", systemImage: "person")
    } footer: {
        ShowAllLink(24) {}
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
