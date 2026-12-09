import SwiftUI

/// Text a light sweeps across while work runs ("Thinking…"), as the old app drew it; still under Reduce Motion.
public struct ShimmerText: View {
    private let text: String

    public init(_ text: String) {
        self.text = text
    }

    public var body: some View {
        Text(text).foregroundStyle(Palette.tertiaryText).shimmering()
    }
}

#Preview("Shimmer") {
    ShimmerText("Thinking…").font(Typography.callout).motionStill(true).padding(Spacing.large).background(Palette.page)
}
