import SwiftUI

extension View {
    /// Fades a scroll view's content at an edge only while there is content past that edge, so nothing at rest is
    /// faded: the top fades once scrolled down, the bottom while more lies below (docs/design-system.md §7).
    public func scrollEdgeFade(top: CGFloat = Layout.scrollFade, bottom: CGFloat = Layout.scrollFade) -> some View {
        modifier(ScrollEdgeFade(top: top, bottom: bottom))
    }
}

private struct ScrollEdgeFade: ViewModifier {
    let top: CGFloat
    let bottom: CGFloat
    @State private var hidden = HiddenContent()

    /// Whether content lies past each edge.
    struct HiddenContent: Equatable {
        var above = false
        var below = false
    }

    func body(content: Content) -> some View {
        content
            .onScrollGeometryChange(for: HiddenContent.self) { geometry in
                let offset = geometry.contentOffset.y + geometry.contentInsets.top
                let visibleEnd = geometry.contentOffset.y + geometry.containerSize.height
                return HiddenContent(
                    above: offset > Self.tolerance,
                    below: visibleEnd < geometry.contentSize.height + geometry.contentInsets.bottom - Self.tolerance)
            } action: { _, now in
                hidden = now
            }
            .mask {
                VStack(spacing: 0) {
                    LinearGradient(
                        colors: [hidden.above ? .clear : .black, .black], startPoint: .top, endPoint: .bottom
                    )
                    .frame(height: top)
                    Rectangle()
                    LinearGradient(
                        colors: [.black, hidden.below ? .clear : .black], startPoint: .top, endPoint: .bottom
                    )
                    .frame(height: bottom)
                }
            }
    }

    /// Scrolled less than this counts as at the edge.
    private static let tolerance: CGFloat = 1
}
