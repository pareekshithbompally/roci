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
            .mask {
                VStack(spacing: .zero) {
                    LinearGradient(colors: [isScrolled ? .clear : .black, .black], startPoint: .top, endPoint: .bottom)
                        .frame(height: Layout.scrollFade)
                    Rectangle()
                }
            }
    }

    /// Scrolled less than this counts as at the top.
    private static let tolerance: CGFloat = 1
}
