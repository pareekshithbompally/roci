import SwiftUI

/// The shape placeholder rows take: a `Row` (sidebar, ⌘K), a `ColumnRow` in a list screen's columns, or a turn (chat,
/// transcript).
public enum PlaceholderShape {
    case row
    case columns(ListColumns)
    /// A short name bar over two text lines, a turn's gap apart.
    case turn
}

/// Rows standing in for a loading list, in its own shape; Apple's placeholder redaction, the kit's shimmer inline.
public struct PlaceholderRows: View {
    private let shape: PlaceholderShape
    private let count: Int

    public init(_ shape: PlaceholderShape = .row, count: Int = Layout.placeholderRows) {
        self.shape = shape
        self.count = count
    }

    // One inert element: no hover, no hit, one "Loading" for VoiceOver.
    public var body: some View {
        VStack(alignment: .leading, spacing: spacing) {
            ForEach(0..<count, id: \.self) { _ in
                switch shape {
                case .row:
                    Row(Self.sample, systemImage: Self.sampleSymbol)
                case .columns(let columns):
                    ColumnRow(Self.sample, columns: columns) {
                        Image(systemName: Self.sampleSymbol)
                    } cells: {
                        ForEach(columns.columns.indices, id: \.self) { _ in Text(Self.sample) }
                    }
                case .turn:
                    VStack(alignment: .leading, spacing: Spacing.xSmall) {
                        Text(Self.sampleName).font(Typography.label)
                        Text(Self.sampleLines).font(Typography.prose)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }
        .redacted(reason: .placeholder)
        .shimmering()
        .allowsHitTesting(false)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text("Loading"))
    }

    /// Rows sit flush; turns sit a turn's gap apart, as the conversation and transcript do.
    private var spacing: CGFloat {
        if case .turn = shape { return Layout.turnGap }
        return .zero
    }

    /// The text and symbol the bars take their shape from; never shown.
    private static let sample = "Placeholder row title"
    private static let sampleSymbol = "circle"
    private static let sampleName = "Speaker"
    private static let sampleLines = "Placeholder words standing in for the first line of a turn\nand its second line"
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
