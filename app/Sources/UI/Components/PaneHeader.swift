import SwiftUI

/// A settings pane's header, as macOS System Settings leads a pane: its art, its name and a line on what it covers, on a
/// card above its rows (docs/design-system.md §5).
public struct PaneHeader: View {
    private let art: Image
    private let title: String
    private let description: String

    public init(art: Image, title: String, description: String) {
        self.art = art
        self.title = title
        self.description = description
    }

    public var body: some View {
        VStack(spacing: Spacing.small) {
            Glyph.art(art).view(size: Layout.paneArt, tint: .clear).padding(.bottom, Spacing.xSmall)
            Text(title).font(Typography.title1)
            Text(description)
                .font(Typography.body)
                .foregroundStyle(Palette.secondaryText)
                .multilineTextAlignment(.center)
        }
        .frame(maxWidth: .infinity)
        .padding(Spacing.xLarge)
        .background(Palette.raised, in: .rect(cornerRadius: Radius.card))
        .overlay(RoundedRectangle(cornerRadius: Radius.card).strokeBorder(Palette.hairline))
    }
}

#Preview("Pane header") {
    PaneHeader(art: Art.pane("general"), title: "General", description: "How the app records, imports and looks.")
        .frame(width: Layout.settingsColumn)
        .padding(Spacing.large)
        .background(Palette.page)
}
