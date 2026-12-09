import SwiftUI

/// Rows standing in for a loading page: Apple's placeholder redaction of a `Row`, the kit's shimmer crossing the bars.
public struct PlaceholderRows: View {
    private let count: Int

    public init(count: Int = Layout.placeholderRows) {
        self.count = count
    }

    public var body: some View {
        ForEach(0..<count, id: \.self) { _ in
            Row(Self.sample, systemImage: Self.sampleSymbol)
        }
        .redacted(reason: .placeholder)
        .shimmering()
        .accessibilityLabel(Text("Loading"))
    }

    /// The text and symbol the bars take their shape from; never shown.
    private static let sample = "Placeholder row title"
    private static let sampleSymbol = "circle"
}

#Preview("Placeholder rows", traits: .fixedLayout(width: Layout.sidebarIdeal, height: Layout.previewShort)) {
    VStack(spacing: 0) {
        Row("Loaded row", systemImage: "bubble.left")
        PlaceholderRows()
    }
    .padding(Spacing.small)
    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    .background(Palette.sidebar)
}
