import SwiftUI

extension View {
    /// On the iPhone a sideways scroll fades at its right edge while there is more that way; the Mac shows its scroller.
    @ViewBuilder func sideScrollFade() -> some View {
        #if os(iOS)
            modifier(SideScrollFade())
        #else
            self
        #endif
    }
}

#if os(iOS)
    private struct SideScrollFade: ViewModifier {
        @State private var hasMore = false

        func body(content: Content) -> some View {
            content
                .scrollIndicators(.hidden)
                .onScrollGeometryChange(for: Bool.self) {
                    $0.contentSize.width - $0.contentOffset.x - $0.containerSize.width > 1
                } action: { _, now in
                    hasMore = now
                }
                .mask {
                    HStack(spacing: .zero) {
                        Rectangle()
                        LinearGradient(
                            colors: [.black, hasMore ? .clear : .black], startPoint: .leading, endPoint: .trailing
                        )
                        .frame(width: Layout.scrollFade)
                    }
                }
        }
    }
#endif
