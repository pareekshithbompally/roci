import SwiftUI

/// A chat page's two parts, in this order: the conversation, and the composer under it.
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

extension ComposerPage {
    /// How much of the conversation's room lies under the composer's top edge: some while it is centred, none docked.
    public static func roomUnderComposer(
        pageHeight: CGFloat, composerHeight: CGFloat, bottomGap: CGFloat, isDocked: Bool
    ) -> CGFloat {
        isDocked ? 0 : max((pageHeight - composerHeight) / 2 - bottomGap, 0)
    }

    /// The page's room on the side of the composer a list floats on: under it while it is centred, over it once docked.
    public static func roomBesideComposer(
        pageHeight: CGFloat, composerHeight: CGFloat, bottomGap: CGFloat, isDocked: Bool
    ) -> CGFloat {
        let free = pageHeight - composerHeight
        return max(isDocked ? free - bottomGap : free / 2, 0)
    }

    /// The conversation's visible band: down to the composer's top edge, and on up under the title bar.
    public struct Band: Shape {
        public var bottomInset: CGFloat
        public let topOverflow: CGFloat

        public init(bottomInset: CGFloat, topOverflow: CGFloat) {
            self.bottomInset = bottomInset
            self.topOverflow = topOverflow
        }

        public var animatableData: CGFloat {
            get { bottomInset }
            set { bottomInset = newValue }
        }

        public func path(in rect: CGRect) -> Path {
            Path(
                CGRect(
                    x: rect.minX, y: rect.minY - topOverflow, width: rect.width,
                    height: max(rect.height - bottomInset + topOverflow, 0)))
        }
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
