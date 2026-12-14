import SwiftUI

extension View {
    /// On a scroll view: content fades under the top edge once scrolled; never at the bottom, under a page's dock.
    public func scrollEdgeFade() -> some View {
        modifier(ScrollEdgeFade())
    }
}

private struct ScrollEdgeFade: ViewModifier {
    /// Content lies above the top edge.
    @State private var isScrolled = false

    func body(content: Content) -> some View {
        content
            .scrollEdgeEffectHidden(true, for: .vertical)
            .onScrollGeometryChange(for: Bool.self) { geometry in
                geometry.contentOffset.y + geometry.contentInsets.top > Self.tolerance
            } action: { _, scrolled in
                isScrolled = scrolled
            }
            // Edge to edge, through the safe areas: content shows under a page's dock, stays hidden under the toolbar's
            // band, and fades in from the band's lower edge, read from the layout.
            .mask {
                GeometryReader { proxy in
                    VStack(spacing: .zero) {
                        Color.clear.frame(height: proxy.safeAreaInsets.top)
                        LinearGradient(
                            colors: [isScrolled ? .clear : .black, .black], startPoint: .top, endPoint: .bottom
                        )
                        .frame(height: Layout.scrollFade)
                        Rectangle()
                    }
                    .ignoresSafeArea()
                }
            }
    }

    /// Scrolled less than this counts as at the top.
    private static let tolerance: CGFloat = 1
}
