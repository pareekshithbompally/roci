import SwiftUI

/// A grouped surface on Liquid Glass, for cards that float over content.
public struct GlassCard<Content: View>: View {
    private let content: Content

    public init(@ViewBuilder content: () -> Content) {
        self.content = content()
    }

    public var body: some View {
        content
            .padding(Spacing.large)
            .glassEffect(.regular, in: .rect(cornerRadius: Radius.card))
    }
}
