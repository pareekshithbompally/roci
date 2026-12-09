import SwiftUI

/// A content section's heading: its SF Symbol and title in the section type, secondary, then its count, tertiary.
public struct SectionHeading: View {
    private let title: String
    private let systemImage: String
    private let count: Int?

    public init(_ title: String, systemImage: String, count: Int? = nil) {
        self.title = title
        self.systemImage = systemImage
        self.count = count
    }

    public var body: some View {
        HStack(spacing: Spacing.small) {
            Image(systemName: systemImage)
                .frame(width: IconSize.small)
            Text(title)
            if let count {
                Text(count, format: .number).font(Typography.body).foregroundStyle(Palette.tertiaryText)
            }
        }
        .font(Typography.section)
        .foregroundStyle(Palette.secondaryText)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
    }
}

#Preview("Section heading") {
    SectionHeading("Key points", systemImage: "text.alignleft", count: 2)
        .padding(Spacing.large)
        .background(Palette.page)
}
