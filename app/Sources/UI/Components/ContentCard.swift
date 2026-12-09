import SwiftUI

/// A quiet grouped surface for a section's items inside a page, the Settings card: raised ground, card radius, a hairline.
public struct ContentCard<Content: View>: View {
    private let content: Content

    public init(@ViewBuilder content: () -> Content) {
        self.content = content()
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.small) { content }
            .padding(Spacing.medium)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Palette.raised, in: .rect(cornerRadius: Radius.card))
            .overlay(RoundedRectangle(cornerRadius: Radius.card).strokeBorder(Palette.hairline))
    }
}

#Preview("Content card", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    VStack(alignment: .leading, spacing: Spacing.small) {
        SectionHeading("Decisions", systemImage: "checkmark.seal", count: 1)
        ContentCard { Text("Go for a 15 December start.").font(Typography.prose) }
    }
    .padding(Layout.sectionGap)
    .background(Palette.page)
}
