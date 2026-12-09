import SwiftUI

/// Tiles standing in for a grid's loading page, in a `TileGrid`: square grounds the kit's shimmer crosses.
public struct PlaceholderTiles: View {
    private let count: Int

    public init(count: Int = Layout.placeholderTiles) {
        self.count = count
    }

    public var body: some View {
        ForEach(0..<count, id: \.self) { _ in
            Palette.fill
                .aspectRatio(1, contentMode: .fit)
                .clipShape(.rect(cornerRadius: Radius.medium))
                .shimmering()
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text("Loading"))
    }
}

#Preview("Placeholder tiles", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    TileGrid { PlaceholderTiles(count: 6) }
        .padding(Spacing.large)
        .background(Palette.page)
}
