import SwiftUI

extension View {
    /// On a scroll view: content fades under the top edge once scrolled (an iPhone's bar does that itself), and above a
    /// page's dock where it has one.
    /// `under`: how far the content runs on below the scroll view, behind what stands there, fading out.
    public func scrollEdgeFade(under depth: CGFloat = .zero) -> some View {
        modifier(ScrollEdgeFade(depth: depth))
    }
}

extension EnvironmentValues {
    /// The page has a dock: its content fades out behind it, so no line shows cut off beneath.
    @Entry var fadesUnderDock = false
}

private struct ScrollEdgeFade: ViewModifier {
    let depth: CGFloat
    @Environment(\.fadesUnderDock) private var fadesUnderDock
    /// Content lies above the top edge.
    @State private var isScrolled = false

    func body(content: Content) -> some View {
        content
            .scrollClipDisabled(depth > .zero)
            .scrollEdgeEffectHidden(true, for: Self.drawnEdges)
            .onScrollSettled { isScrolled = $0.contentOffset.y + $0.contentInsets.top > Self.tolerance }
            // Edge to edge, through the safe areas.
            .mask {
                GeometryReader { proxy in
                    VStack(spacing: .zero) {
                        #if os(macOS)
                            Color.clear.frame(height: proxy.safeAreaInsets.top)
                            LinearGradient(
                                colors: [isScrolled ? .clear : .black, .black], startPoint: .top, endPoint: .bottom
                            )
                            .frame(height: Layout.scrollFade)
                        #endif
                        Rectangle()
                        if fadesUnderDock {
                            LinearGradient(colors: [.black, .clear], startPoint: .top, endPoint: .bottom)
                                .frame(height: proxy.safeAreaInsets.bottom)
                        }
                        if depth > .zero {
                            LinearGradient(colors: [.black, .clear], startPoint: .top, endPoint: .bottom)
                                .frame(height: depth)
                        }
                    }
                    .padding(.bottom, -depth)
                    .ignoresSafeArea()
                }
            }
    }

    /// The edges this draws in place of the system's.
    #if os(macOS)
        private static let drawnEdges = Edge.Set.vertical
    #else
        private static let drawnEdges = Edge.Set.bottom
    #endif
    /// Scrolled less than this counts as at the top.
    private static let tolerance: CGFloat = 1
}
