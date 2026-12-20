import SwiftUI

/// A section of a page of sections (a person, the Overview): its heading and count, its rows flush, then what ends it.
public struct PageSection<Rows: View, Footer: View>: View {
    private let title: String
    private let systemImage: String
    private let count: Int?
    private let rows: Rows
    private let footer: Footer

    /// `footer`: what follows the rows, such as a link to all of them or a note that only some are shown.
    public init(
        _ title: String, systemImage: String, count: Int? = nil, @ViewBuilder rows: () -> Rows,
        @ViewBuilder footer: () -> Footer
    ) {
        self.title = title
        self.systemImage = systemImage
        self.count = count
        self.rows = rows()
        self.footer = footer()
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.small) {
            SectionHeading(title, systemImage: systemImage, count: count)
            VStack(alignment: .leading, spacing: .zero) { rows }
            footer
        }
    }
}

extension PageSection where Footer == EmptyView {
    public init(_ title: String, systemImage: String, count: Int? = nil, @ViewBuilder rows: () -> Rows) {
        self.init(title, systemImage: systemImage, count: count, rows: rows) { EmptyView() }
    }
}

#Preview("Page section", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    PageSection("Waiting On", systemImage: "hourglass", count: 2) {
        Row("Priya Raman", systemImage: "person")
        Row("Sam Rivera", systemImage: "person")
    } footer: {
        Button("All 2") {}.buttonStyle(.link).frame(maxWidth: .infinity, alignment: .trailing)
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
