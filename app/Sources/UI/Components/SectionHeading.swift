import SwiftUI

/// The one heading over a group of rows or a section: its title in the section type, then its count, secondary; 28 high, its rows right under.
public struct SectionHeading: View {
    private let title: String
    private let count: Int?
    private let anchor: String?

    /// `anchor`: its place for the page's outline rail.
    public init(_ title: String, count: Int? = nil, anchor: String? = nil) {
        self.title = title
        self.count = count
        self.anchor = anchor
    }

    public var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: Spacing.compact) {
            Text(title).font(Typography.section).foregroundStyle(Palette.primaryText)
            if let count {
                Text(count, format: .number).font(Typography.figure).foregroundStyle(Palette.secondaryText)
            }
        }
        .frame(minHeight: Control.small)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
        .outlineAnchor(anchor)
    }
}

#Preview("Section heading") {
    SectionHeading("Key points", count: 2)
        .padding(Spacing.large)
        .background(Palette.page)
}
