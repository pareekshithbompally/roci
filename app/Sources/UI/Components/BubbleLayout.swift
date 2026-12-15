import SwiftUI

/// Holds its one view at the trailing edge, at most `share` of the width; sized as it lays out, so it never rewraps.
public struct BubbleLayout: SwiftUI.Layout {
    private let share: CGFloat

    public init(share: CGFloat = Layout.bubbleMaxShare) {
        self.share = share
    }

    public func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let size = fitted(subviews, in: proposal.width)
        return CGSize(width: proposal.width ?? size.width, height: size.height)
    }

    public func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let size = fitted(subviews, in: bounds.width)
        subviews.first?.place(
            at: CGPoint(x: bounds.maxX, y: bounds.minY), anchor: .topTrailing, proposal: ProposedViewSize(size))
    }

    private func fitted(_ subviews: Subviews, in width: CGFloat?) -> CGSize {
        subviews.first?.sizeThatFits(ProposedViewSize(width: width.map { $0 * share }, height: nil)) ?? .zero
    }
}
