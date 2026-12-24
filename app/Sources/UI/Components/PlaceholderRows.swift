import SwiftUI

/// The shape placeholder rows take: a `Row` (the sidebar), a page's `ItemRow`, a turn, or text being written.
public enum PlaceholderShape {
    case row
    case item
    /// A short name bar over two text lines, a turn's gap apart.
    case turn
    /// A few slim lines: work that takes a while, beside the notice that says so.
    case paragraph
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
        Group {
            if shape == .paragraph {
                ParagraphLines().fill(Palette.hairline).frame(height: ParagraphLines.height)
            } else {
                rows
            }
        }
        .shimmering()
        .allowsHitTesting(false)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text("Loading"))
    }

    private var rows: some View {
        VStack(alignment: .leading, spacing: spacing) {
            ForEach(0..<count, id: \.self) { _ in
                switch shape {
                case .row:
                    Row(Self.sample, systemImage: Self.sampleSymbol)
                case .item:
                    ItemRow(
                        Self.sample, systemImage: Self.sampleSymbol, context: Self.sample, when: Self.sampleName)
                case .turn:
                    VStack(alignment: .leading, spacing: Spacing.xSmall) {
                        Text(Self.sampleName).font(Typography.label)
                        Text(Self.sampleLines).font(Typography.prose)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                case .paragraph:
                    EmptyView()
                }
            }
        }
        .redacted(reason: .placeholder)
    }

    /// Rows sit flush; turns sit a turn's gap apart, as the conversation and transcript do.
    private var spacing: CGFloat {
        switch shape {
        case .row, .paragraph: .zero
        case .item: Spacing.hairline
        case .turn: Layout.turnGap
        }
    }

    /// The text and symbol the bars take their shape from; never shown.
    private static let sample = "Placeholder row title"
    private static let sampleSymbol = "circle"
    private static let sampleName = "Speaker"
    private static let sampleLines = "Placeholder words standing in for the first line of a turn\nand its second line"
}

/// The lines of a paragraph, the last one short.
private struct ParagraphLines: Shape {
    private static let step = Layout.placeholderLine + Spacing.medium
    static let height = CGFloat(Layout.placeholderLines.count) * step - Spacing.medium

    func path(in rect: CGRect) -> Path {
        Path { path in
            for (index, share) in Layout.placeholderLines.enumerated() {
                let line = CGRect(
                    x: rect.minX, y: rect.minY + CGFloat(index) * Self.step, width: rect.width * share,
                    height: Layout.placeholderLine)
                path.addPath(Capsule().path(in: line))
            }
        }
    }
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
