import SwiftUI

extension View {
    /// Fades content in at a scroll view's top and out at its bottom, so lists and conversations dissolve at their
    /// edges instead of being cut (docs/design-system.md §5).
    public func scrollEdgeFade(top: CGFloat = Layout.scrollFade, bottom: CGFloat = Layout.scrollFade) -> some View {
        mask {
            VStack(spacing: 0) {
                LinearGradient(colors: [.clear, .black], startPoint: .top, endPoint: .bottom).frame(height: top)
                Rectangle()
                LinearGradient(colors: [.black, .clear], startPoint: .top, endPoint: .bottom).frame(height: bottom)
            }
        }
    }
}
