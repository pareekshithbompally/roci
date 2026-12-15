import SwiftUI

/// Content that scrolls inside itself past `maxHeight` and is only as tall as it needs below it; `followsEnd`: it keeps
/// its newest line in view as it grows.
public struct CappedScroll<Content: View>: View {
    private let maxHeight: CGFloat
    private let followsEnd: Bool
    private let content: Content

    public init(maxHeight: CGFloat, followsEnd: Bool = false, @ViewBuilder content: () -> Content) {
        self.maxHeight = maxHeight
        self.followsEnd = followsEnd
        self.content = content()
    }

    public var body: some View {
        // Sized by the content's own height, up to the cap, in one layout pass: no measured first frame at zero.
        ScrollView { content }
            .scrollBounceBehavior(.basedOnSize)
            .defaultScrollAnchor(followsEnd ? .bottom : .top, for: .sizeChanges)
            .frame(maxHeight: maxHeight)
            .fixedSize(horizontal: false, vertical: true)
    }
}

#Preview("Capped scroll", traits: .fixedLayout(width: Layout.chatColumn, height: Layout.previewShort)) {
    VStack(alignment: .leading, spacing: Spacing.large) {
        CappedScroll(maxHeight: Layout.thinkingMaxHeight) { Text("Short: as tall as it needs.") }
        CappedScroll(maxHeight: Layout.thinkingMaxHeight, followsEnd: true) {
            Text((1...20).map { "Line \($0)" }.joined(separator: "\n"))
        }
    }
    .font(Typography.callout)
    .padding(Spacing.large)
    .background(Palette.page)
}
