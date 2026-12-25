import SwiftUI

/// A quiet grouped surface for a section's items inside a page, the Settings card: raised ground, card radius, a hairline.
public struct ContentCard<Content: View>: View {
    private let onOpen: (() -> Void)?
    private let content: Content
    @State private var isHovered = false

    public init(@ViewBuilder content: () -> Content) {
        onOpen = nil
        self.content = content()
    }

    /// A card that opens something: lit under the pointer as a row is; nil opens nothing.
    public init(onOpen: (() -> Void)?, @ViewBuilder content: () -> Content) {
        self.onOpen = onOpen
        self.content = content()
    }

    public var body: some View {
        if let onOpen {
            Button(action: onOpen) { card.contentShape(.rect(cornerRadius: Radius.card)) }
                .buttonStyle(.plain)
                .onHover { isHovered = $0 }
                .motion(Motion.quick, value: isHovered)
        } else {
            card
        }
    }

    private var card: some View {
        VStack(alignment: .leading, spacing: Spacing.small) { content }
            .padding(Spacing.medium)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(isHovered ? Palette.fill : .clear, in: .rect(cornerRadius: Radius.card))
            .background(Palette.raised, in: .rect(cornerRadius: Radius.card))
            .overlay(RoundedRectangle(cornerRadius: Radius.card).strokeBorder(Palette.hairline))
    }
}

#Preview("Content card", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    VStack(alignment: .leading, spacing: Spacing.small) {
        SectionHeading("Decisions", count: 1)
        ContentCard { Text("Go for a 15 December start.").font(Typography.prose) }
    }
    .padding(Layout.sectionGap)
    .background(Palette.page)
}
