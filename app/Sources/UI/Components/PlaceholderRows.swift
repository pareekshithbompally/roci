import SwiftUI

/// Rows standing in for content that is loading (a list's next page): Apple's placeholder redaction of a `Row`, still
/// grey bars, no animation (docs/design-system.md §5).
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
