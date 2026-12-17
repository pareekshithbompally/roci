import SwiftUI

/// Views in a line that wraps, left to right (a meeting's people and projects as chips).
public struct FlowLayout: SwiftUI.Layout {
    private let spacing: CGFloat

    public init(spacing: CGFloat = Spacing.compact) {
        self.spacing = spacing
    }

    public func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let frames = frames(of: subviews, in: proposal.width ?? .infinity)
        return CGSize(width: frames.map(\.maxX).max() ?? .zero, height: frames.map(\.maxY).max() ?? .zero)
    }

    public func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (subview, frame) in zip(subviews, frames(of: subviews, in: bounds.width)) {
            subview.place(
                at: CGPoint(x: bounds.minX + frame.minX, y: bounds.minY + frame.minY),
                proposal: ProposedViewSize(frame.size))
        }
    }

    /// Each view's place, a new line where the next no longer fits.
    private func frames(of subviews: Subviews, in width: CGFloat) -> [CGRect] {
        var origin = CGPoint.zero
        var lineHeight = CGFloat.zero
        return subviews.map { subview in
            let size = subview.sizeThatFits(.unspecified)
            if origin.x > .zero, origin.x + size.width > width {
                origin = CGPoint(x: .zero, y: origin.y + lineHeight + spacing)
                lineHeight = .zero
            }
            defer {
                origin.x += size.width + spacing
                lineHeight = max(lineHeight, size.height)
            }
            return CGRect(origin: origin, size: size)
        }
    }
}

#Preview("Flow layout", traits: .fixedLayout(width: Layout.detailsPopoverWidth, height: Layout.previewShort)) {
    FlowLayout {
        ForEach(["Priya Raman", "Dana Ortiz", "Acme", "Q3 Launch", "Pricing"], id: \.self) {
            ContextChip($0, systemImage: "person")
        }
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
