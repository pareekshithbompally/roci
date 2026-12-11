import SwiftUI

/// A paged view's ‹ ›, over its sides: each only where there is a page that way, and only while the pointer is over it.
public struct PagerArrows: View {
    private let isVisible: Bool
    private let canGoBack: Bool
    private let canGoForward: Bool
    private let onStep: (Int) -> Void

    /// `onStep` gets -1 for back, 1 for forward.
    public init(isVisible: Bool, canGoBack: Bool, canGoForward: Bool, onStep: @escaping (Int) -> Void) {
        self.isVisible = isVisible
        self.canGoBack = canGoBack
        self.canGoForward = canGoForward
        self.onStep = onStep
    }

    public var body: some View {
        HStack {
            arrow("chevron.left", help: String(localized: "Previous"), shown: canGoBack) { onStep(-1) }
            Spacer(minLength: .zero)
            arrow("chevron.right", help: String(localized: "Next"), shown: canGoForward) { onStep(1) }
        }
        .padding(.horizontal, Spacing.medium)
        .motion(Motion.quick, value: isVisible)
    }

    private func arrow(_ systemImage: String, help: String, shown: Bool, action: @escaping () -> Void) -> some View {
        RoundButton(systemImage: systemImage, role: .overlay, help: help, action: action)
            .opacity(isVisible && shown ? 1 : 0)
            .allowsHitTesting(isVisible && shown)
    }
}

#Preview("Pager arrows", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    Palette.layer2
        .overlay { PagerArrows(isVisible: true, canGoBack: false, canGoForward: true) { _ in } }
}
