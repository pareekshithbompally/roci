import SwiftUI

extension View {
    /// On a scroll view: the ↓ button while scrolled up from the end; with `newest`, it keeps to the end as that changes.
    public func followsEnd(_ position: Binding<ScrollPosition>, newest: AnyHashable? = nil) -> some View {
        modifier(FollowsEnd(position: position, newest: newest))
    }
}

/// The one at-end owner (chat, a live `DestinationPage`): whether the end shows, following the newest, and the ↓ button.
private struct FollowsEnd: ViewModifier {
    @Binding var position: ScrollPosition
    let newest: AnyHashable?
    @State private var isAtEnd = true
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func body(content: Content) -> some View {
        content
            .scrollPosition($position)
            .onScrollGeometryChange(for: Bool.self) { geometry in
                geometry.visibleRect.maxY >= geometry.contentSize.height - Layout.atBottomTolerance
            } action: { _, atEnd in
                isAtEnd = atEnd
            }
            // Something newer: kept in view while the end shows; scrolled up, the reader stays where they are.
            .onChange(of: newest) {
                if isAtEnd { position.scrollTo(edge: .bottom) }
            }
            .overlay(alignment: .bottom) {
                // Only the button fades: the content never animates as it loads or scrolls.
                ZStack {
                    if !isAtEnd {
                        RoundButton(
                            systemImage: "arrow.down", role: .overlay, help: String(localized: "Scroll to bottom"),
                            action: scrollToEnd
                        )
                        .padding(.bottom, Spacing.medium)
                        .transition(.opacity)
                    }
                }
                .motion(Motion.quick, value: isAtEnd)
            }
    }

    /// The ↓ button: back to the newest.
    private func scrollToEnd() {
        withAnimation(Motion.animation(Motion.standard, reduceMotion: reduceMotion)) {
            position.scrollTo(edge: .bottom)
        }
    }
}
