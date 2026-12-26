import SwiftUI

/// The iPhone composer's parts, in this order: add, words, controls, send. At rest they are one line; open, the words
/// stand over a row of the rest. The parts are the same views throughout, so they glide.
public struct ComposerRows: SwiftUI.Layout {
    private let isOneLine: Bool

    public init(isOneLine: Bool) {
        self.isOneLine = isOneLine
    }

    private static let edge = Spacing.compact
    private static let gap = Spacing.xSmall

    public func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout Void) -> CGSize {
        let width = proposal.replacingUnspecifiedDimensions().width
        guard subviews.count == 4 else { return CGSize(width: width, height: .zero) }
        let parts = measure(subviews, width: width)
        let words = isOneLine ? .zero : Spacing.medium + parts.words.height + Spacing.xSmall
        let row = isOneLine ? max(parts.row, parts.words.height) : parts.row
        return CGSize(width: width, height: words + Self.edge + row + Self.edge)
    }

    public func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout Void) {
        guard subviews.count == 4 else { return }
        let parts = measure(subviews, width: bounds.width)
        let middle = bounds.maxY - Self.edge - (isOneLine ? bounds.height / 2 - Self.edge : parts.row / 2)
        let leading = bounds.minX + Self.edge
        let trailing = bounds.maxX - Self.edge
        subviews[0].place(
            at: CGPoint(x: leading, y: middle), anchor: .leading, proposal: ProposedViewSize(parts.add))
        subviews[1].place(
            at: isOneLine
                ? CGPoint(x: leading + parts.add.width + Self.gap, y: middle - parts.words.height / 2)
                : CGPoint(x: bounds.minX + Spacing.large, y: bounds.minY + Spacing.medium),
            anchor: .topLeading, proposal: ProposedViewSize(parts.words))
        subviews[2].place(
            at: CGPoint(x: trailing - parts.send.width - Self.gap, y: middle), anchor: .trailing,
            proposal: ProposedViewSize(parts.controls))
        subviews[3].place(
            at: CGPoint(x: trailing, y: middle), anchor: .trailing, proposal: ProposedViewSize(parts.send))
    }

    private struct Parts {
        let add: CGSize
        let words: CGSize
        let controls: CGSize
        let send: CGSize
        var row: CGFloat { max(add.height, controls.height, send.height) }
    }

    private func measure(_ subviews: Subviews, width: CGFloat) -> Parts {
        let add = subviews[0].sizeThatFits(.unspecified)
        let send = subviews[3].sizeThatFits(.unspecified)
        let between = max(width - (Self.edge + Self.gap) * 2 - add.width - send.width, .zero)
        let wordsWidth = isOneLine ? between : max(width - Spacing.large * 2, .zero)
        let words = subviews[1].sizeThatFits(ProposedViewSize(width: wordsWidth, height: nil))
        return Parts(
            add: add, words: CGSize(width: wordsWidth, height: words.height),
            controls: subviews[2].sizeThatFits(ProposedViewSize(width: between, height: nil)), send: send)
    }
}

#Preview("Composer rows", traits: .fixedLayout(width: Layout.paneWidth, height: Layout.previewShort)) {
    VStack(spacing: Spacing.large) {
        ForEach([true, false], id: \.self) { isOneLine in
            ComposerRows(isOneLine: isOneLine) {
                BoxedSymbol("plus")
                Text("Ask anything").foregroundStyle(Palette.tertiaryText)
                Text("Model").opacity(isOneLine ? 0 : 1)
                RoundButton(systemImage: "arrow.up", role: .primary, help: "Send") {}
            }
            .floatingSurface(cornerRadius: Radius.composer)
        }
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
