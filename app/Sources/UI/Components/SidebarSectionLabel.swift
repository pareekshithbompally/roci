import SwiftUI

/// The small grey label over a group of sidebar rows (Recents, a settings group), set in from the rows' edge as their
/// titles are (docs/design-system.md §7).
public struct SidebarSectionLabel: View {
    private let title: String

    public init(_ title: String) {
        self.title = title
    }

    public var body: some View {
        Text(title)
            .font(Typography.caption)
            .foregroundStyle(Palette.tertiaryText)
            .padding(.horizontal, Spacing.snug)
            .padding(.top, Spacing.medium)
            .padding(.bottom, Spacing.xSmall)
            .accessibilityAddTraits(.isHeader)
    }
}

#Preview("Sidebar section label", traits: .fixedLayout(width: Layout.sidebarIdeal, height: Layout.previewShort)) {
    VStack(alignment: .leading, spacing: 0) {
        SidebarSectionLabel("Recents")
        Row("A row under it", systemImage: "bubble.left")
    }
    .padding(Spacing.small)
    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    .background(Palette.sidebar)
}
