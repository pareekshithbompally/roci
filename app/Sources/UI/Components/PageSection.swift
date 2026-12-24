import SwiftUI

/// A section of a page of sections (a person, the Overview): its heading and count, its rows flush, then what ends it.
public struct PageSection<Rows: View, Footer: View>: View {
    private let title: String
    private let count: Int?
    private let rows: Rows
    private let footer: Footer

    /// `footer`: what follows the rows, such as a link to all of them or a note that only some are shown.
    public init(
        _ title: String, count: Int? = nil, @ViewBuilder rows: () -> Rows,
        @ViewBuilder footer: () -> Footer
    ) {
        self.title = title
        self.count = count
        self.rows = rows()
        self.footer = footer()
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.hairline) {
            SectionHeading(title, count: count)
            rows
            footer
        }
    }
}

extension PageSection where Footer == EmptyView {
    public init(_ title: String, count: Int? = nil, @ViewBuilder rows: () -> Rows) {
        self.init(title, count: count, rows: rows) { EmptyView() }
    }
}

#Preview("Page section", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    PageSection("Waiting On", count: 2) {
        ItemRow("Priya Raman", systemImage: "person")
        ItemRow("Sam Rivera", systemImage: "person")
    } footer: {
        Button("All 2") {}.buttonStyle(.link).frame(maxWidth: .infinity, alignment: .trailing)
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
