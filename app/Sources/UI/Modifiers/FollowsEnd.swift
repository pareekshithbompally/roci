import SwiftUI

extension View {
    /// On a scroll view: the ↓ button while there is more to read below; with `newest`, it keeps to the end as that changes.
    public func followsEnd(_ position: Binding<ScrollPosition>, newest: AnyHashable? = nil) -> some View {
        modifier(FollowsEnd(position: position, newest: newest))
    }

    /// On a row, before any blank room kept under it: while `isLast`, the content ends with it, not with that room.
    public func endsContent(_ row: String, isLast: Bool) -> some View {
        modifier(ContentEndRow(row: row, isLast: isLast))
    }
}

/// The last row whose end shows in the scroll view around it; nil while it is further down, or no row marks it.
@MainActor @Observable final class ContentEnd {
    private(set) var shown: String?

    fileprivate func set(_ row: String, isShown: Bool) {
        if isShown { shown = row } else if shown == row { shown = nil }
    }
}

extension EnvironmentValues {
    /// The content's end in the scroll view around a row.
    @Entry var contentEnd: ContentEnd?
}

private struct ContentEndRow: ViewModifier {
    let row: String
    let isLast: Bool
    @Environment(\.contentEnd) private var end

    func body(content: Content) -> some View {
        content
            .onGeometryChange(for: Bool.self) { [isLast] row in
                guard isLast, let view = row.bounds(of: .scrollView(axis: .vertical)) else { return false }
                return row.size.height <= view.maxY
            } action: {
                end?.set(row, isShown: $0)
            }
            .onDisappear { end?.set(row, isShown: false) }
    }
}

/// The one at-end owner (chat, a live `DestinationPage`): whether the end shows, following the newest, and the ↓ button.
private struct FollowsEnd: ViewModifier {
    @Binding var position: ScrollPosition
    let newest: AnyHashable?
    @State private var isAtEnd = true
    @State private var end = ContentEnd()
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    /// Nothing is left to read below.
    private var showsEnd: Bool { isAtEnd || end.shown != nil }

    func body(content: Content) -> some View {
        content
            .environment(\.contentEnd, end)
            .scrollPosition($position)
            .onScrollSettled { isAtEnd = $0.isAtEnd }
            // Something newer: kept in view while the end shows; scrolled up, the reader stays where they are.
            .onChange(of: newest) {
                if isAtEnd { position.scrollTo(edge: .bottom) }
            }
            .overlay(alignment: .bottom) {
                // Only the button fades: the content never animates as it loads or scrolls.
                ZStack {
                    if !showsEnd {
                        RoundButton(
                            systemImage: "arrow.down", role: .overlay, help: String(localized: "Scroll to bottom"),
                            action: scrollToEnd
                        )
                        .padding(.bottom, Spacing.medium)
                        .transition(.opacity)
                    }
                }
                .motion(Motion.quick, value: showsEnd)
            }
    }

    /// The ↓ button: back to the newest.
    private func scrollToEnd() {
        withAnimation(Motion.animation(Motion.standard, reduceMotion: reduceMotion)) {
            position.scrollTo(edge: .bottom)
        }
    }
}
