import SwiftUI

/// A chat page's two parts, in this order: the conversation, and the composer under it. The composer sits at the bottom
/// (`isDocked`) or centred in the page (a chat not started), and glides between the two; the conversation has its docked
/// size all along, so nothing in it is laid out again as the composer moves.
public struct ComposerPage: SwiftUI.Layout {
    /// 0 centred, 1 at the bottom.
    private var docked: CGFloat
    private let bottomGap: CGFloat

    public init(isDocked: Bool, bottomGap: CGFloat) {
        docked = isDocked ? 1 : 0
        self.bottomGap = bottomGap
    }

    public var animatableData: CGFloat {
        get { docked }
        set { docked = newValue }
    }

    public func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout Void) -> CGSize {
        proposal.replacingUnspecifiedDimensions()
    }

    public func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout Void) {
        guard subviews.count == 2 else { return }
        let composer = subviews[1].sizeThatFits(ProposedViewSize(width: bounds.width, height: nil))
        let bottom = bounds.height - composer.height - bottomGap
        subviews[0].place(
            at: bounds.origin, proposal: ProposedViewSize(width: bounds.width, height: max(bottom, 0)))
        let centre = (bounds.height - composer.height) / 2
        subviews[1].place(
            at: CGPoint(x: bounds.midX, y: bounds.minY + centre + (bottom - centre) * docked), anchor: .top,
            proposal: ProposedViewSize(width: bounds.width, height: composer.height))
    }
}

#Preview("Composer page", traits: .fixedLayout(width: Layout.chatColumn, height: Layout.previewShort)) {
    HStack(spacing: Spacing.large) {
        ForEach([false, true], id: \.self) { isDocked in
            ComposerPage(isDocked: isDocked, bottomGap: Spacing.medium) {
                Palette.bubble
                Text("Composer").padding(Spacing.medium)
            }
        }
    }
}
