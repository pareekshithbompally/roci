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

/// Carries a bubble from the words over the composer to its place at the trailing edge, its last line on theirs.
public struct RisingBubbleLayout: SwiftUI.Layout {
    /// 0 over the composer, 1 in its place.
    private var progress: CGFloat
    private let bottom: CGFloat
    private let top: CGFloat
    private let leading: CGFloat
    private let share: CGFloat

    /// `bottom`: where the bubble's bottom starts; `leading`: its leading edge there; `top`: where its top ends.
    public init(
        hasRisen: Bool, bottom: CGFloat, leading: CGFloat, top: CGFloat, share: CGFloat = Layout.bubbleMaxShare
    ) {
        progress = hasRisen ? 1 : 0
        self.bottom = bottom
        self.leading = leading
        self.top = top
        self.share = share
    }

    public var animatableData: CGFloat {
        get { progress }
        set { progress = newValue }
    }

    public func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        proposal.replacingUnspecifiedDimensions()
    }

    public func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard let bubble = subviews.first else { return }
        let size = bubble.sizeThatFits(ProposedViewSize(width: bounds.width * share, height: nil))
        let start = CGPoint(x: leading, y: bottom - size.height)
        let end = CGPoint(x: bounds.width - size.width, y: top)
        bubble.place(
            at: CGPoint(
                x: bounds.minX + start.x + (end.x - start.x) * progress,
                y: bounds.minY + start.y + (end.y - start.y) * progress),
            proposal: ProposedViewSize(size))
    }
}

#Preview("Rising bubble", traits: .fixedLayout(width: Layout.chatColumn, height: Layout.previewShort)) {
    ZStack {
        ForEach([false, true], id: \.self) { hasRisen in
            RisingBubbleLayout(hasRisen: hasRisen, bottom: Layout.previewShort, leading: .zero, top: .zero) {
                Text("Remind me to send the Atlas numbers").padding(Spacing.medium).background(Palette.bubble)
            }
        }
    }
}
