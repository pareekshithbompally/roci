import SwiftUI

extension EnvironmentValues {
    /// The widest a block in the page column may draw: the page inside its gutter, up to the wide column; 0 for none.
    @Entry var pageRoom: CGFloat = 0
}

/// Measures the page a column sits in and hands its room to what is inside.
struct PageRoom: ViewModifier {
    let gutter: CGFloat
    @State private var room: CGFloat = 0

    func body(content: Content) -> some View {
        content
            .environment(\.pageRoom, room)
            .onGeometryChange(for: CGFloat.self) {
                min($0.size.width - gutter * 2, Layout.pageWideColumn)
            } action: {
                room = $0
            }
    }
}

/// A block wider than its column, centred on it, out into the page's room; the column keeps its own width.
private struct PageOutset: SwiftUI.Layout {
    let wanted: CGFloat
    let room: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let column = proposal.width ?? wanted
        let height = subviews.first?.sizeThatFits(ProposedViewSize(width: width(in: column), height: nil)).height
        return CGSize(width: column, height: height ?? .zero)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews.first?.place(
            at: CGPoint(x: bounds.midX, y: bounds.minY), anchor: .top,
            proposal: ProposedViewSize(width: width(in: bounds.width), height: bounds.height))
    }

    /// The column's width, or as much more of the room as `wanted` needs.
    private func width(in column: CGFloat) -> CGFloat {
        max(column, min(wanted, room))
    }
}

private struct PageOutsetModifier: ViewModifier {
    let wanted: CGFloat
    @Environment(\.pageRoom) private var room

    func body(content: Content) -> some View {
        PageOutset(wanted: wanted, room: room) { content }
    }
}

extension View {
    /// Draws this up to `wanted` wide when its column is narrower, centred on the column, within the page's room.
    func pageOutset(wanting wanted: CGFloat) -> some View {
        modifier(PageOutsetModifier(wanted: wanted))
    }
}
