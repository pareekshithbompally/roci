import SwiftUI

/// Content that scrolls inside itself past `maxHeight` and is only as tall as it needs below it; `followsEnd`: it keeps
/// its newest line in view as it grows.
public struct CappedScroll<Content: View>: View {
    private let maxHeight: CGFloat
    private let followsEnd: Bool
    private let content: Content
    @State private var height: CGFloat = 0

    public init(maxHeight: CGFloat, followsEnd: Bool = false, @ViewBuilder content: () -> Content) {
        self.maxHeight = maxHeight
        self.followsEnd = followsEnd
        self.content = content()
    }

    public var body: some View {
        ScrollView {
            content.onGeometryChange(for: CGFloat.self) {
                $0.size.height
            } action: {
                height = $0
            }
        }
        .frame(height: min(height, maxHeight))
        .scrollBounceBehavior(.basedOnSize)
        .defaultScrollAnchor(followsEnd ? .bottom : .top, for: .sizeChanges)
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
