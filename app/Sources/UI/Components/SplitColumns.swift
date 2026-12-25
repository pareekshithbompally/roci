import SwiftUI

/// Two columns of a wide page: what matters now, and beside it what can wait. Short of room, or with one side empty,
/// they stand one under the other.
public struct SplitColumns<Lead: View, Aside: View>: View {
    private let lead: Lead
    private let aside: Aside

    public init(@ViewBuilder lead: () -> Lead, @ViewBuilder aside: () -> Aside) {
        self.lead = lead()
        self.aside = aside()
    }

    public var body: some View {
        SplitLayout {
            VStack(alignment: .leading, spacing: Layout.sectionGap) { lead }
            VStack(alignment: .leading, spacing: Layout.sectionGap) { aside }
        }
    }
}

/// Places the two columns by the width it is given, so a resize never lags a frame.
private struct SplitLayout: SwiftUI.Layout {
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.replacingUnspecifiedDimensions(by: CGSize(width: Layout.pageColumn, height: .zero)).width
        return CGSize(width: width, height: frames(of: subviews, in: width).map(\.maxY).max() ?? .zero)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (view, frame) in zip(subviews, frames(of: subviews, in: bounds.width)) {
            view.place(
                at: CGPoint(x: bounds.minX + frame.minX, y: bounds.minY + frame.minY),
                proposal: ProposedViewSize(frame.size))
        }
    }

    private func frames(of subviews: Subviews, in width: CGFloat) -> [CGRect] {
        func height(_ view: LayoutSubview, _ width: CGFloat) -> CGFloat {
            view.sizeThatFits(ProposedViewSize(width: width, height: nil)).height
        }
        let whole = subviews.map { height($0, width) }
        guard width >= Layout.splitBelow, whole.allSatisfy({ $0 > .zero }) else {
            var top = CGFloat.zero
            return whole.map { height in
                defer { if height > .zero { top += height + Layout.sectionGap } }
                return CGRect(x: .zero, y: top, width: width, height: height)
            }
        }
        let room = width - Layout.splitGap
        let lead = (room * Layout.splitLeadShare).rounded()
        let columns = [(start: CGFloat.zero, width: lead), (start: lead + Layout.splitGap, width: room - lead)]
        return zip(subviews, columns).map { view, column in
            CGRect(x: column.start, y: .zero, width: column.width, height: height(view, column.width))
        }
    }
}

#Preview("Split columns", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    VStack(alignment: .leading, spacing: Layout.sectionGap) {
        ForEach([Layout.pageWideColumn, Layout.pageColumn], id: \.self) { width in
            SplitColumns {
                PageSection("Needs you", count: 1) {
                    ItemRow("Finish the docs", systemImage: "circle", when: "Yesterday", isLate: true)
                }
            } aside: {
                PageSection("Waiting on", count: 1) {
                    ItemRow("Priya Raman", systemImage: "person", context: "Send the pricing", when: "Friday")
                }
            }
            .frame(width: width)
        }
    }
    .padding(Layout.sectionGap)
    .background(Palette.page)
}
